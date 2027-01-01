#include "hear.h"

#include <math.h>
#include <string.h>

constexpr float HALF_PI = 1.57079633f;
constexpr float NEAR = 130.0f, FAR = 2600.0f;    // full loudness up to here; nothing from there
constexpr float STEP_LENGTH = 74.0f, JUMP = 60.0f; // a longer way in one frame is no walking
constexpr float FAINT = 0.004f;                  // of full scale: not worth a voice
constexpr float FIRE_LEVEL = 0.13f, FIRE_FADE = 0.8f; // a second
constexpr int SAME = 4;                          // voices for one kind of sound
constexpr float SLACK = 0.05f;                   // the driver starts a voice a little after we do

// How loud, how much it matters when voices run out, how much the pitch varies.
struct Nature {
    float level, weight, vary;
};
static const Nature NATURE[] = {
    {0.62f, 4.0f, 0.03f}, // SHOT
    {0.42f, 4.0f, 0.0f},  // RELOAD
    {0.75f, 1.5f, 0.06f}, // HIT
    {0.95f, 3.0f, 0.05f}, // SHATTER
    {0.70f, 2.0f, 0.05f}, // ENEMY_SHOT
    {0.50f, 1.0f, 0.12f}, // PELLET
    {0.62f, 4.0f, 0.04f}, // HURT
    {0.55f, 8.0f, 0.0f},  // WAVE
    {0.62f, 8.0f, 0.0f},  // BEATEN
    {0.20f, 1.0f, 0.05f}, // STEP
};
static const Nature &nature(Sound s) { return NATURE[int(s) < int(Sound::STEP) ? int(s) : int(Sound::STEP)]; }
static int kind(Sound s) { return int(s) < int(Sound::STEP) ? int(s) : int(Sound::STEP); }

static uint32_t next(uint32_t &r) {
    r ^= r << 13;
    r ^= r >> 17;
    r ^= r << 5;
    return r;
}

const char *sounds_check(const SoundHeader *f, uint32_t size) {
    if (size < sizeof(SoundHeader) || memcmp(f->magic, "SNDS", 4) != 0 || f->version != 1) return "sounds: not a version 1 file";
    if (f->sounds != SOUNDS) return "sounds: made for another engine";
    if (f->data_offset % 64 != 0 || f->data_offset < sizeof(SoundHeader) + SOUNDS * sizeof(SoundRecord) || f->data_bytes % 64 != 0 ||
        f->data_offset > size || f->data_bytes > size - f->data_offset)
        return "sounds: data out of range";
    if (f->data_bytes > SPU_MOST) return "sounds: too much for the SPU2";
    const SoundRecord *r = sounds_table(f);
    const uint8_t *data = reinterpret_cast<const uint8_t *>(f) + f->data_offset;
    for (int i = 0; i < SOUNDS; i++) {
        if (r[i].offset % 16 != 0 || r[i].bytes % 16 != 0 || r[i].bytes == 0 || r[i].offset > f->data_bytes || r[i].bytes > f->data_bytes - r[i].offset)
            return "sounds: sound out of range";
        if (r[i].rate < 4000 || r[i].rate > 48000 || r[i].loops != (i == int(Sound::FIRE) ? 1u : 0u)) return "sounds: bad rate or loop";
        const uint8_t *b = data + r[i].offset;
        for (uint32_t k = 0; k < r[i].bytes; k += 16) {
            const bool first = k == 0, last = k + 16 == r[i].bytes;
            const uint8_t flags = r[i].loops ? uint8_t(2 | (first ? 4 : 0) | (last ? 1 : 0)) : uint8_t(last ? 1 : 0);
            if ((b[k] & 15) > 12 || b[k] >> 4 > 4 || b[k + 1] != flags) return "sounds: bad block";
        }
    }
    return nullptr;
}

void ear_start(Ear &e) {
    const uint32_t random = e.random ? e.random : 0x9e3779b9, step = e.step;
    memset(&e, 0, sizeof e);
    e.random = random;
    e.step = step;
}

