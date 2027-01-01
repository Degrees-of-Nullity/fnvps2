#include "combat.h"
#include "ray.h"

#include <math.h>
#include <string.h>

constexpr float PI = 3.14159265f;
constexpr float WALK = 0.52f;            // of the player's speed
constexpr float HEAD_Z = 112.0f, HEAD_SIZE = 14.0f, BODY_SIZE = 20.0f, BODY_TOP = 99.0f;
constexpr float PELLET_SPEED = 560.0f, PELLET_HARM = 6.0f, SHOT_HARM = 34.0f;
constexpr float AIM_TIME = 0.65f, BURST_TIME = 0.17f;

static float chance(Combat &c) {
    c.random ^= c.random << 13;
    c.random ^= c.random >> 17;
    c.random ^= c.random << 5;
    return float(c.random >> 8) / 16777216.0f;
}
static float around(Combat &c, float size) { return (chance(c) * 2.0f - 1.0f) * size; }
static float toward(float v, float goal, float by) { return v < goal ? fminf(v + by, goal) : fmaxf(v - by, goal); }
static float wrap(float a) {
    while (a > PI) a -= 2.0f * PI;
    while (a < -PI) a += 2.0f * PI;
    return a;
}

static void puff(Combat &c, PuffKind kind, const float at[3], const float speed[3], float life, float size, float grow) {
    Puff &p = c.puffs[c.next_puff];
    c.next_puff = (c.next_puff + 1) % PUFFS;
    for (int i = 0; i < 3; i++) p.at[i] = at[i], p.speed[i] = speed[i];
    p.age = 0.0f;
    p.life = life;
    p.size = size;
    p.grow = grow;
    p.kind = kind;
}

static void burst(Combat &c, PuffKind kind, const float at[3], const float normal[3], int count, float speed, float life, float size, float grow) {
    for (int i = 0; i < count; i++) {
        const float v[3] = {normal[0] * speed * 0.6f + around(c, speed), normal[1] * speed * 0.6f + around(c, speed), normal[2] * speed * 0.6f + around(c, speed)};
        puff(c, kind, at, v, life * (0.7f + 0.6f * chance(c)), size * (0.7f + 0.6f * chance(c)), grow);
    }
}

static void head_of(const Player &p, float out[3], float height) {
    out[0] = p.feet[0];
    out[1] = p.feet[1];
    out[2] = p.feet[2] + height;
}

int combat_standing(const Combat &c) {
    int n = 0;
    for (int i = 0; i < c.count; i++) n += c.fighters[i].doing == Doing::HUNTING || c.fighters[i].doing == Doing::AIMING || c.fighters[i].doing == Doing::FORMING;
    return n;
}

// Far from the player by foot, and from each other.
static void new_wave(Combat &c, Nav &nav) {
    c.wave++;
    nav_goal(nav, c.me.feet);
    for (int i = 0; i < c.count; i++) {
        Fighter &f = c.fighters[i];
        memset(&f, 0, sizeof f);
        float best = -1.0f, place[3] = {c.me.feet[0], c.me.feet[1], c.me.feet[2]};
        const int cells = nav.across * nav.down;
        for (int k = 0; k < 200; k++) {
            const int cell = int(chance(c) * float(cells)) % cells;
            if (!nav.known[cell] || nav.distance[cell] == NAV_FAR) continue;
            float at[3];
            nav_centre(nav, cell, at);
            float score = fminf(float(nav.distance[cell]) * nav.cell, 700.0f);
            for (int j = 0; j < i; j++) {
                const float *o = c.fighters[j].body.feet, dx = at[0] - o[0], dy = at[1] - o[1];
                score = fminf(score, sqrtf(dx * dx + dy * dy) * 2.0f);
            }
            if (score > best) {
                best = score;
                for (int j = 0; j < 3; j++) place[j] = at[j];
            }
        }
        for (int j = 0; j < 3; j++) f.body.feet[j] = place[j];
        f.body.yaw = atan2f(c.me.feet[1] - place[1], c.me.feet[0] - place[0]);
        f.body.grounded = true;
        f.doing = Doing::FORMING;
        f.time = -0.25f * float(i);
        f.health = 100.0f;
        f.look = 0.06f * float(i);
        f.rest = 0.6f + chance(c);
        f.side = i & 1 ? 1.0f : -1.0f;
        f.turn_in = 1.0f + chance(c);
    }
}

