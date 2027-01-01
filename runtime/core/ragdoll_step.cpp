// Hot Verlet ragdoll solver translation unit, compiled at -O2 separately from ragdoll.cpp (-Os)
// so GCC can inline all inner helpers cleanly without optimize attributes (ANSWERS.md #70).
// Platform-free: no PS2 headers, no heap allocation, no exceptions, no RTTI.
#include "ragdoll_inner.h"

namespace ragdoll_internal {

namespace {

float local_apart(const float (*c)[3], const float *p) {
    float ab[3], ac[3], ap[3];
    for (int i = 0; i < 3; ++i) ab[i] = c[1][i] - c[0][i], ac[i] = c[2][i] - c[0][i], ap[i] = p[i] - c[0][i];
    const float d1 = dot3(ab, ap), d2 = dot3(ac, ap), bb = dot3(ab, ab), bc = dot3(ab, ac), cc = dot3(ac, ac);
    const float whole = bb * cc - bc * bc, v = cc * d1 - bc * d2, w = bb * d2 - bc * d1;
    if (whole > 1e-6f * bb * cc && v >= 0.0f && w >= 0.0f && v + w <= whole) {
        float far2 = 0.0f;
        for (int i = 0; i < 3; ++i) {
            const float d = ap[i] - (ab[i] * v + ac[i] * w) / whole;
            far2 += d * d;
        }
        return sqrtf(far2);
    }
    float least = 1e30f;
    for (int k = 0; k < 3; ++k) {
        const float *a = c[k], *b = c[k < 2 ? k + 1 : 0];
        float e[3], to[3];
        for (int i = 0; i < 3; ++i) e[i] = b[i] - a[i], to[i] = p[i] - a[i];
        const float length = dot3(e, e), t = length > 0.0f ? clamp1(dot3(e, to) / length, 0.0f, 1.0f) : 0.0f;
        for (int i = 0; i < 3; ++i) to[i] -= e[i] * t;
        least = fminf(least, dot3(to, to));
    }
    return sqrtf(least);
}

inline bool local_ray_tri(const LocalTri &s, const float *from, const float *dir, float &best) {
    float u[3], v[3], w[3];
    for (int i = 0; i < 3; i++) u[i] = s.c[1][i] - s.c[0][i], v[i] = s.c[2][i] - s.c[0][i], w[i] = from[i] - s.c[0][i];
    const float p[3] = {dir[1] * v[2] - dir[2] * v[1], dir[2] * v[0] - dir[0] * v[2], dir[0] * v[1] - dir[1] * v[0]};
    const float det = u[0] * p[0] + u[1] * p[1] + u[2] * p[2];
    if (fabsf(det) < 1e-6f) return false;
    const float k = 1.0f / det, a = (w[0] * p[0] + w[1] * p[1] + w[2] * p[2]) * k;
    if (a < -RAY_EDGE || a > 1.0f + RAY_EDGE) return false;
    const float q[3] = {w[1] * u[2] - w[2] * u[1], w[2] * u[0] - w[0] * u[2], w[0] * u[1] - w[1] * u[0]};
    const float b = (dir[0] * q[0] + dir[1] * q[1] + dir[2] * q[2]) * k;
    if (b < -RAY_EDGE || a + b > 1.0f + RAY_EDGE) return false;
    const float t = (v[0] * q[0] + v[1] * q[1] + v[2] * q[2]) * k;
    if (t < 0.0f || t >= best) return false;
    best = t;
    return true;
}

// Closest point on triangle `c` to point `p` (matches ball.cpp's Voronoi regions).
void closest_tri(const float (*c)[3], const float p[3], float out[3]) {
    out[0] = c[0][0], out[1] = c[0][1], out[2] = c[0][2];
    float ab[3], ac[3], ap[3];
    for (int i = 0; i < 3; ++i) ab[i] = c[1][i] - c[0][i], ac[i] = c[2][i] - c[0][i], ap[i] = p[i] - c[0][i];
    const float d1 = dot3(ab, ap), d2 = dot3(ac, ap), bb = dot3(ab, ab), bc = dot3(ab, ac), cc = dot3(ac, ac);
    const float whole = bb * cc - bc * bc, v = cc * d1 - bc * d2, w = bb * d2 - bc * d1;
    if (whole > 1e-6f * bb * cc && v >= 0.0f && w >= 0.0f && v + w <= whole) {
        const float inv = 1.0f / whole;
        for (int i = 0; i < 3; ++i) out[i] = c[0][i] + (ab[i] * v + ac[i] * w) * inv;
        return;
    }
    float best_d2 = 1e30f;
    for (int k = 0; k < 3; ++k) {
        const float *a = c[k], *b = c[k < 2 ? k + 1 : 0];
        float e[3], to[3];
        for (int i = 0; i < 3; ++i) e[i] = b[i] - a[i], to[i] = p[i] - a[i];
        const float len2 = dot3(e, e);
        const float t = len2 > 0.0f ? clamp1(dot3(e, to) / len2, 0.0f, 1.0f) : 0.0f;
        float cand[3], diff[3];
        for (int i = 0; i < 3; ++i) cand[i] = a[i] + e[i] * t, diff[i] = p[i] - cand[i];
        const float dist2 = dot3(diff, diff);
        if (dist2 < best_d2) {
            best_d2 = dist2;
            out[0] = cand[0], out[1] = cand[1], out[2] = cand[2];
        }
    }
}

void add_plane(ContactPlanes &cp, const float n[3], float dist, float push_reach) {
    const float off = push_reach - dist;
    if (dist <= push_reach + 0.5f) cp.near_solid = true;
    for (int i = 0; i < cp.count; ++i) {
        if (dot3(cp.n[i], n) > 0.98f) {
            if (off > cp.min_off[i]) {
                cp.n[i][0] = n[0], cp.n[i][1] = n[1], cp.n[i][2] = n[2];
                cp.min_off[i] = off;
            }
            return;
        }
    }
    if (cp.count < MAX_CONTACT_PLANES) {
        const int idx = cp.count++;
        cp.n[idx][0] = n[0], cp.n[idx][1] = n[1], cp.n[idx][2] = n[2];
        cp.min_off[idx] = off;
    } else {
        int worst = 0;
        for (int i = 1; i < MAX_CONTACT_PLANES; ++i)
            if (cp.min_off[i] < cp.min_off[worst]) worst = i;
        if (off > cp.min_off[worst]) {
            cp.n[worst][0] = n[0], cp.n[worst][1] = n[1], cp.n[worst][2] = n[2];
            cp.min_off[worst] = off;
        }
    }
}

void apply_planes(const ContactPlanes &cp, const float start[3], float want[3]) {
    for (int p = 0; p < cp.count; ++p) {
        const float cur = (want[0] - start[0]) * cp.n[p][0] + (want[1] - start[1]) * cp.n[p][1] + (want[2] - start[2]) * cp.n[p][2];
        if (cur < cp.min_off[p]) {
            const float push = cp.min_off[p] - cur;
            want[0] += cp.n[p][0] * push;
            want[1] += cp.n[p][1] * push;
            want[2] += cp.n[p][2] * push;
        }
    }
}

void clamp_hips_body(const float anchor[3], float pos[RAGDOLL_POINTS][3], const float inv_mass[RAGDOLL_POINTS]) {
    const float dx = pos[RAGDOLL_HIPS][0] - anchor[0];
    const float dy = pos[RAGDOLL_HIPS][1] - anchor[1];
    const float d2 = dx * dx + dy * dy;
    if (d2 > HIP_CLAMP * HIP_CLAMP) {
        const float s = HIP_CLAMP / sqrtf(d2);
        const float ox = anchor[0] + dx * s - pos[RAGDOLL_HIPS][0];
        const float oy = anchor[1] + dy * s - pos[RAGDOLL_HIPS][1];
        for (int i = 0; i < RAGDOLL_POINTS; ++i) {
            if (!(inv_mass[i] > 0.0f)) continue;
            pos[i][0] += ox;
            pos[i][1] += oy;
        }
    }
}

void solve_stick(const RagdollStick &s, const float inv_mass[RAGDOLL_POINTS], float pos[RAGDOLL_POINTS][3], float stiffness = 1.0f) {
    const float wa = inv_mass[s.a], wb = inv_mass[s.b];
    const float wsum = wa + wb;
    if (!(wsum > 0.0f)) return;
    float d[3];
    sub3(pos[s.b], pos[s.a], d);
    const float dist = len3(d);
    if (!(dist > 1e-5f)) {
        // Coincident points (e.g. clamped to `middle` in a tight corner): separate along a deterministic axis.
        const float dir[3] = {float((s.a & 1) ? 1 : -1) * 0.577f, float((s.b & 1) ? 1 : -1) * 0.577f, 0.577f};
        const float ca = (wa / wsum) * s.length * stiffness, cb = (wb / wsum) * s.length * stiffness;
        for (int k = 0; k < 3; ++k) {
            pos[s.a][k] -= dir[k] * ca;
            pos[s.b][k] += dir[k] * cb;
        }
        return;
    }
    const float diff = ((dist - s.length) * stiffness) / (dist * wsum);
    const float ca = wa * diff, cb = wb * diff;
    for (int k = 0; k < 3; ++k) {
        pos[s.a][k] += d[k] * ca;
        pos[s.b][k] -= d[k] * cb;
    }
}

void solve_hinge(const RagdollHinge &h, const float inv_mass[RAGDOLL_POINTS], const ContactPlanes planes[RAGDOLL_POINTS],
                 float pos[RAGDOLL_POINTS][3], float max_fwd, float cos_max_bend) {
    const float wa = inv_mass[h.a], wb = inv_mass[h.b], wc = inv_mass[h.c];
    const float wbc = wb + wc;

    // 1) Rotation-invariant minimum distance between `a` and `c` (law of cosines for `max_bend`):
    //    prevents limbs from folding back onto themselves with zero `fwd` flip or discontinuity.
    float ab[3], bc[3], ac[3];
    sub3(pos[h.b], pos[h.a], ab);
    sub3(pos[h.c], pos[h.b], bc);
    sub3(pos[h.c], pos[h.a], ac);
    const float len_ab = len3(ab), len_bc = len3(bc), len_ac = len3(ac);
    if (!(len_ab > 0.5f && len_bc > 0.5f)) return;
    const float min_ac2 = len_ab * len_ab + len_bc * len_bc + 2.0f * len_ab * len_bc * cos_max_bend;
    const float min_ac = min_ac2 > 1.0f ? sqrtf(min_ac2) : 1.0f;
    // Also prevent a body from remaining in a slow hinge/constraint micro-thrash past 1.5 s.
    // ragdoll_start only inserts hinges whose three endpoints are active, so wa + wc > 0.
    if (len_ac < min_ac && len_ac > 1e-4f) {
        const float raw = (min_ac - len_ac) * 0.5f;
        const float diff = (raw > 0.25f ? 0.25f : raw) / (len_ac * (wa + wc));
        const float ca = wa * diff, cc = wc * diff;
        for (int k = 0; k < 3; ++k) {
            pos[h.a][k] -= ac[k] * ca;
            pos[h.c][k] += ac[k] * cc;
        }
        sub3(pos[h.b], pos[h.a], ab);
        sub3(pos[h.c], pos[h.b], bc);
    }

    // 2) Half-space non-hyperextension constraint along anatomical forward (never snaps 180 deg).
    const bool is_knee = h.bend_sign < 0;
    const int r_l = is_knee ? RAGDOLL_L_HIP : RAGDOLL_L_SHOULDER;
    const int r_r = is_knee ? RAGDOLL_R_HIP : RAGDOLL_R_SHOULDER;
    if (!(inv_mass[r_l] > 0.0f && inv_mass[r_r] > 0.0f)) return;

    float right_raw[3], right[3], u[3], v[3];
    sub3(pos[r_r], pos[r_l], right_raw);
    if (!norm3(right_raw, right, 0.5f)) return;
    const float cur_bc = len3(bc);
    if (!norm3(ab, u, 0.5f) || !norm3(bc, v, 0.5f) || !(cur_bc > 0.5f)) return;

    float ref_raw[3], fwd[3];
    cross3(right, u, ref_raw);
    if (!norm3(ref_raw, fwd, 0.25f)) {
        float up_raw[3], up[3], body_fwd[3];
        sub3(pos[RAGDOLL_CHEST], pos[RAGDOLL_HIPS], up_raw);
        if (!norm3(up_raw, up, 0.5f)) return;
        cross3(up, right, body_fwd);
        const float p = dot3(body_fwd, u);
        body_fwd[0] -= u[0] * p, body_fwd[1] -= u[1] * p, body_fwd[2] -= u[2] * p;
        if (!norm3(body_fwd, fwd, 0.25f)) return;
    }

    const float bend = dot3(v, fwd);
    // Tiny margin (0.3 deg, ~0.1 u) keeps straight limbs resting on the floor inside contact friction
    // instead of levitating ~1.0 u above the floor as with 0.04 (ANSWERS.md §17.1).
    const float guard = is_knee ? -0.005f : 0.005f;
    const bool hyper = is_knee ? (bend > guard) : (bend < guard);
    if (!hyper) return;

    float push_fwd = (guard - bend) * cur_bc;
    push_fwd = clamp1(push_fwd, -max_fwd, max_fwd);
    float kb = wb / wbc, kc = wc / wbc;
    // If one endpoint is blocked by a contact plane along the correction direction, shift full weight to the free endpoint.
    auto blocked_dir = [&](int pt, float sgn) {
        if (!planes[pt].near_solid) return false;
        const float dir_s = (push_fwd >= 0.0f ? 1.0f : -1.0f) * sgn;
        for (int p = 0; p < planes[pt].count; ++p)
            if (dot3(fwd, planes[pt].n[p]) * dir_s < -0.25f) return true;
        return false;
    };
    const bool c_blk = blocked_dir(h.c, 1.0f);
    const bool b_blk = blocked_dir(h.b, -1.0f);
    if (c_blk && !b_blk) kb = 1.0f, kc = 0.0f;
    else if (b_blk && !c_blk) kb = 0.0f, kc = 1.0f;
    for (int k = 0; k < 3; ++k) {
        const float d = fwd[k] * push_fwd;
        pos[h.c][k] += d * kc;
        pos[h.b][k] -= d * kb;
    }
}

// Limits hip flexion so neither thigh folds onto the belly past 130 deg (ANSWERS.md #19.4).
// Rotates the whole leg (KNEE and FOOT rigidly around HIP via Rodrigues' formula) along -up
// (or outward lateral abduction when folded nearly collinear, |pdir| < 0.25), keeping both bone
// lengths and the knee hinge angle invariant so solve_hinge never deadlocks against hip unfolding.
void solve_hip_flex(const float inv_mass[RAGDOLL_POINTS], const ContactPlanes planes[RAGDOLL_POINTS],
                    float pos[RAGDOLL_POINTS][3], float max_push) {
    if (!(inv_mass[RAGDOLL_CHEST] > 0.0f && inv_mass[RAGDOLL_HIPS] > 0.0f)) return;
    float up_raw[3], up[3];
    sub3(pos[RAGDOLL_CHEST], pos[RAGDOLL_HIPS], up_raw);
    if (!norm3(up_raw, up, 0.5f)) return;
    float hr_n[3] = {0.0f, 0.0f, 0.0f};
    bool has_hr = false;
    if (inv_mass[RAGDOLL_L_HIP] > 0.0f && inv_mass[RAGDOLL_R_HIP] > 0.0f) {
        float hr[3];
        sub3(pos[RAGDOLL_R_HIP], pos[RAGDOLL_L_HIP], hr);
        has_hr = norm3(hr, hr_n, 0.5f);
    }
    static constexpr uint8_t sides[2][3] = {
        {RAGDOLL_L_HIP, RAGDOLL_L_KNEE, RAGDOLL_L_FOOT},
        {RAGDOLL_R_HIP, RAGDOLL_R_KNEE, RAGDOLL_R_FOOT},
    };
    const float limit_dot_up = -MAX_HIP_FLEX_COS;
    for (int si = 0; si < 2; ++si) {
        const int hp = sides[si][0], kn = sides[si][1], ft = sides[si][2];
        if (!(inv_mass[hp] > 0.0f && inv_mass[kn] > 0.0f)) continue;
        float th[3], t[3];
        sub3(pos[kn], pos[hp], th);
        const float th_len = len3(th);
        if (!norm3(th, t, 0.5f)) continue;
        const float du = dot3(t, up);
        if (du <= limit_dot_up) continue;
        auto project_free = [&](int pt, float dir[3]) {
            if (!planes[pt].near_solid) return;
            for (int p = 0; p < planes[pt].count; ++p) {
                const float vn = dot3(dir, planes[pt].n[p]);
                if (vn < 0.0f) {
                    dir[0] -= planes[pt].n[p][0] * vn;
                    dir[1] -= planes[pt].n[p][1] * vn;
                    dir[2] -= planes[pt].n[p][2] * vn;
                }
            }
        };
        float pdir[3] = {-up[0] + t[0] * du, -up[1] + t[1] * du, -up[2] + t[2] * du};
        // Avoid pushing a folded thigh straight down into the floor or wall (which apply_planes cancels):
        // slide along contact plane tangents, or abduct laterally away from midline when knee or foot is pinned.
        project_free(kn, pdir);
        float punit[3];
        if (!norm3(pdir, punit, 0.25f)) {
            bool ok = false;
            if (has_hr) {
                const float sgn = (si == 0) ? -1.0f : 1.0f;
                const float p = dot3(hr_n, t) * sgn;
                float od[3] = {hr_n[0] * sgn - t[0] * p, hr_n[1] * sgn - t[1] * p, hr_n[2] * sgn - t[2] * p};
                project_free(kn, od);
                ok = norm3(od, punit, 0.20f);
                if (!ok) {
                    float od2[3] = {-hr_n[0] * sgn + t[0] * p, -hr_n[1] * sgn + t[1] * p, -hr_n[2] * sgn + t[2] * p};
                    project_free(kn, od2);
                    ok = norm3(od2, punit, 0.20f);
                }
            }
            if (!ok) {
                float raw[3] = {-up[0] + t[0] * du, -up[1] + t[1] * du, -up[2] + t[2] * du};
                if (!norm3(raw, punit, 0.1f)) continue;
            }
        }
        float ax_raw[3], ax[3];
        cross3(t, punit, ax_raw);
        if (!norm3(ax_raw, ax, 1e-4f)) continue;
        const float need = (du - limit_dot_up) * th_len;
        const float dtheta = clamp1(need, 0.0f, max_push) / th_len;
        const float t2 = dtheta * dtheta;
        const float cs = (dtheta <= 0.4f) ? (1.0f - t2 * (0.5f - t2 * (1.0f / 24.0f))) : cosf(dtheta);
        const float sn = (dtheta <= 0.4f) ? (dtheta * (1.0f - t2 * (1.0f / 6.0f))) : sinf(dtheta);
        const float omc = 1.0f - cs;
        const auto rot_pt = [&](int idx) {
            float v[3], axv[3];
            sub3(pos[idx], pos[hp], v);
            cross3(ax, v, axv);
            const float ad = dot3(ax, v) * omc;
            for (int k = 0; k < 3; ++k) pos[idx][k] = pos[hp][k] + v[k] * cs + axv[k] * sn + ax[k] * ad;
        };
        rot_pt(kn);
        if (inv_mass[ft] > 0.0f) rot_pt(ft);
    }
}

// Minimum separation between pairs of active points that could otherwise collapse (e.g. SPINE vs HEAD).
void separate_pairs(const float keep[3][3], const float eff_inv[RAGDOLL_POINTS], float pos[RAGDOLL_POINTS][3]) {
    for (int kp = 0; kp < 3; ++kp) {
        const int a = int(keep[kp][0]), b = int(keep[kp][1]);
        const float min_d = keep[kp][2];
        if (!(min_d > 0.0f) || !(eff_inv[a] > 0.0f && eff_inv[b] > 0.0f)) continue;
        float d[3];
        sub3(pos[b], pos[a], d);
        const float d2 = dot3(d, d);
        if (d2 >= min_d * min_d) continue;
        const float dist = sqrtf(d2);
        float dir[3];
        if (dist > 1e-4f) {
            const float inv = 1.0f / dist;
            dir[0] = d[0] * inv, dir[1] = d[1] * inv, dir[2] = d[2] * inv;
        } else {
            dir[0] = 0.0f, dir[1] = 0.0f, dir[2] = 1.0f;
        }
        const float wsum = eff_inv[a] + eff_inv[b];
        const float push = (min_d - dist) / wsum;
        for (int k = 0; k < 3; ++k) {
            pos[a][k] -= dir[k] * push * eff_inv[a];
            pos[b][k] += dir[k] * push * eff_inv[b];
        }
    }
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (!(eff_inv[i] > 0.0f)) continue;
        for (int j = i + 1; j < RAGDOLL_POINTS; ++j) {
            if (!(eff_inv[j] > 0.0f)) continue;
            float d[3];
            sub3(pos[j], pos[i], d);
            const float d2 = dot3(d, d);
            constexpr float min_d = 4.0f;
            if (d2 >= min_d * min_d) continue;
            const float dist = sqrtf(d2);
            float dir[3];
            if (dist > 1e-4f) {
                const float inv = 1.0f / dist;
                dir[0] = d[0] * inv, dir[1] = d[1] * inv, dir[2] = d[2] * inv;
            } else {
                dir[0] = float((i & 1) ? 1 : -1) * 0.577f;
                dir[1] = float((j & 1) ? 1 : -1) * 0.577f;
                dir[2] = 0.577f;
            }
            const float wsum = eff_inv[i] + eff_inv[j];
            const float push = (min_d - dist) / wsum;
            for (int k = 0; k < 3; ++k) {
                pos[i][k] -= dir[k] * push * eff_inv[i];
                pos[j][k] += dir[k] * push * eff_inv[j];
            }
        }
    }
}

} // namespace