int hear(Ear &e, const Combat &c, Noise *out) {
    if (e.down && c.down <= 0.0f) ear_start(e); // beaten, and the fight began again
    int n = 0;
    auto make = [&](Sound sound, bool mine, const float at[3], float up, float level, float pitch) {
        if (n == NOISES) return;
        const float vary = (float(next(e.random) >> 8) / 8388608.0f - 1.0f) * nature(sound).vary;
        out[n++] = {sound, mine, {at[0], at[1], at[2] + up}, level, pitch * (1.0f + vary)};
    };
    auto step = [&](bool mine, const float at[3], float level, float pitch) {
        e.step = (e.step + 1 + (next(e.random) >> 8) % (STEPS - 1)) % STEPS; // never the same twice
        make(Sound(int(Sound::STEP) + int(e.step)), mine, at, 0.0f, level, pitch);
    };
    const float *me = c.me.feet;

    // Ways walked.
    const float x = me[0] - e.feet[0], y = me[1] - e.feet[1], gone = sqrtf(x * x + y * y);
    if (!e.placed || gone > JUMP || gone < 0.3f) e.walked = 0.6f * STEP_LENGTH; // the first step comes soon
    else if (c.me.grounded) e.walked += gone;
    if (e.walked >= STEP_LENGTH) {
        e.walked = fminf(e.walked - STEP_LENGTH, 0.5f * STEP_LENGTH);
        step(true, me, 1.0f, 1.0f);
    }
    e.placed = true;
    e.feet[0] = me[0], e.feet[1] = me[1];

    if (c.shots > e.shots) make(Sound::SHOT, true, me, 0.0f, 1.0f, 1.0f);
    if (c.reloading > 0.0f && e.reloading <= 0.0f) make(Sound::RELOAD, true, me, 0.0f, 1.0f, 1.0f);
    if (c.wave > e.wave) make(Sound::WAVE, true, me, 0.0f, 1.0f, 1.0f);

    for (int i = 0; i < c.count; i++) {
        const Fighter &f = c.fighters[i];
        auto &was = e.fighters[i];
        const auto up = [](Doing d) { return d == Doing::HUNTING || d == Doing::AIMING; };
        if (up(was.doing)) {
            if (f.doing == Doing::BROKEN) make(Sound::SHATTER, false, f.body.feet, 70.0f, 1.0f, 1.0f);
            else if (f.health < was.health) make(Sound::HIT, false, f.body.feet, 82.0f, 1.0f, 1.0f);
            // A foot comes down where the legs are furthest apart: the sine of the stride at its ends.
            if (up(f.doing) && (fabsf(f.stride) < HALF_PI) != (fabsf(was.stride) < HALF_PI)) step(false, f.body.feet, 2.2f, 0.74f);
        }
        was.doing = f.doing;
        was.health = f.health;
        was.stride = f.stride;
    }

    // A pellet keeps its speed as long as it flies, so another speed means another pellet, even one
    // that has ended already. One that struck the player stays where it was; one that struck a wall moved.
    bool struck = false;
    for (int i = 0; i < PELLETS; i++) {
        const Pellet &p = c.pellets[i];
        auto &was = e.pellets[i];
        const bool fresh = memcmp(p.speed, was.speed, sizeof p.speed) != 0;
        if (fresh) make(Sound::ENEMY_SHOT, false, p.at, 0.0f, 1.0f, 1.0f);
        if ((fresh || was.life > 0.0f) && p.life == 0.0f) {
            const bool player = fresh ? c.since_hurt == 0.0f : memcmp(p.at, was.at, sizeof p.at) == 0;
            if (player) struck = true;
            else make(Sound::PELLET, false, p.at, 0.0f, 1.0f, 1.0f);
        }
        for (int k = 0; k < 3; k++) was.at[k] = p.at[k], was.speed[k] = p.speed[k];
        was.life = p.life;
    }
    const bool down = c.down > 0.0f;
    if (down && !e.down) make(Sound::BEATEN, true, me, 0.0f, 1.0f, 1.0f);
    else if (struck) make(Sound::HURT, true, me, 0.0f, 1.0f, 1.0f);

    e.shots = c.shots;
    e.wave = c.wave;
    e.reloading = c.reloading;
    e.down = down;
    return n;
}

