#include "around.h"

#include <math.h>
#include <string.h>

constexpr float LOOK = 0.25f, ROLL = 1.0f, MORE = 10.0f; // seconds
constexpr float EASE = 6.0f;       // how fast a voice comes to what it should be: to a third in a sixth of a second
constexpr float CALM = 0.5f;       // while somebody speaks
constexpr float SILENT = 0.0003f;  // of full scale: such a voice can be stopped, and none is begun for less
constexpr float STAYS = 1.3f;      // so much louder another must be to take a voice
constexpr float SOFT = 0.25f;      // of the air's voice for one side, on the other
constexpr uint32_t KIND = 128;     // of all that is heard now and then: few at once
constexpr int NEAR_BY = 24;        // tones of loops within hearing

static float some(uint32_t &r) {
    r ^= r << 13;
    r ^= r >> 17;
    r ^= r << 5;
    return float(r >> 8) / 16777216.0f;
}
static float sum(const float s[2]) { return s[0] + s[1]; }

void around_start(Around &a) {
    const uint32_t random = a.random ? a.random : 0x3c6ef372;
    a = {};
    a.random = random;
    a.calm = 1.0f;
    a.roll = ROLL, a.more = MORE * 0.5f;
}

static void begin(Around &a, int i, const BankSource &of, Bank &b) {
    Going &g = a.going[i];
    g = {};
    if (!bank_source(b, of.tone, g.source)) return;
    memcpy(g.source.at, of.at, sizeof of.at);
    g.of = &of;
    a.start |= 1u << (SHOTS + i);
    a.stop &= ~(1u << (SHOTS + i));
}

// How the source is heard, within its reach even if it is as loud everywhere there. Only its place and its tone are needed for that, not which recording it is.
static float loud(const Bank &b, const BankSource &of, const Listener &l, float sides[2]) {
    const Tone &t = b.tones[of.tone];
    Source s{};
    memcpy(s.at, of.at, sizeof s.at);
    s.level = bank_level(t);
    s.near = t.near, s.far = t.far, s.curve = t.curve;
    hears(l, s, sides);
    return sum(sides);
}

// One voice for a tone, at the loudest that has it: ten lamps with the same hum are one hum.
static void look(Around &a, Bank &b, const Listener &l, const There &there) {
    struct { const BankSource *of; float loud; } best[NEAR_BY];
    int count = 0;
    for (uint32_t i = 0; i < b.source_count; i++) {
        const BankSource &s = b.sources[i];
        if (s.chance || (there.is && s.form && !there.is(there.who, s.form))) continue;
        if (s.flags & SOURCE_BED) {
            if (!a.going[0].of) {
                begin(a, 0, s, b);
                a.wait = 0.5f * a.going[0].source.length;
            }
            continue;
        }
        float sides[2], is = loud(b, s, l, sides);
        for (int k = BEDS; k < GOING; k++) // what is heard already stays so for a little longer
            if (a.going[k].of && a.going[k].of->tone == s.tone) is *= STAYS;
        if (is < SILENT) continue;
        int k = 0;
        while (k < count && best[k].of->tone != s.tone) k++;
        if (k == NEAR_BY) continue;
        if (k == count) best[count++] = {&s, 0.0f};
        if (is > best[k].loud) best[k] = {&s, is};
    }
    const BankSource *chosen[LOOPS] = {};
    for (const BankSource *&c : chosen) {
        int most = -1;
        for (int k = 0; k < count; k++)
            if (best[k].of && (most < 0 || best[k].loud > best[most].loud)) most = k;
        if (most < 0) break;
        c = best[most].of;
        best[most].of = nullptr;
    }
    for (int k = BEDS; k < GOING; k++) {
        Going &g = a.going[k];
        const BankSource *next = nullptr;
        for (const BankSource *&c : chosen)
            if (g.of && c && c->tone == g.of->tone) next = c, c = nullptr;
        if (next) g.of = next, memcpy(g.source.at, next->at, sizeof next->at), g.source.level = bank_level(b.tones[next->tone]);
        else g.source.level = 0.0f; // fades, and then the voice is free
    }
    for (const BankSource *c : chosen)
        for (int k = BEDS; c && k < GOING; k++)
            if (!a.going[k].of) begin(a, k, *c, b), c = nullptr;
}

