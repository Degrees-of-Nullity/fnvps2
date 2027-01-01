// Fixed-size Verlet ragdoll solver setup, validation, and public entry points (compiled at -Os).
// Hot per-substep solver routines live in ragdoll_step.cpp (-O2) per ANSWERS.md #70.
// Platform-free: no PS2 headers, no heap allocation, no exceptions, no RTTI.
// Laws: docs/invariants.md 19.25 to 19.32.
#include "ragdoll_inner.h"

namespace ragdoll_internal {

namespace {

// Canonical skeleton parent table; HIPS (0) sweeps from `middle`.
constexpr int PARENT[RAGDOLL_POINTS] = {
    -1,                // HIPS
    RAGDOLL_HIPS,      // SPINE
    RAGDOLL_SPINE,     // CHEST
    RAGDOLL_CHEST,     // HEAD
    RAGDOLL_CHEST,     // L_SHOULDER
    RAGDOLL_L_SHOULDER,// L_ELBOW
    RAGDOLL_L_ELBOW,   // L_HAND
    RAGDOLL_CHEST,     // R_SHOULDER
    RAGDOLL_R_SHOULDER,// R_ELBOW
    RAGDOLL_R_ELBOW,   // R_HAND
    RAGDOLL_HIPS,      // L_HIP
    RAGDOLL_L_HIP,     // L_KNEE
    RAGDOLL_L_KNEE,    // L_FOOT
    RAGDOLL_HIPS,      // R_HIP
    RAGDOLL_R_HIP,     // R_KNEE
    RAGDOLL_R_KNEE,    // R_FOOT
};

// 9 bracing sticks (torso frame + head stabilization) paired with the 15 tree edges = 24 sticks.
constexpr uint8_t BRACES[9][2] = {
    {RAGDOLL_L_HIP, RAGDOLL_R_HIP},
    {RAGDOLL_L_SHOULDER, RAGDOLL_R_SHOULDER},
    {RAGDOLL_L_HIP, RAGDOLL_L_SHOULDER},
    {RAGDOLL_R_HIP, RAGDOLL_R_SHOULDER},
    {RAGDOLL_L_HIP, RAGDOLL_R_SHOULDER},
    {RAGDOLL_R_HIP, RAGDOLL_L_SHOULDER},
    {RAGDOLL_HIPS, RAGDOLL_CHEST},
    {RAGDOLL_HEAD, RAGDOLL_L_SHOULDER},
    {RAGDOLL_HEAD, RAGDOLL_R_SHOULDER},
};

// Max flexion angles mirror docs/spec-notes/ragdoll.md §3 (knees 1.52 rad = 87 deg, elbows 2.00 rad < 2.27 rad).
constexpr RagdollHinge DEFAULT_HINGES[RAGDOLL_HINGES] = {
    {RAGDOLL_L_HIP, RAGDOLL_L_KNEE, RAGDOLL_L_FOOT, -1, 1.52f},
    {RAGDOLL_R_HIP, RAGDOLL_R_KNEE, RAGDOLL_R_FOOT, -1, 1.52f},
    {RAGDOLL_L_SHOULDER, RAGDOLL_L_ELBOW, RAGDOLL_L_HAND, +1, 2.00f},
    {RAGDOLL_R_SHOULDER, RAGDOLL_R_ELBOW, RAGDOLL_R_HAND, +1, 2.00f},
};

void add_stick(Ragdoll &r, uint8_t a, uint8_t b, uint8_t structural, const RagdollInput input[RAGDOLL_POINTS]) {
    if (r.stick_count >= RAGDOLL_STICKS) return;
    if (!(r.inv_mass[a] > 0.0f && r.inv_mass[b] > 0.0f)) return;
    const float length = dist3(input[a].at, input[b].at);
    if (!(length >= MIN_STICK) || !finite1(length)) return;
    RagdollStick &s = r.sticks[r.stick_count++];
    s.a = a;
    s.b = b;
    s.structural = structural;
    s.pad = 0;
    s.length = length;
}

// Checks whether a knee bends forward past `max_rad` (using pelvis-local forward with torso-up fallback).
bool knees_ok(const Ragdoll &r, const float pos[RAGDOLL_POINTS][3], float max_rad) {
    if (!(r.inv_mass[RAGDOLL_L_HIP] > 0.0f && r.inv_mass[RAGDOLL_R_HIP] > 0.0f)) return true;
    float hip_r_raw[3], hip_r[3], up_raw[3], up[3], pelvis_fwd[3];
    sub3(pos[RAGDOLL_R_HIP], pos[RAGDOLL_L_HIP], hip_r_raw);
    if (!norm3(hip_r_raw, hip_r, 0.5f)) return false;
    sub3(pos[RAGDOLL_CHEST], pos[RAGDOLL_HIPS], up_raw);
    const bool has_up = norm3(up_raw, up, 0.5f);
    bool has_pelvis_fwd = false;
    if (has_up) {
        cross3(up, hip_r, pelvis_fwd);
        has_pelvis_fwd = norm3(pelvis_fwd, pelvis_fwd, 0.25f);
    }
    for (int h = 0; h < r.hinge_count; ++h) {
        const RagdollHinge &hg = r.hinges[h];
        if (hg.bend_sign >= 0) continue;
        float ur[3], vr[3], u[3], v[3], rf[3], fwd[3];
        sub3(pos[hg.b], pos[hg.a], ur);
        sub3(pos[hg.c], pos[hg.b], vr);
        if (!norm3(ur, u, 0.5f) || !norm3(vr, v, 0.5f)) continue;
        cross3(hip_r, u, rf);
        if (!norm3(rf, fwd, 0.25f)) {
            if (!has_pelvis_fwd) continue;
            const float p = dot3(pelvis_fwd, u);
            rf[0] = pelvis_fwd[0] - u[0] * p;
            rf[1] = pelvis_fwd[1] - u[1] * p;
            rf[2] = pelvis_fwd[2] - u[2] * p;
            if (!norm3(rf, fwd, 0.25f)) continue;
        }
        const float bend_fwd = dot3(v, fwd);
        if (bend_fwd > 0.0f && atan2f(bend_fwd, fmaxf(-1.0f, dot3(v, u))) > max_rad) return false;
    }
    return true;
}

bool elbows_ok(const Ragdoll &r, const float pos[RAGDOLL_POINTS][3]) {
    if (!(r.inv_mass[RAGDOLL_L_SHOULDER] > 0.0f && r.inv_mass[RAGDOLL_R_SHOULDER] > 0.0f)) return true;
    float sh_r_raw[3], sh_r[3], up_raw[3], up[3], torso_fwd[3];
    sub3(pos[RAGDOLL_R_SHOULDER], pos[RAGDOLL_L_SHOULDER], sh_r_raw);
    if (!norm3(sh_r_raw, sh_r, 0.5f)) return true;
    sub3(pos[RAGDOLL_CHEST], pos[RAGDOLL_HIPS], up_raw);
    const bool has_up = norm3(up_raw, up, 0.5f);
    bool has_torso_fwd = false;
    if (has_up) {
        cross3(up, sh_r, torso_fwd);
        has_torso_fwd = norm3(torso_fwd, torso_fwd, 0.25f);
    }
    for (int h = 0; h < r.hinge_count; ++h) {
        const RagdollHinge &hg = r.hinges[h];
        if (hg.bend_sign <= 0) continue;
        float ur[3], vr[3], u[3], v[3], rf[3], fwd[3];
        sub3(pos[hg.b], pos[hg.a], ur);
        sub3(pos[hg.c], pos[hg.b], vr);
        if (!norm3(ur, u, 0.5f) || !norm3(vr, v, 0.5f)) continue;
        cross3(sh_r, u, rf);
        if (!norm3(rf, fwd, 0.25f)) {
            if (!has_torso_fwd) continue;
            const float p = dot3(torso_fwd, u);
            rf[0] = torso_fwd[0] - u[0] * p;
            rf[1] = torso_fwd[1] - u[1] * p;
            rf[2] = torso_fwd[2] - u[2] * p;
            if (!norm3(rf, fwd, 0.25f)) continue;
        }
        const float vu = dot3(v, u);
        const float v_perp[3] = {v[0] - u[0] * vu, v[1] - u[1] * vu, v[2] - u[2] * vu};
        if (dot3(v_perp, fwd) < -0.06f) return false;
    }
    return true;
}

bool hips_ok(const Ragdoll &r, const float pos[RAGDOLL_POINTS][3]) {
    if (!(r.inv_mass[RAGDOLL_CHEST] > 0.0f && r.inv_mass[RAGDOLL_HIPS] > 0.0f)) return true;
    float up_raw[3], up[3];
    sub3(pos[RAGDOLL_CHEST], pos[RAGDOLL_HIPS], up_raw);
    if (!norm3(up_raw, up, 0.5f)) return true;
    static constexpr uint8_t sides[2][2] = {
        {RAGDOLL_L_HIP, RAGDOLL_L_KNEE},
        {RAGDOLL_R_HIP, RAGDOLL_R_KNEE},
    };
    for (const auto &sd : sides) {
        const int hp = sd[0], kn = sd[1];
        if (!(r.inv_mass[hp] > 0.0f && r.inv_mass[kn] > 0.0f)) continue;
        float th[3], t[3];
        sub3(pos[kn], pos[hp], th);
        if (!norm3(th, t, 0.5f)) continue;
        if (dot3(t, up) > -MAX_HIP_FLEX_REST_COS) return false;
    }
    return true;
}

} // namespace

bool valid_box(const RagdollBox &b) {
    if (!finite3(b.frame.at) || !finite3(b.low) || !finite3(b.high)) return false;
    for (int k = 0; k < 3; ++k) {
        if (!finite3(b.frame.axis[k]) || !(b.low[k] <= b.high[k])) return false;
        const float l2 = dot3(b.frame.axis[k], b.frame.axis[k]);
        if (!(l2 > 0.81f && l2 < 1.21f)) return false;
    }
    return true;
}

void build_local_solids(const RoomHeader *room, const RagdollSolids &solids, const float lo[3], const float hi[3], LocalSolids &ls) {
    for (int i = 0; i < 3; ++i) ls.lo[i] = lo[i], ls.hi[i] = hi[i];
    ls.tri_count = 0;
    ls.box_count = 0;
    ls.tris_valid = false;
    ls.boxes_valid = true;

    const RoomGrid *g = room_table<RoomGrid>(room, room->grid_offset);
    {
        const uint32_t *starts = room_table<uint32_t>(room, g->start_offset);
        const uint16_t *indices = room_table<uint16_t>(room, g->index_offset);
        const Solids rsolids(room);
        const SolidBox sbox(rsolids, lo, hi, 3);
        uint32_t cell[2][2];
        for (int i = 0; i < 2; ++i) {
            const float last = float(int((i ? g->down : g->across) - 1));
            cell[0][i] = uint32_t(int(clamp1((lo[i] - g->origin[i]) / g->cell, 0.0f, last)));
            cell[1][i] = uint32_t(int(clamp1((hi[i] - g->origin[i]) / g->cell, 0.0f, last)));
        }
        uint32_t seen[LOCAL_HASH];
        uint16_t raw_idx[MAX_LOCAL_TRIS];
        memset(seen, 0xff, sizeof seen);
        ls.tris_valid = true;
        for (uint32_t y = cell[0][1]; y <= cell[1][1] && ls.tris_valid; ++y)
            for (uint32_t x = cell[0][0]; x <= cell[1][0] && ls.tris_valid; ++x) {
                const uint32_t at = y * g->across + x;
                for (uint32_t i = starts[at]; i < starts[at + 1]; ++i) {
                    const uint32_t idx = indices[i];
                    if (sbox.misses(rsolids.all[idx])) continue;
                    uint32_t slot = (idx * 2654435761u) & (LOCAL_HASH - 1);
                    bool dup = false;
                    while (seen[slot] != 0xffffffffu) {
                        if (seen[slot] == idx) {
                            dup = true;
                            break;
                        }
                        slot = (slot + 1) & (LOCAL_HASH - 1);
                    }
                    if (dup) continue;
                    seen[slot] = idx;
                    if (ls.tri_count >= MAX_LOCAL_TRIS) {
                        ls.tris_valid = false;
                        break;
                    }
                    raw_idx[ls.tri_count++] = uint16_t(idx);
                }
            }
        if (ls.tris_valid) {
            // Sort unique room triangle indices ascending (literal room order, ANSWERS.md #44.4).
            for (int i = 1; i < ls.tri_count; ++i) {
                const uint16_t key = raw_idx[i];
                int j = i - 1;
                while (j >= 0 && raw_idx[j] > key) {
                    raw_idx[j + 1] = raw_idx[j];
                    --j;
                }
                raw_idx[j + 1] = key;
            }
            for (int i = 0; i < ls.tri_count; ++i) {
                const Solid s = rsolids.open(raw_idx[i]);
                LocalTri &t = ls.tris[i];
                for (int k = 0; k < 3; ++k)
                    for (int j = 0; j < 3; ++j) t.c[k][j] = s.corner[k][j];
                for (int j = 0; j < 3; ++j) {
                    t.n[j] = s.normal[j];
                    t.lo[j] = fminf(s.corner[0][j], fminf(s.corner[1][j], s.corner[2][j]));
                    t.hi[j] = fmaxf(s.corner[0][j], fmaxf(s.corner[1][j], s.corner[2][j]));
                }
            }
        }
    }

    if (solids.boxes && solids.count > 0) {
        for (int i = 0; i < solids.count; ++i) {
            if (!valid_box(solids.boxes[i])) continue;
            float blo[3], bhi[3];
            box_world_aabb(solids.boxes[i], blo, bhi);
            if (!aabb_hits(blo, bhi, lo, hi)) continue;
            if (ls.box_count >= MAX_LOCAL_BOXES) {
                ls.boxes_valid = false;
                break;
            }
            LocalBox &lb = ls.boxes[ls.box_count++];
            lb.box = &solids.boxes[i];
            for (int j = 0; j < 3; ++j) lb.lo[j] = blo[j], lb.hi[j] = bhi[j];
        }
    }
}

// Segment vs oriented solid box (returns true if segment crosses box; fills outward normal at entry).
bool ray_box(const RagdollBox &bx, const float a[3], const float b[3], float &hit_t, float normal[3]) {
    const float da[3] = {a[0] - bx.frame.at[0], a[1] - bx.frame.at[1], a[2] - bx.frame.at[2]};
    const float db[3] = {b[0] - bx.frame.at[0], b[1] - bx.frame.at[1], b[2] - bx.frame.at[2]};
    float tmin = 0.0f, tmax = 1.0f;
    int side = -1;
    float sign = 1.0f;
    for (int k = 0; k < 3; ++k) {
        const float p0 = dot3(da, bx.frame.axis[k]);
        const float p1 = dot3(db, bx.frame.axis[k]);
        const float d = p1 - p0;
        if (fabsf(d) < 1e-6f) {
            if (p0 < bx.low[k] || p0 > bx.high[k]) return false;
            continue;
        }
        const float inv = 1.0f / d;
        float t1 = (bx.low[k] - p0) * inv;
        float t2 = (bx.high[k] - p0) * inv;
        float s = -1.0f;
        if (t1 > t2) {
            const float tmp = t1;
            t1 = t2;
            t2 = tmp;
            s = 1.0f;
        }
        if (t1 > tmin) {
            tmin = t1;
            side = k;
            sign = s;
        }
        if (t2 < tmax) tmax = t2;
        if (tmin > tmax) return false;
    }
    if (tmin >= hit_t) return false;
    hit_t = tmin;
    if (side >= 0) {
        normal[0] = bx.frame.axis[side][0] * sign;
        normal[1] = bx.frame.axis[side][1] * sign;
        normal[2] = bx.frame.axis[side][2] * sign;
    } else {
        float dir[3];
        sub3(a, b, dir);
        if (!norm3(dir, normal)) normal[0] = 0.0f, normal[1] = 0.0f, normal[2] = 1.0f;
    }
    return true;
}

void clear_rest(Ragdoll &r) {
    r.resting = 1;
    r.calm_time = 0.0f;
    r.window_time = 0.0f;
    r.accum = 0.0f;
    r.stick_hits = 0;
    r.fast_steps = 0;
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        r.prev[i][0] = r.points[i].at[0];
        r.prev[i][1] = r.points[i].at[1];
        r.prev[i][2] = r.points[i].at[2];
        r.window_start[i][0] = r.points[i].at[0];
        r.window_start[i][1] = r.points[i].at[1];
        r.window_start[i][2] = r.points[i].at[2];
    }
    memset(r.stick_bad_steps, 0, sizeof r.stick_bad_steps);
}