// The listener, ready for many places.
struct Facing {
    const float *at;
    float s, c;
    explicit Facing(const Listener &l) : at(l.at), s(sinf(l.yaw)), c(cosf(l.yaw)) {}
};

// What the distance leaves, 0 to 1.
static float gain_at(const Source &s, float far) {
    if (!(far < s.far)) return 0.0f;
    if (s.curve) {
        const float t = fmaxf(0.0f, far - s.near) / (s.far - s.near) * 4.0f;
        const int i = t < 3.0f ? int(t) : 3;
        return (float(s.curve[i]) + (float(s.curve[i + 1]) - float(s.curve[i])) * (t - float(i))) * (1.0f / 255.0f);
    }
    // Halved with every doubling, and down to nothing at the end.
    return fminf(1.0f, s.near / fmaxf(far, s.near) * (1.0f - far / s.far) * (1.0f / (1.0f - s.near / s.far)));
}

static void hears(const Facing &l, const Source &s, float sides[2]) {
    if (s.mine) {
        sides[0] = sides[1] = 0.70710678f * s.level;
        return;
    }
    const float d[3] = {s.at[0] - l.at[0], s.at[1] - l.at[1], s.at[2] - l.at[2]};
    const float far = sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]), near = 1.0f / fmaxf(far, NEAR);
    // -1 left to 1 right. Close by, it comes from everywhere; behind, it is duller.
    const float side = (d[0] * l.s - d[1] * l.c) * near, ahead = (d[0] * l.c + d[1] * l.s) * near;
    const float gain = s.level * gain_at(s, far) * (1.0f + 0.22f * fminf(ahead, 0.0f));
    const float right = 0.5f + 0.47f * fmaxf(-1.0f, fminf(1.0f, side));
    sides[0] = gain * sqrtf(1.0f - right);
    sides[1] = gain * sqrtf(right);
}
void hears(const Listener &l, const Source &s, float sides[2]) { hears(Facing(l), s, sides); }
void loudness(const Listener &l, const float at[3], float sides[2]) {
    hears(Facing(l), {false, {at[0], at[1], at[2]}, 1.0f, NEAR, FAR, nullptr, 0, 0, 0, 0, 0}, sides);
}

// What would be missed if the voice were taken: loud, important, just begun.
static float worth(const Sounding &p) {
    return (p.sides[0] + p.sides[1]) * p.source.weight * (0.25f + 0.75f * p.left / p.length);
}

void mix_start(Mixer &m) {
    memset(&m, 0, sizeof m);
    for (Later &l : m.later) l.wait = -1.0f;
    m.loud = 1.0f;
}

void mix_silence(Mixer &m, uint32_t keep) {
    m.stop = (1u << VOICES) - 1;
    for (int i = 0; i < SHOTS; i++) {
        if (m.voices[i].left > 0.0f && m.voices[i].source.address < keep) {
            m.stop &= ~(1u << i);
            continue;
        }
        m.voices[i].left = 0.0f;
        m.start &= ~(1u << i);
    }
    for (Later &l : m.later)
        if (l.source.address >= keep) l.wait = -1.0f;
    m.fire = 0.0f;
    m.burning = false;
    m.start &= (1u << SHOTS) - 1;
}

static void begin(Mixer &m, const Facing &l, const Source &s) {
    const float length = s.length + SLACK;
    Sounding fresh{s, length, length, {}};
    hears(l, s, fresh.sides);
    if (fresh.sides[0] + fresh.sides[1] < FAINT) return;
    int same = 0, empty = -1, least = -1, least_same = -1;
    float worth_least = 1e30f, worth_same = 1e30f;
    for (int k = 0; k < SHOTS; k++) {
        const Sounding &p = m.voices[k];
        if (p.left <= 0.0f) {
            empty = k;
            continue;
        }
        const float w = worth(p);
        if (w < worth_least) worth_least = w, least = k;
        if (p.source.kind != s.kind) continue;
        same++;
        if (w < worth_same) worth_same = w, least_same = k;
    }
    const float mine = worth(fresh);
    const int k = same >= SAME ? (worth_same <= mine ? least_same : -1) : empty >= 0 ? empty : worth_least <= mine ? least : -1;
    if (k < 0) {
        m.dropped++;
        return;
    }
    m.voices[k] = fresh;
    m.start |= 1u << k;
}

