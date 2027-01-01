#include "show.h"

#include <math.h>
#include <stdio.h>

namespace {

constexpr u32 rgba(u32 r, u32 g, u32 b, u32 a) { return r | g << 8 | b << 16 | a << 24; }
constexpr u32 CREAM = rgba(236, 220, 190, 0x70), DARK = rgba(20, 12, 10, 0x40), TEAL = rgba(70, 170, 160, 0x70), RED = rgba(210, 70, 40, 0x78);

// x and width in dots of the picture, so that the parts of a letter are equally wide.
void rect(Scene &s, int x, int y, int width, int height, u32 color) {
    const int left = pixels_of(x);
    if (width > 0) quad_plain(s.quads, left, y, pixels_of(x + width) - left, height, color);
}

// Five rows of three dots, a row in every octal digit.
constexpr u16 LETTERS[26] = {025755, 065656, 034443, 065556, 074647, 074644, 034553, 055755, 072227, 011152, 055655, 044447, 057755,
                             065555, 025552, 065644, 025563, 065655, 034216, 072222, 055557, 055552, 055775, 055255, 055222, 071247};
constexpr u16 DIGITS[10] = {075557, 026227, 061247, 061216, 055711, 074616, 034757, 071122, 075757, 075716};

void text(Scene &s, const char *t, int middle, int y, int dot, u32 color) {
    int length = 0;
    while (t[length]) ++length;
    int x = middle - (length * 4 - 1) * dot / 2;
    for (; *t; ++t, x += 4 * dot) {
        const u16 g = *t >= 'A' && *t <= 'Z' ? LETTERS[*t - 'A'] : *t >= '0' && *t <= '9' ? DIGITS[*t - '0'] : 0;
        for (int row = 0; row < 5; ++row) {
            const u32 bits = g >> (3 * (4 - row)) & 7;
            for (int c = 0; c < 3; ++c) {
                if (!(bits & 4 >> c)) continue;
                int wide = 1;
                while (c + wide < 3 && (bits & 4 >> (c + wide))) ++wide;
                rect(s, x + c * dot, y + row * dot, wide * dot, dot, color);
                c += wide;
            }
        }
    }
}

void sprite(Scene &s, const float *at, float size, float turn, u32 texture, const float *color, float alpha, bool add) {
    if (s.sprite_count >= MAX_SPRITES) return;
    Sprite &p = s.sprites[s.sprite_count++];
    for (int i = 0; i < 3; ++i) {
        p.at[i] = at[i];
        p.color[i] = static_cast<u8>(fminf(color[i] * 128.0f, 255.0f));
    }
    p.color[3] = static_cast<u8>(fminf(fmaxf(alpha, 0.0f) * 128.0f, 255.0f));
    p.size = size;
    p.turn = turn;
    p.texture = texture;
    p.add = add;
}

void display(Scene &s, const Combat &c) {
    // In columns, as the screen is cleared (chain.cpp).
    for (int x = 0; c.hurt > 0.0f && x < SCREEN_WIDTH; x += 32) rect(s, x, 0, 32, SCREEN_HEIGHT, rgba(170, 30, 10, static_cast<u32>(c.hurt * 30.0f)));
    constexpr int X = SCREEN_WIDTH / 2, Y = SCREEN_HEIGHT / 2, BOTTOM = SCREEN_HEIGHT - 44;
    if (c.down <= 0.0f && c.reloading <= 0.0f) {
        const int gap = 5 + static_cast<int>(c.kick * 7.0f);
        rect(s, X - gap - 7, Y - 1, 7, 2, CREAM);
        rect(s, X + gap, Y - 1, 7, 2, CREAM);
        rect(s, X - 1, Y - gap - 7, 2, 7, CREAM);
        rect(s, X - 1, Y + gap, 2, 7, CREAM);
    }
    rect(s, 30, BOTTOM - 3, 126, 14, DARK);
    rect(s, 33, BOTTOM, static_cast<int>(c.health * 1.2f), 8, c.health > 35.0f ? TEAL : RED);
    for (int i = 0; i < ROUNDS; ++i) rect(s, SCREEN_WIDTH - 40 - i * 10, BOTTOM - 4, 6, 15, i < c.rounds ? CREAM : DARK);
    for (int i = 0; i < combat_standing(c); ++i) rect(s, SCREEN_WIDTH - 42 - i * 14, 30, 9, 9, RED);
    char line[24];
    snprintf(line, sizeof line, "WAVE %d", c.wave);
    text(s, line, 66, 28, 3, CREAM);
    if (c.down > 0.0f) text(s, "YOU ARE BEATEN", X, 170, 5, RED);
    else if (c.reloading > 0.0f) text(s, "RELOADING", X, 250, 3, CREAM);
    else if (combat_standing(c) == 0) text(s, "THE KILN IS QUIET", X, 150, 4, CREAM);
}

} // namespace