// What is not a loop: each has its chance every second while it is within hearing.
static void roll(Around &a, Bank &b, Mixer &m, const Listener &l, const There &there) {
    for (uint32_t i = 0; i < b.source_count; i++) {
        const BankSource &s = b.sources[i];
        if (s.chance == 0 || s.flags & SOURCE_AROUND) continue;
        float sides[2];
        if (loud(b, s, l, sides) < SILENT || some(a.random) * 100.0f >= float(s.chance) || (there.is && s.form && !there.is(there.who, s.form))) continue;
        Source one;
        if (!bank_source(b, s.tone, one)) continue;
        memcpy(one.at, s.at, sizeof one.at);
        one.kind = KIND;
        mix_play(m, l, one);
    }
}

// The first that has luck, from anywhere in the list on.
static void far_off(Around &a, Bank &b, Mixer &m, const Listener &l) {
    const uint32_t from = b.source_count ? uint32_t(some(a.random) * float(b.source_count)) : 0;
    for (uint32_t i = 0; i < b.source_count; i++) {
        const BankSource &s = b.sources[(from + i) % b.source_count];
        Source one;
        if (!(s.flags & SOURCE_AROUND) || some(a.random) * 100.0f >= float(s.chance) || !bank_source(b, s.tone, one)) continue;
        const float way = 6.2831853f * some(a.random), far = one.near + (fmaxf(0.5f * one.far, one.near) - one.near) * some(a.random);
        one.at[0] = l.at[0] + far * cosf(way), one.at[1] = l.at[1] + far * sinf(way), one.at[2] = l.at[2];
        one.kind = KIND;
        return mix_play(m, l, one);
    }
}

void around_step(Around &a, Bank &b, Mixer &m, const Listener &l, float dt, bool spoken, const There &there) {
    const float ease = fminf(1.0f, EASE * dt);
    a.calm += ((spoken ? CALM : 1.0f) - a.calm) * ease;
    if ((a.look -= dt) <= 0.0f) a.look = LOOK, look(a, b, l, there);
    if ((a.roll -= dt) <= 0.0f) a.roll = ROLL, roll(a, b, m, l, there);
    if ((a.more -= dt) <= 0.0f) a.more = MORE, far_off(a, b, m, l);
    if (a.going[0].of && !a.going[1].of && (a.wait -= dt) <= 0.0f) begin(a, 1, *a.going[0].of, b);
    for (int i = 0; i < GOING; i++) {
        Going &g = a.going[i];
        if (!g.of) continue;
        if (i < BEDS) {
            g.aim[i] = 0.70710678f * g.source.level;
            g.aim[1 - i] = SOFT * g.aim[i];
        } else hears(l, g.source, g.aim);
        if (a.start >> (SHOTS + i) & 1) continue; // not before its order has gone out
        for (int k = 0; k < 2; k++) g.sides[k] += (g.aim[k] - g.sides[k]) * ease;
        if (sum(g.aim) <= 0.0f && sum(g.sides) < SILENT) {
            g = {};
            a.stop |= 1u << (SHOTS + i);
        }
    }
}

void around_order(const Around &a, const Mixer &m, VoicesSet &out) {
    out.start |= a.start;
    out.stop = (out.stop | a.stop) & ~out.start;
    for (int i = 0; i < GOING; i++) {
        const Going &g = a.going[i];
        if (!g.of) continue;
        const auto part = [&](float v) { return uint16_t(fminf(1.0f, v * a.calm * m.loud) * float(VOICES_LOUDEST)); };
        out.voice[SHOTS + i] = {part(g.sides[0]), part(g.sides[1]), uint16_t(fminf(g.source.rate * (float(VOICES_PITCH) / 48000.0f), 16383.0f)), 0, g.source.address};
    }
}

void around_sent(Around &a) { a.start = a.stop = 0; }