// Checks whether the segment from `a` to `b` hits any room triangle or solid box.
bool stick_hit(const RoomHeader *room, const RagdollSolids &solids, const float a[3], const float b[3], float normal[3],
               const LocalSolids *ls, float min_t, float max_t) {
    float d[3];
    sub3(b, a, d);
    const float reach = len3(d);
    if (!(reach > 1e-4f)) return false;
    const float inv = 1.0f / reach;
    const float dir[3] = {d[0] * inv, d[1] * inv, d[2] * inv};
    const float qlo[3] = {fminf(a[0], b[0]), fminf(a[1], b[1]), fminf(a[2], b[2])};
    const float qhi[3] = {fmaxf(a[0], b[0]), fmaxf(a[1], b[1]), fmaxf(a[2], b[2])};
    bool hit = false;
    float best_t = 1.0f;
    if (ls && ls->tris_valid && local_covers(*ls, qlo, qhi)) {
        float best = reach;
        int found = -1;
        for (int i = 0; i < ls->tri_count; ++i) {
            const LocalTri &lt = ls->tris[i];
            if (!aabb_hits(qlo, qhi, lt.lo, lt.hi)) continue;
            if (local_ray_tri(lt, a, dir, best)) found = i;
        }
        if (found >= 0) {
            const float t = best * inv;
            if (t > min_t && t < max_t) {
                hit = true;
                best_t = t;
                const float *n = ls->tris[found].n;
                const float side = dot3(n, dir) > 0.0f ? -1.0f : 1.0f;
                normal[0] = n[0] * side, normal[1] = n[1] * side, normal[2] = n[2] * side;
            }
        }
    } else {
        RayHit rh;
        if (ray_room(room, a, dir, reach, rh)) {
            const float t = rh.distance * inv;
            if (t > min_t && t < max_t) {
                hit = true;
                best_t = t;
                normal[0] = rh.normal[0];
                normal[1] = rh.normal[1];
                normal[2] = rh.normal[2];
            }
        }
    }
    const bool use_lbox = ls && ls->boxes_valid && local_covers(*ls, qlo, qhi);
    const int nbox = use_lbox ? ls->box_count : (solids.boxes && solids.count > 0 ? solids.count : 0);
    for (int i = 0; i < nbox; ++i) {
        const RagdollBox *bx = nullptr;
        if (use_lbox) {
            if (!aabb_hits(qlo, qhi, ls->boxes[i].lo, ls->boxes[i].hi)) continue;
            bx = ls->boxes[i].box;
        } else {
            if (!valid_box(solids.boxes[i])) continue;
            bx = &solids.boxes[i];
        }
        float n[3];
        float t = best_t;
        if (ray_box(*bx, a, b, t, n) && t > min_t && t < max_t) {
            hit = true;
            best_t = t;
            normal[0] = n[0];
            normal[1] = n[1];
            normal[2] = n[2];
        }
    }
    return hit;
}