void fail_to_d1(Ragdoll &r) {
    clear_rest(r);
    r.active = 0;
}

// Strict rest-pose validity gate (ANSWERS.md §17.2 + §17.4): any body that fails falls back to D1.
// Recomputes touching points at the actual resting positions `r.points[i].at` (never stale `start`).
bool ragdoll_valid_rest(const Ragdoll &r, const RoomHeader *room, const RagdollSolids &solids, uint32_t hits, float max_stick_err,
                        const LocalSolids *ls) {
    if (r.points[RAGDOLL_HIPS].at[2] < r.anchor[2] - DROP_LIMIT) return false;
    if (r.inv_mass[RAGDOLL_HEAD] > 0.0f && r.inv_mass[RAGDOLL_HIPS] > 0.0f &&
        fabsf(r.points[RAGDOLL_HEAD].at[2] - r.points[RAGDOLL_HIPS].at[2]) > MAX_UPRIGHT_DZ) return false;
    if (r.inv_mass[RAGDOLL_CHEST] > 0.0f && r.inv_mass[RAGDOLL_HIPS] > 0.0f &&
        fabsf(r.points[RAGDOLL_CHEST].at[2] - r.points[RAGDOLL_HIPS].at[2]) > MAX_UPRIGHT_CHEST_DZ) return false;
    if (hits != 0 || max_stick_err > 0.05f) return false;
    for (int s = 0; s < r.stick_count; ++s) {
        const RagdollStick &st = r.sticks[s];
        if (!st.structural) continue;
        float n[3];
        if (stick_hit(room, solids, r.points[st.a].at, r.points[st.b].at, n, nullptr)) return false;
    }
    const float hx = r.points[RAGDOLL_HIPS].at[0] - r.anchor[0];
    const float hy = r.points[RAGDOLL_HIPS].at[1] - r.anchor[1];
    if (hx * hx + hy * hy > (RAGDOLL_HIP_LIMIT + 0.15f) * (RAGDOLL_HIP_LIMIT + 0.15f)) return false;
    int touching = 0;
    float pos[RAGDOLL_POINTS][3];
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        for (int k = 0; k < 3; ++k) pos[i][k] = r.points[i].at[k];
        if (!(r.inv_mass[i] > 0.0f)) continue;
        ContactPlanes cp;
        collect_planes(room, solids, r.points[i].at, r.points[i].radius, cp, *ls);
        if (cp.near_solid) ++touching;
    }
    if (touching < 3) return false;
    if (!knees_ok(r, pos, MAX_KNEE_FWD_RAD) || !elbows_ok(r, pos) || !hips_ok(r, pos)) return false;
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (!(r.inv_mass[i] > 0.0f)) continue;
        for (int j = i + 1; j < RAGDOLL_POINTS; ++j) {
            if (!(r.inv_mass[j] > 0.0f)) continue;
            if (dist3(pos[i], pos[j]) < MIN_PAIR_DIST) return false;
        }
    }
    // Rest-gate checks for B4 (#216.2, #216.3): chest-thigh angle >= 81 deg and no limb > 30 above ground.
    if (r.strength_on == 2) {
        if (r.inv_mass[RAGDOLL_CHEST] > 0.0f && r.inv_mass[RAGDOLL_HIPS] > 0.0f) {
            float up[3];
            sub3(pos[RAGDOLL_CHEST], pos[RAGDOLL_HIPS], up);
            float up_n[3];
            if (norm3(up, up_n, 0.5f)) {
                static constexpr uint8_t KN[2] = {RAGDOLL_L_KNEE, RAGDOLL_R_KNEE};
                for (int s = 0; s < 2; ++s) {
                    if (!(r.inv_mass[KN[s]] > 0.0f)) continue;
                    float th[3], th_n[3];
                    sub3(pos[KN[s]], pos[RAGDOLL_HIPS], th);
                    if (norm3(th, th_n, 0.5f) && dot3(up_n, th_n) > B4_MIN_CHEST_THIGH_COS) return false;
                }
            }
        }
        // Only hips/shoulders may stand higher than B4_MAX_REST_HIGH (30 u) above local ground (room + solids).
        for (int i = 0; i < RAGDOLL_POINTS; ++i) {
            if (!(r.inv_mass[i] > 0.0f)) continue;
            if (i == RAGDOLL_HIPS || i == RAGDOLL_L_HIP || i == RAGDOLL_R_HIP ||
                i == RAGDOLL_L_SHOULDER || i == RAGDOLL_R_SHOULDER) continue;
            const float from[3] = {pos[i][0], pos[i][1], pos[i][2] + 2.0f};
            const float to[3] = {pos[i][0], pos[i][1], pos[i][2] - 118.0f};
            static constexpr float down[3] = {0.0f, 0.0f, -1.0f};
            float best_d = 120.0f;
            bool hit_any = false;
            RayHit rh;
            if (ray_room(room, from, down, 120.0f, rh)) {
                best_d = rh.distance;
                hit_any = true;
            }
            if (solids.boxes && solids.count > 0) {
                for (int b = 0; b < solids.count; ++b) {
                    if (!valid_box(solids.boxes[b])) continue;
                    float hit_t = hit_any ? (best_d / 120.0f) : 1.0f, bn[3];
                    if (ray_box(solids.boxes[b], from, to, hit_t, bn)) {
                        best_d = hit_t * 120.0f;
                        hit_any = true;
                    }
                }
            }
            if (hit_any) {
                const float h_above = best_d - 2.0f - r.points[i].radius;
                if (h_above > B4_MAX_REST_HIGH) return false;
            }
        }
    }
    return true;
}

} // namespace ragdoll_internal