void combat_start(Combat &c, const RoomHeader *room, Nav &nav, int count) {
    const uint32_t random = c.random ? c.random : 0x2545f491;
    const bool safe = c.safe;
    memset(&c, 0, sizeof c);
    c.random = random;
    c.safe = safe;
    c.count = count < 0 ? 0 : count > FIGHTERS ? FIGHTERS : count;
    c.health = 100.0f;
    c.rounds = ROUNDS;
    c.since_hurt = 10.0f;
    player_place(c.me, room);
    if (c.count > 0) new_wave(c, nav);
}

static void shatter(Combat &c, Fighter &f) {
    Frame pose[LIMBS];
    pose_fighter(f, pose);
    f.doing = Doing::BROKEN;
    f.time = 0.0f;
    for (int i = 0; i < LIMBS; i++) {
        Piece &p = f.pieces[i];
        p.frame = pose[i];
        const float x = pose[i].at[0] - c.me.feet[0], y = pose[i].at[1] - c.me.feet[1], far = fmaxf(sqrtf(x * x + y * y), 1.0f);
        p.speed[0] = x / far * 90.0f + around(c, 110.0f);
        p.speed[1] = y / far * 90.0f + around(c, 110.0f);
        p.speed[2] = 90.0f + chance(c) * 190.0f;
        for (float &v : p.spin) v = around(c, 9.0f);
        p.still = false;
    }
    float middle[3];
    head_of(f.body, middle, 70.0f);
    const float up[3] = {0.0f, 0.0f, 1.0f};
    burst(c, PuffKind::DUST, middle, up, 9, 46.0f, 1.3f, 24.0f, 34.0f);
    burst(c, PuffKind::SPARK, middle, up, 8, 170.0f, 0.5f, 3.0f, 0.0f);
    c.broken++;
}

static void step_pieces(Fighter &f, const RoomHeader *room, float dt) {
    for (Piece &p : f.pieces) {
        if (p.still) continue;
        p.speed[2] -= 900.0f * dt;
        const float speed = sqrtf(p.speed[0] * p.speed[0] + p.speed[1] * p.speed[1] + p.speed[2] * p.speed[2]);
        if (speed > 1.0f) {
            const float dir[3] = {p.speed[0] / speed, p.speed[1] / speed, p.speed[2] / speed};
            constexpr float SIZE = 7.0f;
            RayHit hit;
            if (ray_room(room, p.frame.at, dir, speed * dt + SIZE, hit)) {
                const float go = fmaxf(0.0f, hit.distance - SIZE), into = p.speed[0] * hit.normal[0] + p.speed[1] * hit.normal[1] + p.speed[2] * hit.normal[2];
                for (int i = 0; i < 3; i++) {
                    p.frame.at[i] += dir[i] * go;
                    p.speed[i] = (p.speed[i] - 1.35f * into * hit.normal[i]) * 0.62f;
                    p.spin[i] *= 0.6f;
                }
                if (hit.normal[2] > 0.6f && speed < 60.0f) p.still = true;
            } else {
                for (int i = 0; i < 3; i++) p.frame.at[i] += p.speed[i] * dt;
            }
        }
        // Turn all axes about the spin, then make them square again.
        float(*a)[3] = p.frame.axis;
        for (int k = 0; k < 2; k++) {
            const float v[3] = {a[k][0], a[k][1], a[k][2]};
            a[k][0] += (p.spin[1] * v[2] - p.spin[2] * v[1]) * dt;
            a[k][1] += (p.spin[2] * v[0] - p.spin[0] * v[2]) * dt;
            a[k][2] += (p.spin[0] * v[1] - p.spin[1] * v[0]) * dt;
        }
        float n = sqrtf(a[0][0] * a[0][0] + a[0][1] * a[0][1] + a[0][2] * a[0][2]);
        for (int i = 0; i < 3; i++) a[0][i] /= n;
        const float d = a[0][0] * a[1][0] + a[0][1] * a[1][1] + a[0][2] * a[1][2];
        for (int i = 0; i < 3; i++) a[1][i] -= a[0][i] * d;
        n = sqrtf(a[1][0] * a[1][0] + a[1][1] * a[1][1] + a[1][2] * a[1][2]);
        for (int i = 0; i < 3; i++) a[1][i] /= n;
        a[2][0] = a[0][1] * a[1][2] - a[0][2] * a[1][1];
        a[2][1] = a[0][2] * a[1][0] - a[0][0] * a[1][2];
        a[2][2] = a[0][0] * a[1][1] - a[0][1] * a[1][0];
    }
}

