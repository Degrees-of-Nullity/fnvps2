// What is seen of a blast: a flash, fire, black smoke, dust along the ground and embers that fall. It is only looked at: it takes no number of
// chance from the game, changes nothing in it and is not saved. Each picture is worked out from the age alone.
#include "play.h"

#include <math.h>

namespace play {

namespace {

constexpr float ROUND = 6.2832f, FALLS = 500;
constexpr int FIRES = 10, SMOKES = 8, DUSTS = 8, EMBERS = 6;
static_assert(2 + FIRES + SMOKES + DUSTS + EMBERS == FIRE_SPRITES);

struct Dice {
    uint32_t now;
    float roll() {
        now = now * 1664525u + 1013904223u;
        return float(now >> 8) / 16777216.0f;
    }
};
float eased(float part) {
    const float left = 1 - part;
    return 1 - left * left * left;
}

struct Shower {
    Scene &out;
    const View view;
    float covers; // of FIRE_COVERS, what is left

    // Half its width as `size`. What would cover too much of the picture is left out: the console fills only so many dots in time.
    void put(const float *at, float size, float turn, uint32_t texture, const float *color, float alpha, bool add) {
        if (out.sprite_count >= MAX_SPRITES || size <= 0 || alpha <= 0) return;
        const float to[3] = {at[0] - out.camera.eye[0], at[1] - out.camera.eye[1], at[2] - out.camera.eye[2]}, far = dot(view.ahead, to);
        if (far < VIEW_NEAR) return;
        const float wide = fminf(2.83f * size * view.scale_x / far, float(SCREEN_WIDTH)) / SCREEN_WIDTH, high = fminf(2.83f * size * view.scale_y / far, float(SCREEN_HEIGHT)) / SCREEN_HEIGHT;
        if (wide * high > covers) return;
        covers -= wide * high;
        Sprite &p = out.sprites[out.sprite_count++];
        for (int k = 0; k < 3; ++k) p.at[k] = at[k], p.color[k] = uint8_t(fminf(color[k] * 128, 255.0f));
        p.color[3] = uint8_t(fminf(alpha * 128, 255.0f));
        p.size = size, p.turn = turn, p.texture = texture, p.add = add;
    }
};

void show(const Fireball &f, const Glow &glow, Shower &s) {
    Dice dice{f.which * 2654435761u + 77};
    const float size = f.size, age = f.age;
    float day[3];
    light(glow, f.at, day);
    const float middle[3] = {f.at[0], f.at[1], f.at[2] + size * 0.35f};
    static const float white[3] = {1.99f, 1.85f, 1.45f}, orange[3] = {1.6f, 0.6f, 0.12f}, ember[3] = {1.99f, 1.1f, 0.4f};
    if (age < 0.1f) s.put(middle, size * (1.8f + 9 * age), 0, TEXTURE_GLOW, white, 1.99f * (1 - age / 0.1f), true);
    if (age < 0.6f) s.put(middle, size * (1.4f + 0.8f * age), 1, TEXTURE_GLOW, orange, 0.7f * (1 - age / 0.6f), true);
    // Lumps of fire, some that stay near the middle and some that go far, so that it is no ball. Yellow, then orange and red.
    for (int i = 0; i < FIRES; ++i) {
        const float out = 0.25f + 0.75f * float(i * 7 % FIRES) / (FIRES - 1), late = 0.1f * dice.roll() * out, part = (age - late) / (0.38f + 0.42f * dice.roll());
        const float side = ROUND * (float(i) + dice.roll()) / FIRES, rise = 0.02f + 0.96f * dice.roll(), turn = ROUND * dice.roll(), big = 0.3f + 0.3f * dice.roll();
        if (part < 0 || part >= 1) continue;
        const float gone = eased(part), way = size * (0.1f + 0.95f * out * gone), flat = sqrtf(1 - rise * rise), hot = 1 - part, left = 1 - part * part * part;
        const float at[3] = {middle[0] + cosf(side) * flat * way, middle[1] + sinf(side) * flat * way, middle[2] + rise * way + 60 * part};
        const float color[3] = {1.5f * left, (0.78f * hot * hot + 0.12f * hot) * (1.25f - 0.5f * out), 0.3f * hot * hot * hot};
        s.put(at, size * (big * (1.15f - 0.5f * out) + 0.3f * gone), turn + part * 1.4f, TEXTURE_PUFF, color, 0.72f * left, true);
    }
    // Black smoke that rises, and is seen when the fire before it goes out.
    for (int i = 0; i < SMOKES; ++i) {
        const float out = 0.2f + 0.8f * float(i * 3 % SMOKES) / (SMOKES - 1), late = 0.05f + 0.15f * dice.roll(), lasts = 1.8f + 1.2f * dice.roll();
        const float side = ROUND * (float(i) + dice.roll()) / SMOKES, rise = 0.15f + 0.85f * dice.roll(), turn = ROUND * dice.roll(), dark = 0.1f + 0.2f * dice.roll();
        const float old = age - late, part = old / lasts;
        if (part < 0 || part >= 1) continue;
        const float gone = eased(part), way = size * (0.2f + 0.75f * out * gone), flat = sqrtf(1 - rise * rise), tone = dark + 0.25f * part;
        const float at[3] = {middle[0] + cosf(side) * flat * way, middle[1] + sinf(side) * flat * way, middle[2] + rise * way + size * 1.1f * gone};
        const float color[3] = {day[0] * tone, day[1] * tone, day[2] * tone};
        s.put(at, size * (0.42f + 0.62f * gone), turn + old * 0.3f, TEXTURE_PUFF, color, 1.99f * fminf(old / 0.1f, 1.0f) * (1 - part * part), false);
    }
    // Dust that runs along the ground.
    for (int i = 0; i < DUSTS; ++i) {
        const float part = age / (0.9f + 0.8f * dice.roll()), side = ROUND * (float(i) + dice.roll()) / DUSTS, turn = ROUND * dice.roll();
        if (part >= 1) continue;
        const float gone = eased(part), way = size * (0.3f + 1.7f * gone), at[3] = {f.at[0] + cosf(side) * way, f.at[1] + sinf(side) * way, f.at[2] + size * (0.12f + 0.16f * gone)};
        const float color[3] = {day[0] * 0.8f, day[1] * 0.66f, day[2] * 0.5f};
        s.put(at, size * (0.25f + 0.4f * gone), turn + age * 0.5f, TEXTURE_PUFF, color, 1.4f * (1 - part), false);
    }
    for (int i = 0; i < EMBERS; ++i) {
        const float lasts = 0.7f + 0.7f * dice.roll(), side = ROUND * dice.roll(), fast = size * (1.6f + 2.4f * dice.roll()), up = size * (1.8f + 2 * dice.roll()), wide = 4 + 4 * dice.roll();
        if (age >= lasts) continue;
        const float at[3] = {middle[0] + cosf(side) * fast * age, middle[1] + sinf(side) * fast * age, fmaxf(middle[2] + up * age - FALLS / 2 * age * age, f.at[2] + 2)};
        s.put(at, wide, 0, TEXTURE_GLOW, ember, 1.99f * (1 - age / lasts), true);
    }
}

} // namespace

void fireball_at(Battle &b, const float at[3], float damage) {
    Fireball *f = b.fireballs;
    for (Fireball &one : b.fireballs) {
        if (one.size <= 0) {
            f = &one;
            break;
        }
        if (one.age > f->age) f = &one;
    }
    *f = {{at[0], at[1], at[2]}, 0, fminf(110 + 0.5f * damage, 210.0f), b.blasts};
}

void fireballs_step(Battle &b, float dt) {
    for (Fireball &f : b.fireballs)
        if (f.size > 0 && (f.age += dt) >= FIREBALL_LASTS) f.size = 0;
}

void fireballs_show(const Battle &b, const Glow &glow, Scene &out) {
    Shower s{out, view_of(out.camera), FIRE_COVERS};
    // The youngest first: when there is no room for all, an old one's smoke is missed the least.
    const Fireball *young = &b.fireballs[0], *old = &b.fireballs[1];
    if (old->size > 0 && old->age < young->age) young = &b.fireballs[1], old = &b.fireballs[0];
    if (young->size > 0) show(*young, glow, s);
    if (old->size > 0) show(*old, glow, s);
}
} // namespace play