using namespace ragdoll_internal;

bool ragdoll_start(Ragdoll &r, const RoomHeader *room, const RagdollSolids &solids, const float middle[3],
                   const RagdollInput points[RAGDOLL_POINTS], const RagdollPush &push) {
    memset(&r, 0, sizeof r);
    r.resting = 1;
    if (!room || !room->grid_offset || !valid_grid(room) || !middle || !points) return false;
    if (!finite3(middle) || !finite3(push.at) || !finite3(push.speed)) return false;

    int active_count = 0;
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        const RagdollInput &in = points[i];
        if (!finite3(in.at) || !finite3(in.speed) || !finite1(in.radius) || !finite1(in.mass)) return false;
        if (in.mass < 0.0f || in.radius < 0.0f) return false;
        if (in.mass > 0.0f) {
            if (!(in.radius > 0.0f)) return false;
            ++active_count;
        }
    }
    if (active_count == 0) return false;

    r.anchor[0] = middle[0];
    r.anchor[1] = middle[1];
    r.anchor[2] = middle[2];

    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (points[i].mass > 0.0f) {
            r.inv_mass[i] = 1.0f / points[i].mass;
            r.points[i].radius = points[i].radius;
        } else {
            r.inv_mass[i] = 0.0f;
            r.points[i].radius = 0.0f;
            r.points[i].at[0] = middle[0];
            r.points[i].at[1] = middle[1];
            r.points[i].at[2] = middle[2];
        }
    }
    r.point_count = RAGDOLL_POINTS;

    // Law 19.26: sweep along the skeleton hierarchy starting from `middle` (guaranteed clear by law 3.1).
    // Always sweep `middle -> parent` with the child's own radius first so a child larger than its parent
    // can never start inside a solid when the parent rests near a wall (ANSWERS.md §27.3).
    float s_lo[3] = {middle[0], middle[1], middle[2]}, s_hi[3] = {middle[0], middle[1], middle[2]};
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (!(r.inv_mass[i] > 0.0f)) continue;
        const float pad = r.points[i].radius + 2.0f;
        for (int k = 0; k < 3; ++k) {
            s_lo[k] = fminf(s_lo[k], points[i].at[k] - pad);
            s_hi[k] = fmaxf(s_hi[k], points[i].at[k] + pad);
        }
    }
    LocalSolids local_start;
    build_local_solids(room, solids, s_lo, s_hi, local_start);
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (!(r.inv_mass[i] > 0.0f)) continue;
        const int p = PARENT[i];
        float target[3] = {points[i].at[0], points[i].at[1], points[i].at[2]};
        if (i == RAGDOLL_HIPS) clamp_hips(r.anchor, target);
        bool hit = false;
        if (p >= 0 && r.inv_mass[p] > 0.0f) {
            float wp[3];
            bool hit_wp = false;
            sweep_ball(room, solids, middle, r.points[p].at, r.points[i].radius, wp, hit_wp, local_start);
            if (hit_wp) {
                r.points[i].at[0] = wp[0];
                r.points[i].at[1] = wp[1];
                r.points[i].at[2] = wp[2];
                hit = true;
            } else {
                sweep_ball(room, solids, wp, target, r.points[i].radius, r.points[i].at, hit, local_start);
            }
        } else {
            sweep_ball(room, solids, middle, target, r.points[i].radius, r.points[i].at, hit, local_start);
        }
        (void)hit;
        // Encode initial velocity from animation frames into `prev`.
        float v[3] = {points[i].speed[0], points[i].speed[1], points[i].speed[2]};
        const float vl = len3(v);
        if (vl > MAX_SPEED) {
            const float s = MAX_SPEED / vl;
            v[0] *= s;
            v[1] *= s;
            v[2] *= s;
        }
        for (int k = 0; k < 3; ++k) {
            r.prev[i][k] = r.points[i].at[k] - v[k] * SUBSTEP;
            r.window_start[i][k] = r.points[i].at[k];
        }
    }

    // Apply impact push: legacy single-point push for OFF/B3; linear-in-height topple velocity for B4 (#216.1).
    const bool use_b4 = RAGDOLL_STRENGTH_ON && RAGDOLL_B4_ON;
    if (len3(push.speed) > 1e-4f) {
        if (use_b4) {
            const float push_mag = len3(push.speed);
            const float ph_len = sqrtf(push.speed[0] * push.speed[0] + push.speed[1] * push.speed[1]);
            const float dir[2] = {ph_len > 1e-4f ? push.speed[0] / ph_len : 0.0f,
                                  ph_len > 1e-4f ? push.speed[1] / ph_len : 0.0f};
            float avg_vx = 0.0f, avg_vy = 0.0f;
            int cnt = 0;
            float feet_z = 1e30f;
            for (int i = 0; i < RAGDOLL_POINTS; ++i) {
                if (!(r.inv_mass[i] > 0.0f)) continue;
                avg_vx += points[i].speed[0];
                avg_vy += points[i].speed[1];
                ++cnt;
                if (points[i].at[2] < feet_z) feet_z = points[i].at[2];
            }
            if (cnt > 0) { avg_vx /= float(cnt); avg_vy /= float(cnt); }
            const float along_run = avg_vx * dir[0] + avg_vy * dir[1];
            const float stand_h = (r.inv_mass[RAGDOLL_HEAD] > 0.0f) ? fmaxf(points[RAGDOLL_HEAD].at[2] - feet_z, 40.0f) : 100.0f;
            // Never oppose running momentum (#216.1: "none against the running").
            if (ph_len > 1e-4f && along_run >= -20.0f) {
                const float scale = clamp1(push_mag / 140.0f, 1.0f, 1.55f);
                const float v_head = B4_HEAD_SPEED_BASE * scale;
                for (int i = 0; i < RAGDOLL_POINTS; ++i) {
                    if (!(r.inv_mass[i] > 0.0f)) continue;
                    const float frac = clamp1((points[i].at[2] - feet_z) / stand_h, 0.0f, 1.0f);
                    float dv[3] = {dir[0] * v_head * frac, dir[1] * v_head * frac,
                                   (push_mag > 180.0f ? 18.0f * frac : 0.0f)};
                    const float dvl = len3(dv);
                    if (dvl > MAX_SPEED) {
                        const float s = MAX_SPEED / dvl;
                        dv[0] *= s; dv[1] *= s; dv[2] *= s;
                    }
                    for (int k = 0; k < 3; ++k) r.prev[i][k] -= dv[k] * SUBSTEP;
                }
            }
        } else {
            int nearest = -1;
            float best_d2 = 1e30f;
            for (int i = 0; i < RAGDOLL_POINTS; ++i) {
                if (!(r.inv_mass[i] > 0.0f)) continue;
                float d[3];
                sub3(r.points[i].at, push.at, d);
                const float d2 = dot3(d, d);
                if (d2 < best_d2) {
                    best_d2 = d2;
                    nearest = i;
                }
            }
            if (nearest >= 0) {
                float pv[3] = {push.speed[0], push.speed[1], push.speed[2]};
                const float pl = len3(pv);
                if (pl > MAX_SPEED) {
                    const float s = MAX_SPEED / pl;
                    pv[0] *= s;
                    pv[1] *= s;
                    pv[2] *= s;
                }
                for (int k = 0; k < 3; ++k) r.prev[nearest][k] -= pv[k] * SUBSTEP;
            }
        }
    }

    // Build 15 structural skeleton sticks first, then up to 9 bracing sticks.
    for (int i = 1; i < RAGDOLL_POINTS; ++i) {
        const int p = PARENT[i];
        if (p >= 0) add_stick(r, uint8_t(p), uint8_t(i), 1, points);
    }
    for (const auto &br : BRACES) add_stick(r, br[0], br[1], 0, points);

    // Build anatomical knee and elbow hinges.
    for (const RagdollHinge &h : DEFAULT_HINGES) {
        if (r.hinge_count >= RAGDOLL_HINGES) break;
        if (r.inv_mass[h.a] > 0.0f && r.inv_mass[h.b] > 0.0f && r.inv_mass[h.c] > 0.0f) {
            r.hinges[r.hinge_count++] = h;
        }
    }

    // #195.1 (B3) / #216 (B4) (law 19.34): capture standing-pose strength sticks, one-sided bounds, and foot anchors.
    // Unpushed falls (zero horizontal push) use tip_age sentinel -2.0f for a shorter upright hold cap.
    const bool has_horiz_push = (push.speed[0] * push.speed[0] + push.speed[1] * push.speed[1]) > 1e-8f;
    r.tip_age = has_horiz_push ? -1.0f : -2.0f;
    r.chest_down_age = -1.0f;
    if (RAGDOLL_STRENGTH_ON) {
        r.strength_on = RAGDOLL_B4_ON ? 2 : 1;
        for (int i = 0; i < RAGDOLL_STRENGTH_STICKS; ++i) {
            const uint8_t a = STRENGTH_PAIRS[i][0], b = STRENGTH_PAIRS[i][1];
            if (!(r.inv_mass[a] > 0.0f && r.inv_mass[b] > 0.0f)) continue;
            const float len = dist3(points[a].at, points[b].at);
            if (finite1(len) && len > MIN_STICK) r.strength_len[i] = len;
        }
        static constexpr uint8_t FIDX[2] = {RAGDOLL_L_FOOT, RAGDOLL_R_FOOT};
        for (int f = 0; f < 2; ++f) {
            const uint8_t pi = FIDX[f];
            if (!(r.inv_mass[pi] > 0.0f)) continue;
            memcpy(r.foot_anchor[f], r.points[pi].at, sizeof r.foot_anchor[f]);
        }
        if (r.strength_on == 2) {
            // #216.2: 5 one-sided minimum-distance sticks grounded in docs/spec-notes/ragdoll.md (skeleton.nif).
            const float ch_l = (r.inv_mass[RAGDOLL_CHEST] > 0.0f && r.inv_mass[RAGDOLL_HIPS] > 0.0f) ? dist3(points[RAGDOLL_CHEST].at, points[RAGDOLL_HIPS].at) : 0.0f;
            const float hl_l = (r.inv_mass[RAGDOLL_HIPS] > 0.0f && r.inv_mass[RAGDOLL_L_KNEE] > 0.0f) ? dist3(points[RAGDOLL_HIPS].at, points[RAGDOLL_L_KNEE].at) : 0.0f;
            const float hr_l = (r.inv_mass[RAGDOLL_HIPS] > 0.0f && r.inv_mass[RAGDOLL_R_KNEE] > 0.0f) ? dist3(points[RAGDOLL_HIPS].at, points[RAGDOLL_R_KNEE].at) : 0.0f;
            if (ch_l > MIN_STICK && hl_l > MIN_STICK) r.min_len[0] = 0.65f * (ch_l + hl_l);
            if (ch_l > MIN_STICK && hr_l > MIN_STICK) r.min_len[1] = 0.65f * (ch_l + hr_l);
            if (r.inv_mass[RAGDOLL_HEAD] > 0.0f && r.inv_mass[RAGDOLL_L_FOOT] > 0.0f) r.min_len[2] = 0.66f * dist3(points[RAGDOLL_HEAD].at, points[RAGDOLL_L_FOOT].at);
            if (r.inv_mass[RAGDOLL_HEAD] > 0.0f && r.inv_mass[RAGDOLL_R_FOOT] > 0.0f) r.min_len[3] = 0.66f * dist3(points[RAGDOLL_HEAD].at, points[RAGDOLL_R_FOOT].at);
            if (r.inv_mass[RAGDOLL_HEAD] > 0.0f && r.inv_mass[RAGDOLL_HIPS] > 0.0f) r.min_len[4] = 0.80f * dist3(points[RAGDOLL_HEAD].at, points[RAGDOLL_HIPS].at);
            for (int i = 0; i < RAGDOLL_STRETCH_STICKS; ++i) {
                const uint8_t a = STRETCH_PAIRS[i][0], b = STRETCH_PAIRS[i][1];
                if (r.inv_mass[a] > 0.0f && r.inv_mass[b] > 0.0f) r.stretch_len[i] = B4_STRETCH_FRAC * dist3(points[a].at, points[b].at);
            }
        }
    }

    r.resting = 0;
    r.active = 1;
    return true;
}