void show(Scene &s, const Combat &c, const Glow &glow, bool bars, const FrameStats &last, const char *prompt) {
    s.placed_count = s.thing_count = s.actor_count = s.sprite_count = s.shadow_count = s.quads.count = 0;
    s.quads.picture = nullptr;
    player_eye(c.me, s.camera.eye);
    s.camera.yaw = c.me.yaw;
    s.camera.pitch = c.me.pitch + c.kick * 0.012f;
    s.has_held = c.count > 0;
    s.held_came = s.has_hands = s.has_other = false;
    if (s.has_held) {
        s.held.part = GUN;
        pose_held(c, s.held.frame);
        light(glow, c.me.feet, s.held.tint, CHEST);
    }
    for (int i = 0; i < c.count; ++i) {
        const Fighter &f = c.fighters[i];
        if (f.doing == Doing::AWAY) continue;
        Frame limbs[LIMBS];
        pose_fighter(f, limbs);
        float tint[3];
        light(glow, f.body.feet, tint, CHEST);
        if (f.hurt > 0.0f) for (float &t : tint) t = fminf(t + f.hurt * 3.0f, MOST_TINT);
        for (int k = 0; k < LIMBS; ++k) {
            Placed &p = s.placed[s.placed_count++];
            p.part = LIMB_PART[k];
            p.frame = limbs[k];
            for (int j = 0; j < 3; ++j) p.tint[j] = tint[j];
        }
    }
    static const float ember[3] = {1.9f, 0.95f, 0.35f}, dust[3] = {0.86f, 0.62f, 0.45f};
    for (int i = 0; i < PUFFS; ++i) {
        const Puff &p = c.puffs[i];
        if (p.life <= 0.0f) continue;
        const float left = 1.0f - p.age / p.life, turn = static_cast<float>(i) * 1.7f;
        if (p.kind == PuffKind::SPARK || p.kind == PuffKind::GLOW) {
            sprite(s, p.at, p.size, turn, TEXTURE_GLOW, ember, left * 1.5f, true);
            continue;
        }
        float color[3];
        light(glow, p.at, color);
        for (int k = 0; k < 3; ++k) color[k] *= p.kind == PuffKind::DUST ? dust[k] : 0.72f;
        sprite(s, p.at, p.size, turn + p.age * 0.5f, TEXTURE_PUFF, color, left * 0.62f, false);
    }
    for (const Pellet &p : c.pellets) if (p.life > 0.0f) sprite(s, p.at, 7.0f, 0.0f, TEXTURE_GLOW, ember, 1.9f, true);
    if (c.kick > 0.75f) {
        const float cp = cosf(c.me.pitch), sy = sinf(c.me.yaw), cy = cosf(c.me.yaw);
        const float at[3] = {s.camera.eye[0] + cy * cp * 46.0f + sy * 10.0f, s.camera.eye[1] + sy * cp * 46.0f - cy * 10.0f, s.camera.eye[2] + sinf(c.me.pitch) * 46.0f - 8.5f};
        sprite(s, at, 6.0f, c.kick * 9.0f, TEXTURE_GLOW, ember, 0.85f, true);
    }
    if (c.count > 0) display(s, c);
    if (prompt) text(s, prompt, SCREEN_WIDTH / 2, 300, 3, CREAM);
    if (!bars) return;
    // 10 pixels a millisecond: drawing above, building below. The white marks are 1/60 s and 1/30 s.
    rect(s, 24, 52, static_cast<int>(last.draw_us / 100), 6, rgba(255, 160, 32, 0x80));
    rect(s, 24, 60, static_cast<int>(last.build_us / 100), 6, rgba(64, 176, 255, 0x80));
    rect(s, 24 + 167, 48, 2, 22, rgba(255, 255, 255, 0x80));
    rect(s, 24 + 333, 48, 2, 22, rgba(255, 255, 255, 0x80));
}