static void fighter_fires(Combat &c, Fighter &f, const RoomHeader *room) {
    Frame pose[LIMBS];
    pose_fighter(f, pose);
    float muzzle[3], chest[3], target[3];
    for (int i = 0; i < 3; i++) muzzle[i] = pose[11].at[i] + pose[11].axis[0][i] * 20.0f;
    head_of(f.body, chest, 90.0f);
    if (!ray_clear(room, chest, muzzle)) return;
    head_of(c.me, target, 88.0f);
    float d[3], far = 0.0f;
    for (int i = 0; i < 3; i++) d[i] = target[i] - muzzle[i], far += d[i] * d[i];
    far = fmaxf(sqrtf(far), 1.0f);
    for (Pellet &p : c.pellets) {
        if (p.life > 0.0f) continue;
        for (int i = 0; i < 3; i++) p.at[i] = muzzle[i], p.speed[i] = (d[i] / far + around(c, 0.05f)) * PELLET_SPEED;
        p.life = 3.0f;
        break;
    }
    const float still[3] = {0.0f, 0.0f, 0.0f}, rise[3] = {around(c, 8.0f), around(c, 8.0f), 24.0f};
    puff(c, PuffKind::GLOW, muzzle, still, 0.08f, 13.0f, 0.0f);
    puff(c, PuffKind::SMOKE, muzzle, rise, 1.1f, 7.0f, 22.0f);
}