// Sweeps a sphere of `radius` from `from` towards `to` through room solids and solid boxes.
// Returns the safe travel distance along `dir` (with SLIDE_BACKOFF on contact so resting points can slide).
void sweep_ball(const RoomHeader *room, const RagdollSolids &solids, const float from[3], const float to[3], float radius, float out[3], bool &hit,
                const LocalSolids &ls) {
    hit = false;
    float d[3];
    sub3(to, from, d);
    const float reach = len3(d);
    if (!(reach > 1e-5f) || !finite3(d)) {
        out[0] = from[0];
        out[1] = from[1];
        out[2] = from[2];
        return;
    }
    const float inv = 1.0f / reach;
    const float dir[3] = {d[0] * inv, d[1] * inv, d[2] * inv};
    const float query = reach + SLIDE_BACKOFF;
    const float end_p[3] = {from[0] + dir[0] * query, from[1] + dir[1] * query, from[2] + dir[2] * query};
    const float qlo[3] = {fminf(from[0], end_p[0]) - radius, fminf(from[1], end_p[1]) - radius, fminf(from[2], end_p[2]) - radius};
    const float qhi[3] = {fmaxf(from[0], end_p[0]) + radius, fmaxf(from[1], end_p[1]) + radius, fmaxf(from[2], end_p[2]) + radius};
    float best = query;
    if (ls.tris_valid && local_covers(ls, qlo, qhi)) {
        for (int i = 0; i < ls.tri_count; ++i) {
            const LocalTri &lt = ls.tris[i];
            if (!aabb_hits(qlo, qhi, lt.lo, lt.hi)) continue;
            const float dd[3] = {from[0] - lt.c[0][0], from[1] - lt.c[0][1], from[2] - lt.c[0][2]};
            const float over = dot3(lt.n, dd);
            const float end_d = over + dot3(lt.n, dir) * best;
            const float away = radius + 2 * BALL_TOUCHES + 4e-5f * (fabsf(dd[0]) + fabsf(dd[1]) + fabsf(dd[2]) + best);
            if ((over > away && end_d > away) || (over < -away && end_d < -away)) continue;
            float t = 0.0f;
            int step = 0;
            for (; step < BALL_STEPS; ++step) {
                const float p[3] = {from[0] + dir[0] * t, from[1] + dir[1] * t, from[2] + dir[2] * t};
                const float free = local_apart(lt.c, p) - radius;
                if (!(free > BALL_TOUCHES)) {
                    best = t;
                    break;
                }
                t += free;
                if (t >= best) break;
            }
            if (step == BALL_STEPS && t < best) best = t;
            if (best <= 0.0f) {
                best = 0.0f;
                break;
            }
        }
    } else {
        best = ball_room(room, from, dir, query, radius);
    }
    if (best > 0.0f) {
        const bool use_lbox = ls.boxes_valid && local_covers(ls, qlo, qhi);
        const int nbox = use_lbox ? ls.box_count : (solids.boxes && solids.count > 0 ? solids.count : 0);
        for (int i = 0; i < nbox; ++i) {
            const RagdollBox *bx = nullptr;
            if (use_lbox) {
                if (!aabb_hits(qlo, qhi, ls.boxes[i].lo, ls.boxes[i].hi)) continue;
                bx = ls.boxes[i].box;
            } else {
                if (!valid_box(solids.boxes[i])) continue;
                bx = &solids.boxes[i];
            }
            const float b = ball_box(bx->frame, bx->low, bx->high, from, dir, best, radius);
            if (b < best) best = b;
        }
    }
    if (!(best >= 0.0f) || !finite1(best)) best = 0.0f;
    if (best < query) {
        hit = best < reach;
        best = best > SLIDE_BACKOFF ? best - SLIDE_BACKOFF : 0.0f;
    } else {
        best = reach;
    }
    out[0] = from[0] + dir[0] * best;
    out[1] = from[1] + dir[1] * best;
    out[2] = from[2] + dir[2] * best;
}