void ragdoll_toss(Ragdoll &r, float up) {
    if (!r.active || r.resting || !(up > 0.0f)) return;
    const float fast = fminf(up, MAX_SPEED);
    for (int i = 0; i < RAGDOLL_POINTS; ++i)
        if (r.inv_mass[i] > 0.0f) r.prev[i][2] -= fast * SUBSTEP;
    r.tossed = 1;
    if (r.tip_age < 0.0f) r.tip_age = r.age;
}

int ragdoll_step_limited(Ragdoll &r, const RoomHeader *room, const RagdollSolids &solids, float dt, int max_steps) {
    if (r.resting || !r.active) return 0;
    if (!room || !room->grid_offset) return 0;
    if (dt < 0.0f || !finite1(dt)) return 0;
    if (dt > MAX_DT) dt = MAX_DT;
    r.accum = fminf(r.accum + dt, MAX_DT);
    LocalSolids local;
    bool local_ready = false;
    int ran = 0;
    while (r.accum >= SUBSTEP - 1e-6f && !r.resting && (max_steps <= 0 || ran < max_steps)) {
        r.accum -= SUBSTEP;
        if (r.accum < 0.0f) r.accum = 0.0f;
        step_once(r, room, solids, local, local_ready);
        ++ran;
    }
    return ran;
}

void ragdoll_step(Ragdoll &r, const RoomHeader *room, const RagdollSolids &solids, float dt) {
    (void)ragdoll_step_limited(r, room, solids, dt, 0);
}

bool ragdoll_rests(const Ragdoll &r) { return r.resting != 0; }