static void think(Combat &c, int index, const RoomHeader *room, const Nav &nav, float dt) {
    Fighter &f = c.fighters[index];
    f.time += dt;
    f.hurt = fmaxf(0.0f, f.hurt - dt);
    if (f.doing == Doing::AWAY) return;
    if (f.doing == Doing::BROKEN) {
        if (f.time > 5.0f) f.doing = Doing::AWAY;
        else step_pieces(f, room, dt);
        return;
    }
    if (f.doing == Doing::FORMING) {
        if (f.time >= 1.0f) f.doing = Doing::HUNTING, f.time = 0.0f;
        return;
    }
    float head[3], eye[3];
    head_of(f.body, head, HEAD_Z);
    head_of(c.me, eye, 100.0f);
    const float dx = eye[0] - head[0], dy = eye[1] - head[1], flat = fmaxf(sqrtf(dx * dx + dy * dy), 1.0f);
    f.look -= dt;
    if (f.look <= 0.0f) {
        f.look = 0.25f;
        f.sees = c.down <= 0.0f && ray_clear(room, head, eye);
    }
    f.rest -= dt;
    f.turn_in -= dt;
    if (f.turn_in <= 0.0f) f.side = -f.side, f.turn_in = 0.8f + 1.6f * chance(c);

    float way[2] = {0.0f, 0.0f}; // where to go, in the room
    if (f.doing == Doing::AIMING) {
        if (!f.sees || c.down > 0.0f || (f.hurt > 0.0f && f.time < AIM_TIME)) {
            f.doing = Doing::HUNTING;
            f.rest = 0.5f;
        } else if (f.time >= AIM_TIME + BURST_TIME * float(3 - f.shots)) {
            fighter_fires(c, f, room);
            if (--f.shots == 0) f.doing = Doing::HUNTING, f.rest = 1.4f + 2.0f * chance(c);
        }
    } else {
        int aiming = 0;
        for (int i = 0; i < c.count; i++) aiming += c.fighters[i].doing == Doing::AIMING;
        // Two at a time at most, so that there is a way out.
        if (f.sees && flat < 600.0f && f.rest <= 0.0f && aiming < 2) {
            f.doing = Doing::AIMING;
            f.time = 0.0f;
            f.shots = 3;
        } else if (!f.sees || flat > 330.0f) {
            nav_way(nav, f.body.feet, way);
        } else {
            const float back = flat < 150.0f ? -0.8f : 0.0f;
            way[0] = dx / flat * back - dy / flat * f.side * 0.8f;
            way[1] = dy / flat * back + dx / flat * f.side * 0.8f;
        }
    }
    if (c.down > 0.0f) way[0] = way[1] = 0.0f;
    // Keep apart.
    for (int i = -1; i < c.count; i++) {
        if (i == index || (i >= 0 && (c.fighters[i].doing == Doing::BROKEN || c.fighters[i].doing == Doing::AWAY))) continue;
        const float *o = i < 0 ? c.me.feet : c.fighters[i].body.feet;
        const float x = f.body.feet[0] - o[0], y = f.body.feet[1] - o[1], far = sqrtf(x * x + y * y);
        if (far < 60.0f && far > 0.1f) way[0] += x / far * (60.0f - far) / 25.0f, way[1] += y / far * (60.0f - far) / 25.0f;
    }

    const float size = sqrtf(way[0] * way[0] + way[1] * way[1]);
    f.moving = size > 0.15f;
    const float face = f.sees || !f.moving ? atan2f(dy, dx) : atan2f(way[1], way[0]);
    f.body.yaw = wrap(f.body.yaw + fmaxf(-5.0f * dt, fminf(5.0f * dt, wrap(face - f.body.yaw))));
    const float speed = f.moving ? WALK * (f.hurt > 0.0f ? 0.3f : 1.0f) / fmaxf(size, 1.0f) : 0.0f;
    const float s = sinf(f.body.yaw), co = cosf(f.body.yaw), before[2] = {f.body.feet[0], f.body.feet[1]};
    player_move(f.body, room, {(way[0] * co + way[1] * s) * speed, (way[0] * s - way[1] * co) * speed, 0.0f, 0.0f}, dt);
    if (f.moving) {
        const float x = f.body.feet[0] - before[0], y = f.body.feet[1] - before[1], gone = sqrtf(x * x + y * y);
        f.stride = wrap(f.stride + gone * 0.075f);
        if (f.sees && gone < PLAYER_SPEED * speed * dt * 0.3f) f.turn_in = 0.0f; // walked into something
    }
    f.raise = toward(f.raise, f.doing == Doing::AIMING ? 1.0f : 0.0f, dt * 3.5f);
    f.aim = toward(f.aim, atan2f(eye[2] - 10.0f - f.body.feet[2] - 94.0f, flat), dt * 3.0f);
}

static void step_pellets(Combat &c, const RoomHeader *room, float dt) {
    for (Pellet &p : c.pellets) {
        if (p.life <= 0.0f) continue;
        p.life -= dt;
        const float speed = sqrtf(p.speed[0] * p.speed[0] + p.speed[1] * p.speed[1] + p.speed[2] * p.speed[2]), go = speed * dt;
        const float dir[3] = {p.speed[0] / speed, p.speed[1] / speed, p.speed[2] / speed};
        RayHit hit;
        const bool wall = ray_room(room, p.at, dir, go, hit);
        const float reach = wall ? hit.distance : go;
        // Nearest to the player's axis along the way.
        const float x = c.me.feet[0] - p.at[0], y = c.me.feet[1] - p.at[1], flat = dir[0] * dir[0] + dir[1] * dir[1];
        const float t = fmaxf(0.0f, fminf(reach, flat > 1e-6f ? (x * dir[0] + y * dir[1]) / flat : 0.0f));
        const float nx = p.at[0] + dir[0] * t - c.me.feet[0], ny = p.at[1] + dir[1] * t - c.me.feet[1], z = p.at[2] + dir[2] * t - c.me.feet[2];
        if (c.down <= 0.0f && nx * nx + ny * ny < 17.0f * 17.0f && z > 0.0f && z < PLAYER_HEIGHT) {
            p.life = 0.0f;
            c.hurt = 1.0f;
            c.since_hurt = 0.0f;
            if (!c.safe) c.health -= PELLET_HARM;
            if (c.health <= 0.0f) c.health = 0.0f, c.down = 1e-3f;
            continue;
        }
        for (int i = 0; i < 3; i++) p.at[i] += dir[i] * reach;
        if (wall) {
            for (int i = 0; i < 3; i++) p.at[i] += hit.normal[i] * 2.0f;
            burst(c, PuffKind::SPARK, p.at, hit.normal, 4, 90.0f, 0.35f, 2.2f, 0.0f);
            burst(c, PuffKind::DUST, p.at, hit.normal, 1, 14.0f, 0.8f, 8.0f, 20.0f);
            p.life = 0.0f;
        }
    }
}