// Finds every solid face, edge, or corner near `start` (exact closest point, so edges of steps/boxes/walls
// never weld points to ball.cpp's TOUCHES = 0.05) and caches up to MAX_CONTACT_PLANES half-spaces to enforce
// inside SOLVE_ROUNDS and right before the single sweep_ball().
void collect_planes(const RoomHeader *room, const RagdollSolids &solids, const float start[3], float radius, ContactPlanes &cp,
                    const LocalSolids &ls) {
    cp.count = 0;
    cp.near_solid = false;
    const float push_reach = radius + FLOOR_CUSHION;
    const float reach = radius + PLANE_CACHE_PAD;
    const float low[3] = {start[0] - reach, start[1] - reach, start[2] - reach};
    const float high[3] = {start[0] + reach, start[1] + reach, start[2] + reach};

    if (ls.tris_valid && local_covers(ls, low, high)) {
        const float reach2 = reach * reach;
        for (int i = 0; i < ls.tri_count; ++i) {
            const LocalTri &lt = ls.tris[i];
            if (!aabb_hits(low, high, lt.lo, lt.hi)) continue;
            const float dd[3] = {start[0] - lt.c[0][0], start[1] - lt.c[0][1], start[2] - lt.c[0][2]};
            if (fabsf(dot3(lt.n, dd)) > reach + 0.25f) continue;
            float c[3] = {}, diff[3], n[3];
            closest_tri(lt.c, start, c);
            sub3(start, c, diff);
            const float dist2 = dot3(diff, diff);
            if (dist2 > 1e-10f && dist2 < reach2) {
                const float dist = sqrtf(dist2);
                const float inv = 1.0f / dist;
                n[0] = diff[0] * inv, n[1] = diff[1] * inv, n[2] = diff[2] * inv;
                add_plane(cp, n, dist, push_reach);
            }
        }
    } else {
        const RoomGrid *g = room_table<RoomGrid>(room, room->grid_offset);
        {
            const uint32_t *starts = room_table<uint32_t>(room, g->start_offset);
            const uint16_t *indices = room_table<uint16_t>(room, g->index_offset);
            const Solids rsolids(room);
            const SolidBox box(rsolids, low, high, 3);
            uint32_t cell[2][2];
            for (int i = 0; i < 2; ++i) {
                const float last = float(int((i ? g->down : g->across) - 1));
                cell[0][i] = uint32_t(int(clamp1((low[i] - g->origin[i]) / g->cell, 0.0f, last)));
                cell[1][i] = uint32_t(int(clamp1((high[i] - g->origin[i]) / g->cell, 0.0f, last)));
            }
            for (uint32_t y = cell[0][1]; y <= cell[1][1]; ++y)
                for (uint32_t x = cell[0][0]; x <= cell[1][0]; ++x) {
                    const uint32_t at = y * g->across + x;
                    for (uint32_t i = starts[at]; i < starts[at + 1]; ++i) {
                        if (box.misses(rsolids.all[indices[i]])) continue;
                        const Solid s = rsolids.open(indices[i]);
                        float c[3] = {}, diff[3], n[3];
                        closest_tri(s.corner, start, c);
                        sub3(start, c, diff);
                        const float dist = len3(diff);
                        if (dist > 1e-5f && dist < reach) {
                            const float inv = 1.0f / dist;
                            n[0] = diff[0] * inv, n[1] = diff[1] * inv, n[2] = diff[2] * inv;
                            add_plane(cp, n, dist, push_reach);
                        }
                    }
                }
        }
    }

    const bool use_lbox = ls.boxes_valid && local_covers(ls, low, high);
    const int nbox = use_lbox ? ls.box_count : (solids.boxes && solids.count > 0 ? solids.count : 0);
    const float reach2 = reach * reach;
    for (int i = 0; i < nbox; ++i) {
        const RagdollBox *bxp = nullptr;
        if (use_lbox) {
            if (!aabb_hits(low, high, ls.boxes[i].lo, ls.boxes[i].hi)) continue;
            bxp = ls.boxes[i].box;
        } else {
            if (!valid_box(solids.boxes[i])) continue;
            bxp = &solids.boxes[i];
        }
        const RagdollBox &bx = *bxp;
        const float to[3] = {start[0] - bx.frame.at[0], start[1] - bx.frame.at[1], start[2] - bx.frame.at[2]};
        float out[3];
        for (int k = 0; k < 3; ++k) {
            const float at = dot3(to, bx.frame.axis[k]);
            out[k] = at - clamp1(at, bx.low[k], bx.high[k]);
        }
        const float dist2 = dot3(out, out);
        if (dist2 > 1e-10f && dist2 < reach2) {
            const float dist = sqrtf(dist2);
            const float inv = 1.0f / dist;
            float n[3] = {0.0f, 0.0f, 0.0f};
            for (int k = 0; k < 3; ++k) {
                const float c = out[k] * inv;
                n[0] += bx.frame.axis[k][0] * c;
                n[1] += bx.frame.axis[k][1] * c;
                n[2] += bx.frame.axis[k][2] * c;
            }
            add_plane(cp, n, dist, push_reach);
        }
    }
}

void clamp_hips(const float anchor[3], float hips[3]) {
    const float dx = hips[0] - anchor[0];
    const float dy = hips[1] - anchor[1];
    const float d2 = dx * dx + dy * dy;
    if (d2 > HIP_CLAMP * HIP_CLAMP) {
        const float s = HIP_CLAMP / sqrtf(d2);
        hips[0] = anchor[0] + dx * s;
        hips[1] = anchor[1] + dy * s;
    }
}

