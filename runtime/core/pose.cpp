#include "combat.h"

#include <math.h>

// Right before left.
const Part LIMB_PART[LIMBS] = {HIPS, TORSO, HEAD, UPPER_ARM, FOREARM, UPPER_ARM, FOREARM, THIGH, SHIN, THIGH, SHIN, GUN};

// A child of `p` at `offset`, swung about its y axis; positive lifts what hangs down forwards.
static Frame joint(const Frame &p, float x, float y, float z, float swing) {
    Frame f;
    const float s = sinf(swing), c = cosf(swing);
    for (int i = 0; i < 3; i++) {
        f.at[i] = p.at[i] + p.axis[0][i] * x + p.axis[1][i] * y + p.axis[2][i] * z;
        f.axis[0][i] = p.axis[0][i] * c + p.axis[2][i] * s;
        f.axis[1][i] = p.axis[1][i];
        f.axis[2][i] = p.axis[2][i] * c - p.axis[0][i] * s;
    }
    return f;
}

void pose_fighter(const Fighter &f, Frame out[LIMBS]) {
    if (f.doing == Doing::BROKEN) {
        // Pieces shrink away at the end.
        const float size = f.time < 4.0f ? 1.0f : fmaxf(0.0f, 1.0f - (f.time - 4.0f));
        for (int i = 0; i < LIMBS; i++) {
            out[i] = f.pieces[i].frame;
            for (auto &axis : out[i].axis) for (float &v : axis) v *= size;
        }
        return;
    }
    const float walk = f.moving ? 1.0f : 0.0f, s = sinf(f.stride), c = cosf(f.stride);
    const float yaw = f.body.yaw, flinch = f.hurt > 0.0f ? f.hurt * 1.6f : 0.0f;
    const Frame root = {{{cosf(yaw), sinf(yaw), 0.0f}, {-sinf(yaw), cosf(yaw), 0.0f}, {0.0f, 0.0f, 1.0f}},
                        {f.body.feet[0], f.body.feet[1], f.body.feet[2] + f.body.eye_lag}};
    const float bob = walk * 1.5f * fabsf(s);
    out[0] = joint(root, 0, 0, 58.0f + bob, 0);
    out[1] = joint(out[0], 0, 0, 2.0f, flinch - 0.08f * walk);
    out[2] = joint(out[1], 0, 0, 41.0f, f.aim * 0.6f * f.raise + flinch * 0.5f);
    const float swing = walk * 0.5f * s, up = 1.5708f + f.aim - 0.0f;
    const float right = (0.12f + swing) * (1.0f - f.raise) + (up - 0.25f) * f.raise;
    const float left = (0.12f - swing) * (1.0f - f.raise) + (up - 0.7f) * f.raise;
    out[3] = joint(out[1], 0, -23.0f, 34.0f, right - flinch);
    out[4] = joint(out[3], 0, 0, -22.0f, 0.35f * (1.0f - f.raise) + 0.25f * f.raise);
    out[5] = joint(out[1], 0, 23.0f, 34.0f, left - flinch);
    out[6] = joint(out[5], 0, 0, -22.0f, 0.35f * (1.0f - f.raise) + 0.7f * f.raise);
    out[7] = joint(out[0], 0, -9.0f, 0, -0.55f * walk * s);
    out[8] = joint(out[7], 0, 0, -28.0f, -walk * (0.25f + 0.45f * fmaxf(0.0f, -c)));
    out[9] = joint(out[0], 0, 9.0f, 0, 0.55f * walk * s);
    out[10] = joint(out[9], 0, 0, -28.0f, -walk * (0.25f + 0.45f * fmaxf(0.0f, c)));
    // The gun continues the forearm: its x is the arm's down, its z the arm's front.
    const Frame hand = joint(out[4], 0, 0, -22.0f, 0);
    out[11] = hand;
    for (int i = 0; i < 3; i++) {
        out[11].axis[0][i] = -hand.axis[2][i];
        out[11].axis[2][i] = hand.axis[0][i];
    }
    if (f.doing != Doing::FORMING) return;
    // Rises from the floor in pieces that find their places.
    const float left_over = fminf(1.0f, fmaxf(0.0f, 1.0f - f.time)), away = left_over * left_over;
    for (int i = 0; i < LIMBS; i++) {
        const float turn = float(i) * 2.4f + away * 4.0f;
        out[i].at[0] += cosf(turn) * 26.0f * away;
        out[i].at[1] += sinf(turn) * 26.0f * away;
        out[i].at[2] += (f.body.feet[2] + 6.0f - out[i].at[2]) * away;
        const Frame turned = joint(out[i], 0, 0, 0, away * (3.0f + float(i % 3)));
        const float size = 1.0f - 0.8f * away;
        for (int k = 0; k < 3; k++) for (int j = 0; j < 3; j++) out[i].axis[k][j] = turned.axis[k][j] * size;
    }
}

void pose_held(const Combat &c, Frame &out) {
    const Frame root = {{{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}, {0, 0, 0}};
    const float r = c.reloading > 0.0f ? sinf(3.14159f * (1.0f - c.reloading / RELOAD_TIME)) : 0.0f;
    const float fallen = c.down > 0.0f ? fminf(c.down * 2.0f, 1.0f) : 0.0f;
    out = joint(root, 19.0f - 2.0f * c.kick, -7.5f, -8.0f - 7.0f * r - 12.0f * fallen, 0.08f * c.kick - 0.9f * r);
    for (auto &axis : out.axis) for (float &v : axis) v *= 0.6f;
}