void mix_step(Mixer &m, const Listener &listener, float dt) {
    const Facing l(listener);
    for (int i = 0; i < SHOTS; i++) {
        Sounding &p = m.voices[i];
        // One that waits for its order has not begun.
        if (p.left > 0.0f && !(m.start >> i & 1)) p.left = fmaxf(0.0f, p.left - dt);
        if (p.left > 0.0f) hears(l, p.source, p.sides);
    }
    for (Later &w : m.later) {
        if (w.wait < 0.0f || (w.wait -= dt) > 0.0f) continue;
        w.wait = -1.0f;
        begin(m, l, w.source);
    }
}

void mix_play(Mixer &m, const Listener &l, const Source &s, float after) {
    if (after <= 0.0f) return begin(m, Facing(l), s);
    for (Later &w : m.later)
        if (w.wait < 0.0f) {
            w = {s, after};
            return;
        }
    m.dropped++;
}

void mix(Mixer &m, const SoundRecord *table, const Noise *noises, int count, const Listener &listener, bool fire, float dt) {
    mix_step(m, listener, dt);
    const Facing l(listener);
    for (int i = 0; i < count; i++) {
        const Noise &n = noises[i];
        const SoundRecord &r = table[int(n.sound)];
        const Nature &how = nature(n.sound);
        const float rate = float(r.rate) * n.pitch;
        begin(m, l, {n.mine, {n.at[0], n.at[1], n.at[2]}, how.level * n.level, NEAR, FAR, nullptr, how.weight, uint32_t(kind(n.sound)), SPU_FIRST + r.offset, rate, float(r.bytes / 16 * 28) / rate});
    }
    // The background comes and goes slowly.
    constexpr uint32_t BOTH = 3u << SHOTS;
    m.fire = fire ? fminf(1.0f, m.fire + FIRE_FADE * dt) : fmaxf(0.0f, m.fire - FIRE_FADE * dt);
    if (fire && !m.burning) m.burning = true, m.start |= BOTH, m.stop &= ~BOTH;
    if (m.burning && m.fire <= 0.0f && !fire) m.burning = false, m.stop |= BOTH, m.start &= ~BOTH;
}

static uint16_t volume(float v) { return uint16_t(fmaxf(0.0f, fminf(1.0f, v)) * float(VOICES_LOUDEST)); }

void mix_order(const Mixer &m, const SoundRecord *table, VoicesSet &out) {
    memset(&out, 0, sizeof out);
    // A voice that begins anew needs no stop, and the two at once could cancel each other.
    out.start = m.start;
    out.stop = m.stop & ~m.start;
    const auto pitch = [](float rate) { return uint16_t(fminf(rate * (float(VOICES_PITCH) / 48000.0f), 16383.0f)); };
    for (int i = 0; i < SHOTS; i++) {
        const Sounding &p = m.voices[i];
        if (p.left <= 0.0f) continue;
        out.voice[i] = {volume(p.sides[0] * m.loud), volume(p.sides[1] * m.loud), pitch(p.source.rate), 0, p.source.address};
    }
    if (!m.burning || !table) return;
    // One recording, a little slower on the right: the two drift apart and the fire becomes wide.
    const uint16_t loud = volume(m.fire * FIRE_LEVEL * m.loud), soft = uint16_t(loud / 4);
    const uint32_t address = SPU_FIRST + table[int(Sound::FIRE)].offset;
    out.voice[SHOTS] = {loud, soft, pitch(float(table[int(Sound::FIRE)].rate)), 0, address};
    out.voice[SHOTS + 1] = {soft, loud, pitch(float(table[int(Sound::FIRE)].rate) * 0.93f), 0, address};
}

void mix_sent(Mixer &m) { m.start = m.stop = 0; }