// Bounded single-substep work (ANSWERS.md #44.3/#56.4, no escape search):
// - <= 1 build_local_solids per frame (reused across substeps while body stays inside padded AABB; tight-box retry on > 128 overflow; <= 128 tris, <= 8 boxes in ascending room order)
// - 16 collect_planes (<= 1,152 tri/box checks)
// - 8+2 solver rounds (222 solve_stick, 8 separate_pairs = 984 dist2 pairs, 10 solve_hip_flex = 20 legs, 40 solve_hinge, <= 160 apply_planes)
// - 16 sweep_ball (<= 64 tris + <= 8 boxes each)
// - 15 structural stick_hit checks at `next` (+15 at step 0), linear [start, next] rollback (<= 5 cached stick_hit per hitting stick),
//   at most 2 LocalSolids-only single-endpoint normal/up-perp nudges per substep across the whole body (never calls ball_room),
//   plus <= 2 monotonic revert-to-start closure passes when an endpoint moved.
//   Failing to clear within 3 consecutive steps falls back to D1.
void step_once(Ragdoll &r, const RoomHeader *room, const RagdollSolids &solids, LocalSolids &local, bool &local_ready) {
    float start[RAGDOLL_POINTS][3];
    float want[RAGDOLL_POINTS][3];
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        for (int k = 0; k < 3; ++k) {
            start[i][k] = r.points[i].at[k];
            want[i][k] = start[i][k];
        }
    }

    // Constant light air drag (no global settle damping ramp — resting comes from ground contact friction).
    const float damp = BASE_DAMPING;
    const float max_disp = MAX_SPEED * SUBSTEP;
    const float grav_disp = GRAVITY * SUBSTEP * SUBSTEP;
    float v_in[RAGDOLL_POINTS][3] = {};
    float body_max_free = grav_disp;
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (!(r.inv_mass[i] > 0.0f)) continue;
        float v[3];
        for (int k = 0; k < 3; ++k) v[k] = (start[i][k] - r.prev[i][k]) * damp;
        const float vl = len3(v);
        if (vl > max_disp) {
            const float s = max_disp / vl;
            v[0] *= s;
            v[1] *= s;
            v[2] *= s;
        }
        v_in[i][0] = v[0], v_in[i][1] = v[1], v_in[i][2] = v[2];
        want[i][0] = start[i][0] + v[0];
        want[i][1] = start[i][1] + v[1];
        want[i][2] = start[i][2] + v[2] - grav_disp;
        const float free_d[3] = {v[0], v[1], v[2] - grav_disp};
        const float fd = len3(free_d);
        if (fd > body_max_free) body_max_free = fd;
    }

    // Cache nearby solid planes once before SOLVE_ROUNDS, and enforce them on `want` in every round
    // and right before sweep_ball so stick corrections never push grounded points into floors/walls
    // where ball_room/ball_box would reject the tangent slide component (TOUCHES = 0.05).
    // Reuse the frame's body-scoped LocalSolids (<= 64 tris, <= 8 boxes) across both substeps while
    // every point remains inside its padded AABB; rebuild only when a point nears the boundary.
    float b_lo[3] = {1e30f, 1e30f, 1e30f}, b_hi[3] = {-1e30f, -1e30f, -1e30f};
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (!(r.inv_mass[i] > 0.0f)) continue;
        const float pad = r.points[i].radius + PLANE_CACHE_PAD + 4.0f;
        for (int k = 0; k < 3; ++k) {
            b_lo[k] = fminf(b_lo[k], fminf(start[i][k], want[i][k]) - pad);
            b_hi[k] = fmaxf(b_hi[k], fmaxf(start[i][k], want[i][k]) + pad);
        }
    }
    if (!local_ready || !local_covers(local, b_lo, b_hi)) {
        float build_lo[3], build_hi[3];
        for (int i = 0; i < 3; ++i) build_lo[i] = b_lo[i], build_hi[i] = b_hi[i];
        // Predict motion over 2 substeps + small margin so resting/slow bodies stay tight without extra triangles.
        for (int i = 0; i < RAGDOLL_POINTS; ++i) {
            if (!(r.inv_mass[i] > 0.0f)) continue;
            const float pad = r.points[i].radius + PLANE_CACHE_PAD + 4.0f;
            for (int k = 0; k < 3; ++k) {
                const float pred = want[i][k] + (want[i][k] - start[i][k]) + (k == 2 ? -grav_disp : 0.0f);
                build_lo[k] = fminf(build_lo[k], pred - pad - 2.0f);
                build_hi[k] = fmaxf(build_hi[k], pred + pad + 2.0f);
            }
        }
        build_local_solids(room, solids, build_lo, build_hi, local);
        if (!local.tris_valid) build_local_solids(room, solids, b_lo, b_hi, local);
        local_ready = true;
    }

    ContactPlanes planes[RAGDOLL_POINTS];
    float eff_inv[RAGDOLL_POINTS];
    bool near_solid[RAGDOLL_POINTS] = {};
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        eff_inv[i] = r.inv_mass[i];
        planes[i].count = 0;
        planes[i].near_solid = false;
        if (r.inv_mass[i] > 0.0f) {
            collect_planes(room, solids, start[i], r.points[i].radius, planes[i], local);
            if (planes[i].count > 0) apply_planes(planes[i], start[i], want[i]);
            if (planes[i].near_solid) {
                eff_inv[i] = r.inv_mass[i] * 0.25f;
                near_solid[i] = true;
            }
        }
    }

    // Precompute anti-collapse minimums and hinge cosines once per substep.
    // All four queried pairs have a < b, matching ragdoll_start's insertion order.
    const auto stick_len = [&](int a, int b) {
        for (int s = 0; s < r.stick_count; ++s)
            if (r.sticks[s].a == a && r.sticks[s].b == b) return r.sticks[s].length;
        return 0.0f;
    };
    const float spine_chain = stick_len(RAGDOLL_HIPS, RAGDOLL_SPINE) + stick_len(RAGDOLL_SPINE, RAGDOLL_CHEST);
    const float head_chain = stick_len(RAGDOLL_SPINE, RAGDOLL_CHEST) + stick_len(RAGDOLL_CHEST, RAGDOLL_HEAD);
    const float hip_span = stick_len(RAGDOLL_L_HIP, RAGDOLL_R_HIP);
    const float keep[3][3] = {
        {float(RAGDOLL_SPINE), float(RAGDOLL_HEAD), head_chain > 0.0f ? fminf(18.0f, 0.75f * head_chain) : 0.0f},
        {float(RAGDOLL_HIPS), float(RAGDOLL_CHEST), spine_chain > 0.0f ? fminf(20.0f, 0.75f * spine_chain) : 0.0f},
        {float(RAGDOLL_L_HIP), float(RAGDOLL_R_HIP), hip_span > 0.0f ? fminf(12.0f, 0.75f * hip_span) : 0.0f},
    };
    float cos_max_bend[RAGDOLL_HINGES] = {};
    for (int h = 0; h < r.hinge_count; ++h)
        cos_max_bend[h] = cosf(r.hinges[h].max_bend);

    // Law 19.25: solve soft bracing sticks first, then pair separation & hinges, then rigid structural
    // sticks, then contact planes. Track positional bias from hinges and pair separation so they act as
    // inelastic joint/anti-collapse limits and never inject active-motor velocity into `r.prev` (§17.1).
    float bias[RAGDOLL_POINTS][3] = {};
    float snap[RAGDOLL_POINTS][3];
    const float hip_push = (r.age < 1.5f) ? 0.35f : 0.08f;
    const float hinge_push = (r.age < 1.0f) ? 0.35f : 0.15f;
    const float post_hip_push = (r.age < 1.5f) ? 0.15f : 0.08f;
    for (int round = 0; round < SOLVE_ROUNDS + 2; ++round) {
        if (round < SOLVE_ROUNDS) {
            for (int s = 0; s < r.stick_count; ++s)
                if (!r.sticks[s].structural) {
                    const bool pelvis_brace = (r.sticks[s].a == RAGDOLL_L_HIP && r.sticks[s].b == RAGDOLL_R_HIP);
                    solve_stick(r.sticks[s], eff_inv, want, pelvis_brace ? 0.70f : 0.25f);
                }
            // #195.1 (B3) / #216 (B4) (law 19.34): standing-pose strength decay and foot hold.
            if (r.strength_on == 1 && r.age < STRENGTH_MAX_T) {
                for (int es = 0; es < RAGDOLL_STRENGTH_STICKS; ++es) {
                    if (r.age >= STRENGTH_T[es] || !(r.strength_len[es] > MIN_STICK)) continue;
                    const float u = 1.0f - r.age / STRENGTH_T[es];
                    const RagdollStick tmp{STRENGTH_PAIRS[es][0], STRENGTH_PAIRS[es][1], 0, 0, r.strength_len[es]};
                    solve_stick(tmp, eff_inv, want, STRENGTH_K[es] * u * u);
                }
                if (r.age < STRENGTH_FOOT_T) {
                    const float fk = STRENGTH_FOOT_K * (1.0f - r.age / STRENGTH_FOOT_T);
                    static constexpr uint8_t FIDX[2] = {RAGDOLL_L_FOOT, RAGDOLL_R_FOOT};
                    for (int f = 0; f < 2; ++f) {
                        const uint8_t pi = FIDX[f];
                        if (!(eff_inv[pi] > 0.0f)) continue;
                        for (int k = 0; k < 3; ++k) want[pi][k] += (r.foot_anchor[f][k] - want[pi][k]) * fk;
                    }
                }
            } else if (r.strength_on == 2) {
                // #216.1: legs hold until trunk leans >= 35 deg (or 0.50 s max), so body topples over feet.
                if (r.tip_age < 0.0f) {
                    const float max_t = (r.tip_age < -1.5f) ? 0.12f : B4_TIP_MAX_T;
                    float cos_lean = 1.0f;
                    if (r.inv_mass[RAGDOLL_CHEST] > 0.0f && r.inv_mass[RAGDOLL_HIPS] > 0.0f) {
                        float up[3];
                        sub3(want[RAGDOLL_CHEST], want[RAGDOLL_HIPS], up);
                        const float ul = len3(up);
                        if (ul > 1.0f) cos_lean = clamp1(up[2] / ul, -1.0f, 1.0f);
                    }
                    if (cos_lean <= B4_TIP_COS || r.age >= max_t) r.tip_age = r.age;
                }
                const float dt_tip = (r.tip_age >= 0.0f) ? (r.age - r.tip_age) : -1.0f;
                const float leg_u = r.tossed ? 0.0f : (dt_tip < 0.0f) ? 1.0f : clamp1(1.0f - dt_tip / B4_LEG_RELEASE_T, 0.0f, 1.0f);
                const float foot_u = r.tossed ? 0.0f : (dt_tip < 0.0f) ? 1.0f : clamp1(1.0f - dt_tip / B4_FOOT_RELEASE_T, 0.0f, 1.0f);
                const float trunk_u = (dt_tip < 0.0f) ? 1.0f : clamp1(1.0f - dt_tip / B4_TRUNK_RELEASE_T, 0.0f, 1.0f);
                if (trunk_u > 0.0f) {
                    for (int es = 0; es < RAGDOLL_STRENGTH_STICKS; ++es) {
                        if (!(r.strength_len[es] > MIN_STICK)) continue;
                        const bool is_leg = (es == 3 || es == 4);
                        const bool is_arm = (es == 5 || es == 6);
                        const float u = is_leg ? leg_u : trunk_u;
                        if (!(u > 0.0f)) continue;
                        const float k0 = is_leg ? 0.85f : (is_arm ? 0.45f : 0.90f);
                        const RagdollStick tmp{STRENGTH_PAIRS[es][0], STRENGTH_PAIRS[es][1], 0, 0, r.strength_len[es]};
                        solve_stick(tmp, eff_inv, want, k0 * u * u);
                    }
                }
                if (foot_u > 0.0f) {
                    const float fk = 0.92f * foot_u;
                    static constexpr uint8_t FIDX[2] = {RAGDOLL_L_FOOT, RAGDOLL_R_FOOT};
                    for (int f = 0; f < 2; ++f) {
                        const uint8_t pi = FIDX[f];
                        if (!(eff_inv[pi] > 0.0f)) continue;
                        for (int k = 0; k < 3; ++k) want[pi][k] += (r.foot_anchor[f][k] - want[pi][k]) * fk;
                    }
                }
                // #216.3: weak pull towards lying long for 0.5 s once chest drops < 40 above ground.
                // Skip HIPS-FOOT (ss = 2, 3) so lying-long stretch does not side-load bent knees.
                if (r.chest_down_age < 0.0f && r.inv_mass[RAGDOLL_CHEST] > 0.0f && r.points[RAGDOLL_CHEST].at[2] < r.anchor[2] - 22.0f)
                    r.chest_down_age = r.age;
                if (r.chest_down_age >= 0.0f) {
                    const float sd = r.age - r.chest_down_age;
                    if (sd >= 0.0f && sd < B4_STRETCH_T) {
                        const float su = 1.0f - sd / B4_STRETCH_T;
                        const float sk = B4_STRETCH_K * su;
                        for (int ss = 0; ss < 2; ++ss) {
                            if (!(r.stretch_len[ss] > MIN_STICK)) continue;
                            const uint8_t a = STRETCH_PAIRS[ss][0], b = STRETCH_PAIRS[ss][1];
                            const float wa = eff_inv[a], wb = eff_inv[b], ws = wa + wb;
                            if (!(ws > 0.0f)) continue;
                            float d[3];
                            sub3(want[b], want[a], d);
                            const float cur = len3(d);
                            if (cur < r.stretch_len[ss] && cur > 1e-4f) {
                                const float diff = (r.stretch_len[ss] - cur) / cur * sk;
                                for (int k = 0; k < 3; ++k) {
                                    const float mv = d[k] * diff;
                                    want[a][k] -= mv * (wa / ws);
                                    want[b][k] += mv * (wb / ws);
                                }
                            }
                        }
                    }
                }
            }
        }
        memcpy(snap, want, sizeof snap);
        if (round < SOLVE_ROUNDS) separate_pairs(keep, eff_inv, want);
        // #216.2: 5 one-sided minimum-distance sticks (never fold in two; zero pull when extended).
        if (r.strength_on == 2 && round < SOLVE_ROUNDS) {
            const bool wall_slide = (r.tip_age >= 0.0f && r.age - r.tip_age > 0.25f);
            bool torso_wall_propped = false;
            const bool chest_high = (r.inv_mass[RAGDOLL_CHEST] > 0.0f && r.inv_mass[RAGDOLL_HIPS] > 0.0f &&
                                     want[RAGDOLL_CHEST][2] - want[RAGDOLL_HIPS][2] > 20.0f);
            if (r.age > 0.65f && chest_high) {
                static constexpr uint8_t WU[6] = {RAGDOLL_HIPS, RAGDOLL_SPINE, RAGDOLL_CHEST, RAGDOLL_HEAD, RAGDOLL_L_SHOULDER, RAGDOLL_R_SHOULDER};
                for (uint8_t u : WU)
                    for (int p = 0; p < planes[u].count; ++p)
                        if (fabsf(planes[u].n[p][2]) < 0.5f) torso_wall_propped = true;
            }
            const bool late_high = (r.age > 1.15f && chest_high);
            const float prop_fade = torso_wall_propped ? clamp1(1.0f - (r.age - 0.65f) / 0.35f, 0.0f, 1.0f)
                                  : late_high          ? clamp1(1.0f - (r.age - 1.15f) / 0.35f, 0.0f, 1.0f)
                                                       : 1.0f;
            for (int ms = 0; ms < RAGDOLL_MIN_STICKS; ++ms) {
                if (!(r.min_len[ms] > MIN_STICK)) continue;
                const bool is_ck = (ms == 0 || ms == 1);
                const bool is_hf = (ms == 2 || ms == 3);
                float mk = (is_hf && wall_slide) ? 0.50f : 0.60f;
                if (torso_wall_propped || late_high) {
                    if (is_hf) mk *= prop_fade;
                    else if (is_ck) mk = 0.0f;
                }
                if (!(mk > 0.0f)) continue;
                const uint8_t a = MIN_PAIRS[ms][0], b = MIN_PAIRS[ms][1];
                const float wa = eff_inv[a], wb = eff_inv[b], ws = wa + wb;
                if (!(ws > 0.0f)) continue;
                float req = r.min_len[ms];
                if (is_ck && r.inv_mass[RAGDOLL_HIPS] > 0.0f && wa > 0.0f && wb > 0.0f) {
                    const float la = dist3(want[RAGDOLL_CHEST], want[RAGDOLL_HIPS]);
                    const float lb = dist3(want[b], want[RAGDOLL_HIPS]);
                    if (la > MIN_STICK && lb > MIN_STICK) {
                        constexpr float COS83 = 0.1218693f;
                        const float dyn = sqrtf(fmaxf(0.0f, la * la + lb * lb - 2.0f * la * lb * COS83));
                        if (dyn > req) req = dyn;
                    }
                }
                float d[3];
                sub3(want[b], want[a], d);
                const float cur = len3(d);
                if (cur < req && cur > 1e-4f) {
                    const float diff = (req - cur) / cur * mk;
                    for (int k = 0; k < 3; ++k) {
                        const float mv = d[k] * diff;
                        want[a][k] -= mv * (wa / ws);
                        want[b][k] += mv * (wb / ws);
                    }
                }
            }
        }
        solve_hip_flex(eff_inv, planes, want, round < SOLVE_ROUNDS ? hip_push : post_hip_push);
        for (int h = 0; h < r.hinge_count; ++h)
            solve_hinge(r.hinges[h], eff_inv, planes, want, round < SOLVE_ROUNDS ? hinge_push : 0.15f, cos_max_bend[h]);
        for (int i = 0; i < RAGDOLL_POINTS; ++i)
            for (int k = 0; k < 3; ++k) bias[i][k] += want[i][k] - snap[i][k];
        for (int s = 0; s < r.stick_count; ++s)
            if (r.sticks[s].structural) solve_stick(r.sticks[s], eff_inv, want, 1.0f);
        clamp_hips_body(r.anchor, want, r.inv_mass);
        for (int i = 0; i < RAGDOLL_POINTS; ++i)
            if (r.inv_mass[i] > 0.0f && planes[i].count > 0) apply_planes(planes[i], start[i], want[i]);
    }
    // Keep HIPS strictly within RAGDOLL_HIP_LIMIT without pulling HIPS away from the wall plane.
    {
        const float hx = want[RAGDOLL_HIPS][0] - r.anchor[0];
        const float hy = want[RAGDOLL_HIPS][1] - r.anchor[1];
        if (hx * hx + hy * hy > HIP_CLAMP * HIP_CLAMP) {
            const float sx = start[RAGDOLL_HIPS][0] - r.anchor[0];
            const float sy = start[RAGDOLL_HIPS][1] - r.anchor[1];
            if (sx * sx + sy * sy <= HIP_CLAMP * HIP_CLAMP) {
                const float dx = want[RAGDOLL_HIPS][0] - start[RAGDOLL_HIPS][0];
                const float dy = want[RAGDOLL_HIPS][1] - start[RAGDOLL_HIPS][1];
                const float a = dx * dx + dy * dy;
                if (a > 1e-8f) {
                    const float b = 2.0f * (sx * dx + sy * dy);
                    const float c = sx * sx + sy * sy - HIP_CLAMP * HIP_CLAMP;
                    const float disc = fmaxf(0.0f, b * b - 4.0f * a * c);
                    const float t = clamp1((-b + sqrtf(disc)) / (2.0f * a), 0.0f, 1.0f);
                    want[RAGDOLL_HIPS][0] = start[RAGDOLL_HIPS][0] + dx * t;
                    want[RAGDOLL_HIPS][1] = start[RAGDOLL_HIPS][1] + dy * t;
                    want[RAGDOLL_HIPS][2] = start[RAGDOLL_HIPS][2] + (want[RAGDOLL_HIPS][2] - start[RAGDOLL_HIPS][2]) * t;
                } else {
                    want[RAGDOLL_HIPS][0] = start[RAGDOLL_HIPS][0];
                    want[RAGDOLL_HIPS][1] = start[RAGDOLL_HIPS][1];
                }
            } else {
                clamp_hips(r.anchor, want[RAGDOLL_HIPS]);
            }
        }
    }

    // ANSWERS.md #44.3: no escape search in a fight. On step 0 verify no stick starts straddling a solid;
    // any hit hands the body to D1 immediately in the same picture.
    if (r.steps == 0) {
        for (int s = 0; s < r.stick_count; ++s) {
            const RagdollStick &st = r.sticks[s];
            if (!st.structural) continue;
            float n[3];
            if (stick_hit(room, solids, start[st.a], start[st.b], n, &local)) {
                fail_to_d1(r);
                return;
            }
        }
    }

    // Law 19.25: sweep every active point ONCE from its previous clear position via ball_room and ball_box.
    float next[RAGDOLL_POINTS][3];
    bool hit_pt[RAGDOLL_POINTS] = {};
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (!(r.inv_mass[i] > 0.0f)) {
            next[i][0] = start[i][0];
            next[i][1] = start[i][1];
            next[i][2] = start[i][2];
            continue;
        }
        sweep_ball(room, solids, start[i], want[i], r.points[i].radius, next[i], hit_pt[i], local);
    }

    // Law 19.27 & ANSWERS.md #44.3: check all 15 structural sticks at `next` without any escape search.
    // Linear [start, next] rollback runs on hitting sticks; only when rollback leaves `!cleared` may
    // at most 2 total LocalSolids-only single-endpoint normal nudges run per substep across the body.
    bool rolled[RAGDOLL_POINTS] = {};
    uint32_t hits = 0;
    int nudges_left = 2;
    bool any_fixed = false;
    for (int s = 0; s < r.stick_count; ++s) {
        const RagdollStick &st = r.sticks[s];
        if (!st.structural) {
            r.stick_bad_steps[s] = 0;
            continue;
        }
        float cross_n[3];
        if (!stick_hit(room, solids, next[st.a], next[st.b], cross_n, &local)) {
            r.stick_bad_steps[s] = 0;
            continue;
        }
        float chosen_a = 0.0f, chosen_b = 0.0f;
        bool cleared = false;
        static constexpr float alphas[3] = {0.75f, 0.5f, 0.25f};
        for (float alpha : alphas) {
            const float ta[3] = {start[st.a][0] + (next[st.a][0] - start[st.a][0]) * alpha,
                                 start[st.a][1] + (next[st.a][1] - start[st.a][1]) * alpha,
                                 start[st.a][2] + (next[st.a][2] - start[st.a][2]) * alpha};
            const float tb[3] = {start[st.b][0] + (next[st.b][0] - start[st.b][0]) * alpha,
                                 start[st.b][1] + (next[st.b][1] - start[st.b][1]) * alpha,
                                 start[st.b][2] + (next[st.b][2] - start[st.b][2]) * alpha};
            float tmp_n[3];
            if (!stick_hit(room, solids, ta, tb, tmp_n, &local)) {
                chosen_a = chosen_b = alpha;
                cleared = true;
                break;
            }
        }
        if (!cleared) {
            float tmp_n[3];
            if (!stick_hit(room, solids, start[st.a], next[st.b], tmp_n, &local)) {
                chosen_a = 0.0f;
                chosen_b = 1.0f;
                cleared = true;
            } else if (!stick_hit(room, solids, next[st.a], start[st.b], tmp_n, &local)) {
                chosen_a = 1.0f;
                chosen_b = 0.0f;
                cleared = true;
            }
        }
        if (cleared) {
            for (int k = 0; k < 3; ++k) {
                if (chosen_a < 1.0f) next[st.a][k] = start[st.a][k] + (next[st.a][k] - start[st.a][k]) * chosen_a;
                if (chosen_b < 1.0f) next[st.b][k] = start[st.b][k] + (next[st.b][k] - start[st.b][k]) * chosen_b;
            }
            if (chosen_a < 1.0f) rolled[st.a] = true;
            if (chosen_b < 1.0f) rolled[st.b] = true;
            any_fixed = true;
            r.stick_bad_steps[s] = 0;
            continue;
        }
        // Bounded LocalSolids-only single-endpoint normal nudges (at most 2 across the whole body/substep),
        // picking the freer endpoint and projecting onto the stick-length sphere around `start[fix]`.
        // add_stick guarantees both endpoints of every structural stick are active (inv_mass > 0).
        const uint8_t mv = (near_solid[st.b] && !near_solid[st.a]) ? st.a : st.b;
        const uint8_t fix = (mv == st.b) ? st.a : st.b;
        if (nudges_left > 0 && local.tris_valid && local.boxes_valid) {
            const float rad_mv = r.points[mv].radius;
            float sd[3], side[3], perp[3];
            sub3(next[mv], next[fix], sd);
            cross3(cross_n, sd, side);
            const bool has_perp = norm3(side, perp, 1e-4f);
            // Flip `perp` upward so floor-pinned limbs lift over edges instead of driving into the floor.
            if (has_perp && perp[2] < 0.0f) perp[0] = -perp[0], perp[1] = -perp[1], perp[2] = -perp[2];
            for (int attempt = 0; attempt < 2 && nudges_left > 0 && !cleared; ++attempt) {
                const float *nd = (attempt == 0) ? cross_n : (has_perp ? perp : cross_n);
                const float scale = (attempt == 0 || has_perp) ? 2.5f : -2.5f;
                float raw[3] = {
                    next[mv][0] + nd[0] * scale - start[fix][0],
                    next[mv][1] + nd[1] * scale - start[fix][1],
                    next[mv][2] + nd[2] * scale - start[fix][2],
                };
                float dir[3];
                if (!norm3(raw, dir, 1e-4f)) continue;
                const float target[3] = {
                    start[fix][0] + dir[0] * st.length,
                    start[fix][1] + dir[1] * st.length,
                    start[fix][2] + dir[2] * st.length,
                };
                const float qpad = rad_mv + SLIDE_BACKOFF;
                const float qlo[3] = {fminf(start[mv][0], target[0]) - qpad, fminf(start[mv][1], target[1]) - qpad,
                                      fminf(start[mv][2], target[2]) - qpad};
                const float qhi[3] = {fmaxf(start[mv][0], target[0]) + qpad, fmaxf(start[mv][1], target[1]) + qpad,
                                      fmaxf(start[mv][2], target[2]) + qpad};
                if (!local_covers(local, qlo, qhi)) continue;
                --nudges_left;
                float cand[3];
                bool cand_hit = false;
                sweep_ball(room, solids, start[mv], target, rad_mv, cand, cand_hit, local);
                float tmp_n[3];
                if (!stick_hit(room, solids, start[fix], cand, tmp_n, &local)) {
                    for (int k = 0; k < 3; ++k) {
                        next[fix][k] = start[fix][k];
                        next[mv][k] = cand[k];
                    }
                    rolled[fix] = true;
                    rolled[mv] = true;
                    any_fixed = true;
                    cleared = true;
                }
            }
        }
        if (!cleared) {
            for (int k = 0; k < 3; ++k) {
                next[st.a][k] = start[st.a][k];
                next[st.b][k] = start[st.b][k];
            }
            rolled[st.a] = true;
            rolled[st.b] = true;
            any_fixed = true;
            ++hits;
            if (r.stick_bad_steps[s] < 255) ++r.stick_bad_steps[s];
            if (r.stick_bad_steps[s] > RAGDOLL_MAX_BAD_STICK_STEPS) {
                fail_to_d1(r);
                return;
            }
        } else {
            r.stick_bad_steps[s] = 0;
        }
    }
    // Monotonic revert closure (<= 2 passes) so fixing one stick never leaves a neighbor crossing a solid.
    if (any_fixed) {
        for (int pass = 0; pass < 2; ++pass) {
            bool any_more = false;
            for (int s = 0; s < r.stick_count; ++s) {
                const RagdollStick &st = r.sticks[s];
                if (!st.structural) continue;
                float tmp_n[3];
                if (stick_hit(room, solids, next[st.a], next[st.b], tmp_n, &local)) {
                    for (int k = 0; k < 3; ++k) {
                        next[st.a][k] = start[st.a][k];
                        next[st.b][k] = start[st.b][k];
                    }
                    rolled[st.a] = true;
                    rolled[st.b] = true;
                    any_more = true;
                    if (stick_hit(room, solids, start[st.a], start[st.b], tmp_n, &local)) {
                        ++hits;
                        if (r.stick_bad_steps[s] < 255) ++r.stick_bad_steps[s];
                        if (r.stick_bad_steps[s] > RAGDOLL_MAX_BAD_STICK_STEPS) {
                            fail_to_d1(r);
                            return;
                        }
                    }
                }
            }
            if (!any_more) break;
        }
    }
    r.stick_hits = hits;

    float max_disp_step = 0.0f;
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (!(r.inv_mass[i] > 0.0f)) continue;
        const float dstep = dist3(next[i], start[i]);
        if (dstep > max_disp_step) max_disp_step = dstep;
        r.points[i].at[0] = next[i][0];
        r.points[i].at[1] = next[i][1];
        r.points[i].at[2] = next[i][2];
        const bool in_contact = hit_pt[i] || near_solid[i];

        // Compute outgoing inertial velocity separately from positional constraint corrections
        // (ANSWERS.md §17.1): contact normals kill bounce, touching points use Coulomb ground friction.
        float v_out[3];
        if (rolled[i]) {
            v_out[0] = v_in[i][0] * 0.25f;
            v_out[1] = v_in[i][1] * 0.25f;
            v_out[2] = v_in[i][2] * 0.25f;
        } else {
            sub3(next[i], start[i], v_out);
            const float b_len = len3(bias[i]);
            if (b_len > 1e-5f) {
                const float inv_b = 1.0f / b_len;
                const float b_hat[3] = {bias[i][0] * inv_b, bias[i][1] * inv_b, bias[i][2] * inv_b};
                const float v_free[3] = {v_in[i][0], v_in[i][1], v_in[i][2] - grav_disp};
                const float diff[3] = {v_out[0] - v_free[0], v_out[1] - v_free[1], v_out[2] - v_free[2]};
                const float inject = clamp1(dot3(diff, b_hat), 0.0f, b_len);
                v_out[0] -= b_hat[0] * inject;
                v_out[1] -= b_hat[1] * inject;
                v_out[2] -= b_hat[2] * inject;
                const float vn = dot3(v_out, b_hat);
                if (vn < 0.0f) {
                    v_out[0] -= b_hat[0] * vn;
                    v_out[1] -= b_hat[1] * vn;
                    v_out[2] -= b_hat[2] * vn;
                }
            }
            const float vl0 = len3(v_out);
            if (vl0 > body_max_free) {
                const float s = body_max_free / vl0;
                v_out[0] *= s;
                v_out[1] *= s;
                v_out[2] *= s;
            }
        }
        if (in_contact) {
            // Remove both inward and outward normal bounce against every nearby contact plane.
            for (int p = 0; p < planes[i].count; ++p) {
                const float vn = dot3(v_out, planes[i].n[p]);
                v_out[0] -= planes[i].n[p][0] * vn;
                v_out[1] -= planes[i].n[p][1] * vn;
                v_out[2] -= planes[i].n[p][2] * vn;
            }
            // #216.3: when leaning against a vertical wall/rock past 0.65 s, relax leg/foot ground grip
            // so boots slide out naturally instead of staying propped like a rigid ladder.
            bool wall_propped = false;
            if (r.strength_on == 2 && r.age > 0.65f &&
                (i == RAGDOLL_L_FOOT || i == RAGDOLL_R_FOOT || i == RAGDOLL_L_KNEE || i == RAGDOLL_R_KNEE)) {
                const bool chest_up = (r.inv_mass[RAGDOLL_CHEST] > 0.0f && r.inv_mass[RAGDOLL_HIPS] > 0.0f &&
                                       r.points[RAGDOLL_CHEST].at[2] - r.points[RAGDOLL_HIPS].at[2] > 20.0f);
                if (r.age > 1.15f && chest_up) {
                    wall_propped = true;
                } else {
                    static constexpr uint8_t WU[6] = {RAGDOLL_HIPS, RAGDOLL_SPINE, RAGDOLL_CHEST, RAGDOLL_HEAD, RAGDOLL_L_SHOULDER, RAGDOLL_R_SHOULDER};
                    for (uint8_t u : WU) {
                        for (int p = 0; p < planes[u].count; ++p)
                            if (fabsf(planes[u].n[p][2]) < 0.5f && r.points[RAGDOLL_CHEST].at[2] > r.anchor[2] - 32.0f)
                                wall_propped = true;
                    }
                }
            }
            const float vl = len3(v_out);
            const float mu = wall_propped ? 0.12f : GROUND_MU;
            const float drop = mu * grav_disp;
            if (vl <= drop) {
                v_out[0] = v_out[1] = v_out[2] = 0.0f;
            } else {
                const float s = ((vl - drop) / vl) * (wall_propped ? 0.96f : CONTACT_TAN_KEEP);
                v_out[0] *= s;
                v_out[1] *= s;
                v_out[2] *= s;
            }
        }
        r.prev[i][0] = next[i][0] - v_out[0];
        r.prev[i][1] = next[i][1] - v_out[1];
        r.prev[i][2] = next[i][2] - v_out[2];
    }

    // ANSWERS.md §17.4: falling more than 128 units below the death anchor aborts to D1 fallback.
    if (r.points[RAGDOLL_HIPS].at[2] < r.anchor[2] - DROP_LIMIT) {
        fail_to_d1(r);
        return;
    }

    r.age += SUBSTEP;
    ++r.steps;

    // ANSWERS.md #39.2: give up promptly on bodies trembling > 60 u/s for a full continuous second after 4 s.
    if (max_disp_step > FAST_SPEED_LIMIT * SUBSTEP) {
        r.calm_time = 0.0f;
        if (r.age >= FAST_CHECK_AGE - 1e-4f) {
            if (r.fast_steps < 255) ++r.fast_steps;
            if (r.fast_steps >= FAST_HOLD_STEPS) {
                fail_to_d1(r);
                return;
            }
        }
    } else {
        r.fast_steps = 0;
    }

    // Law 19.29: calm-window sleep detection (net motion over CALM_WINDOW suppresses micro-shiver false wakes).
    r.window_time += SUBSTEP;
    if (r.window_time >= CALM_WINDOW) {
        float max_move = 0.0f;
        for (int i = 0; i < RAGDOLL_POINTS; ++i) {
            if (!(r.inv_mass[i] > 0.0f)) continue;
            const float m = dist3(r.points[i].at, r.window_start[i]);
            if (m > max_move) max_move = m;
            r.window_start[i][0] = r.points[i].at[0];
            r.window_start[i][1] = r.points[i].at[1];
            r.window_start[i][2] = r.points[i].at[2];
        }
        if (max_move <= CALM_MOVE && hits == 0) r.calm_time += r.window_time;
        else r.calm_time = 0.0f;
        r.window_time = 0.0f;
    }

    float max_stick_err = 0.0f;
    for (int s = 0; s < r.stick_count; ++s) {
        const RagdollStick &st = r.sticks[s];
        if (!st.structural) continue;
        const float err = fabsf(dist3(r.points[st.a].at, r.points[st.b].at) / st.length - 1.0f);
        if (err > max_stick_err) max_stick_err = err;
    }

    // Law 19.29 & ANSWERS.md §17.2: only rest as valid (active == 1) when 19.27, 19.29, 19.30,
    // and the §17.4 drop limit all hold; at timeout, any invalid body falls back to D1 (active == 0).
    if (r.calm_time >= CALM_HOLD && ragdoll_valid_rest(r, room, solids, hits, max_stick_err, &local)) {
        clear_rest(r);
    } else if (r.age >= RAGDOLL_MAX_TIME - 1e-4f) {
        r.age = RAGDOLL_MAX_TIME;
        if (ragdoll_valid_rest(r, room, solids, hits, max_stick_err, &local)) clear_rest(r);
        else fail_to_d1(r);
    }
}

} // namespace ragdoll_internal