// Distance along a ray to a figure, or -1; `head` tells where.
static float ray_fighter(const Fighter &f, const float from[3], const float dir[3], bool &head) {
    float best = -1.0f, d[3];
    for (int i = 0; i < 3; i++) d[i] = f.body.feet[i] - from[i];
    const float hz = d[2] + HEAD_Z, along = d[0] * dir[0] + d[1] * dir[1] + hz * dir[2];
    const float off = d[0] * d[0] + d[1] * d[1] + hz * hz - along * along;
    if (along > 0.0f && off < HEAD_SIZE * HEAD_SIZE) best = along - sqrtf(HEAD_SIZE * HEAD_SIZE - off), head = true;
    const float flat = dir[0] * dir[0] + dir[1] * dir[1];
    if (flat > 1e-6f) {
        const float t = (d[0] * dir[0] + d[1] * dir[1]) / flat, x = dir[0] * t - d[0], y = dir[1] * t - d[1], miss = x * x + y * y;
        if (miss < BODY_SIZE * BODY_SIZE) {
            const float at = t - sqrtf((BODY_SIZE * BODY_SIZE - miss) / flat), z = dir[2] * at - d[2];
            if (at > 0.0f && z > 0.0f && z < BODY_TOP && (best < 0.0f || at < best)) best = at, head = false;
        }
    }
    return best;
}

static void player_fires(Combat &c, const RoomHeader *room) {
    c.rounds--;
    c.shots++;
    c.cooldown = SHOT_TIME;
    c.kick = 1.0f;
    float eye[3];
    player_eye(c.me, eye);
    const float cp = cosf(c.me.pitch), dir[3] = {cosf(c.me.yaw) * cp, sinf(c.me.yaw) * cp, sinf(c.me.pitch)};
    RayHit hit;
    const bool wall = ray_room(room, eye, dir, 5000.0f, hit);
    float far = wall ? hit.distance : 5000.0f;
    Fighter *struck = nullptr;
    bool in_head = false;
    for (int i = 0; i < c.count; i++) {
        Fighter &f = c.fighters[i];
        if (f.doing != Doing::HUNTING && f.doing != Doing::AIMING) continue;
        bool head = false;
        const float t = ray_fighter(f, eye, dir, head);
        if (t > 0.0f && t < far) far = t, struck = &f, in_head = head;
    }
    // Smoke from the muzzle: a little ahead, right and down.
    float muzzle[3];
    const float side[3] = {sinf(c.me.yaw), -cosf(c.me.yaw), 0.0f};
    for (int i = 0; i < 3; i++) muzzle[i] = eye[i] + dir[i] * 44.0f + side[i] * 8.0f - (i == 2 ? 7.0f : 0.0f);
    const float rise[3] = {dir[0] * 30.0f, dir[1] * 30.0f, 18.0f};
    puff(c, PuffKind::SMOKE, muzzle, rise, 0.9f, 5.0f, 20.0f);
    if (!wall && !struck) return;
    float at[3], normal[3];
    for (int i = 0; i < 3; i++) at[i] = eye[i] + dir[i] * (far - 2.0f), normal[i] = struck ? -dir[i] : hit.normal[i];
    burst(c, PuffKind::SPARK, at, normal, 5, 110.0f, 0.35f, 2.4f, 0.0f);
    burst(c, PuffKind::DUST, at, normal, 2, 16.0f, 0.9f, 9.0f, 24.0f);
    if (!struck) return;
    c.hits++;
    struck->health -= in_head ? 2.0f * SHOT_HARM : SHOT_HARM;
    struck->hurt = 0.25f;
    if (struck->health <= 0.0f) shatter(c, *struck);
}

static void step_puffs(Combat &c, float dt) {
    for (Puff &p : c.puffs) {
        if (p.life <= 0.0f) continue;
        p.age += dt;
        if (p.age >= p.life) {
            p.life = 0.0f;
            continue;
        }
        const float drag = p.kind == PuffKind::SPARK ? 1.0f : fmaxf(0.0f, 1.0f - 1.8f * dt);
        for (int i = 0; i < 3; i++) p.speed[i] *= drag, p.at[i] += p.speed[i] * dt;
        if (p.kind == PuffKind::SPARK) p.speed[2] -= 500.0f * dt;
        p.size += p.grow * dt;
    }
}

void combat_step(Combat &c, const RoomHeader *room, Nav &nav, const Orders &orders, float dt) {
    if (!(dt > 0.0f)) return;
    dt = fminf(dt, 0.1f);
    if (c.count == 0) return player_move(c.me, room, orders.wish, dt);
    c.kick = fmaxf(0.0f, c.kick - dt * 6.0f);
    c.hurt = fmaxf(0.0f, c.hurt - dt * 2.5f);
    c.cooldown -= dt;
    if (c.down > 0.0f) {
        c.down += dt;
        if (c.down > BEATEN_TIME) return combat_start(c, room, nav, c.count);
    } else {
        player_move(c.me, room, orders.wish, dt);
        c.since_hurt += dt;
        if (c.since_hurt > 4.0f) c.health = fminf(100.0f, c.health + 22.0f * dt);
        if (c.reloading > 0.0f) {
            c.reloading -= dt;
            if (c.reloading <= 0.0f) c.reloading = 0.0f, c.rounds = ROUNDS;
        } else if (c.rounds < ROUNDS && (orders.reload || (c.rounds == 0 && c.cooldown <= 0.0f))) {
            c.reloading = RELOAD_TIME;
        } else if (orders.fire && c.cooldown <= 0.0f && c.rounds > 0) {
            player_fires(c, room);
        }
    }
    c.goal_in -= dt;
    if (c.goal_in <= 0.0f) c.goal_in = 0.4f, nav_goal(nav, c.me.feet);
    for (int i = 0; i < c.count; i++) think(c, i, room, nav, dt);
    step_pellets(c, room, dt);
    step_puffs(c, dt);
    if (combat_standing(c) == 0 && c.down <= 0.0f) {
        c.between += dt;
        if (c.between > 5.5f) c.between = 0.0f, new_wave(c, nav);
    }
}

Orders combat_bot(const Combat &c, const RoomHeader *room, const Nav &) {
    Orders o{};
    float eye[3], best = 1e30f, aim[3] = {};
    player_eye(c.me, eye);
    bool seen = false;
    for (int i = 0; i < c.count; i++) {
        const Fighter &f = c.fighters[i];
        if (f.doing != Doing::HUNTING && f.doing != Doing::AIMING) continue;
        float chest[3];
        head_of(f.body, chest, 82.0f);
        const float x = chest[0] - eye[0], y = chest[1] - eye[1], far = x * x + y * y;
        const bool sees = ray_clear(room, eye, chest);
        if ((seen && !sees) || (sees == seen && far >= best)) continue;
        seen = sees;
        best = far;
        for (int k = 0; k < 3; k++) aim[k] = chest[k];
    }
    if (best < 1e29f) {
        const float x = aim[0] - eye[0], y = aim[1] - eye[1];
        const float turn = wrap(atan2f(y, x) - c.me.yaw), lift = atan2f(aim[2] - eye[2], sqrtf(x * x + y * y)) - c.me.pitch;
        o.wish.turn_right = fmaxf(-1.0f, fminf(1.0f, -turn * 6.0f));
        o.wish.up = fmaxf(-1.0f, fminf(1.0f, lift * 6.0f));
        o.fire = seen && fabsf(turn) < 0.04f && fabsf(lift) < 0.05f;
        if (!seen) o.wish.ahead = 0.8f;
    }
    o.wish.right = (c.shots / 5) & 1 ? 0.7f : -0.7f;
    o.reload = !seen && c.rounds < 4;
    return o;
}
