#include "music.h"

#include <math.h>

constexpr float STAYS = 6.0f;        // seconds that a layer stays at least; the game's records say so
constexpr float FIGHT_GOES_ON = 3.0f; // after the last blow; the game's setting for it
constexpr float LITTLE = 1.6f, ENOUGH = 3.0f; // seconds that are read: the music goes below the first, and comes back above the second
constexpr float SINKS = 1.0f;        // seconds to nothing when too little is read, or when the place changes
constexpr float SPOKEN = 0.2f, GIVES_WAY = 0.3f, COMES_BACK = 4.0f; // beside a line, and seconds until it is so;
                                                                     // slowly back, or it swells between two lines
constexpr float TRIES = 3.0f;
static_assert(LITTLE - SINKS > STREAM_GUARD, "it is silent before its voice is held");
static_assert(ENOUGH * float(STREAM_RATE) * (16.0f / 28.0f) < float(MUSIC_RING), "it can come back");

static uint32_t below(uint32_t &r, uint32_t most) {
    r ^= r << 13;
    r ^= r >> 17;
    r ^= r << 5;
    return (r >> 8) % most;
}

const char *tunes_check(const Tunes &t, uint32_t bytes, uint32_t from, uint32_t sectors) {
    if (t.spot_count > 0x1000 || t.set_count > 0x1000 || t.tune_count >= NO_TUNE || t.spot_count * sizeof(Spot) + t.set_count * sizeof(TuneSet) + t.tune_count * sizeof(Tune) > bytes) return "sounds: music out of range";
    for (uint32_t i = 0; i < t.spot_count; i++) {
        const Spot &s = t.spots[i];
        for (const float v : s.at) if (!(fabsf(v) < 1e7f)) return "sounds: bad place for music";
        if (!(s.reach >= 0.0f && s.reach < 1e6f && s.inner >= 0.0f && s.inner <= s.middle && s.middle <= 1.0f)) return "sounds: bad place for music";
        if (uint32_t(s.set) + s.sets > t.set_count || uint32_t(s.fight) + s.fights > t.set_count) return "sounds: music out of range";
    }
    for (uint32_t i = 0; i < t.set_count; i++) {
        const TuneSet &s = t.sets[i];
        for (int k = 0; k < 3; k++) if (s.tune[k] >= t.tune_count && (k == 0 || s.tune[k] != NO_TUNE)) return "sounds: music out of range";
        if (s.fights > 1 || s.fade == 0) return "sounds: bad place for music";
    }
    for (uint32_t i = 0; i < t.tune_count; i++)
        if (t.tunes[i].first < from || t.tunes[i].first > sectors || t.tunes[i].sectors == 0 || t.tunes[i].sectors > sectors - t.tunes[i].first) return "sounds: music out of range";
    return nullptr;
}

void music_start(Music &m, uint8_t *stage, uint32_t slots) {
    m = {};
    m.stream.stage = stage, m.stream.piece = MUSIC_PIECE, m.stream.ring = MUSIC_RING, m.stream.slots = slots, m.stream.loops = true;
    m.spot = m.set = m.fight_set = m.tune = m.tune_set = -1;
    m.calm = 1e6f;
    m.random = 0x2545f491;
    m.spoken = 1.0f;
}

void music_after_film(Music &m, Reads &q) {
    const uint32_t random = m.random, starvings = m.starvings, fade_starvings = m.fade_starvings;
    stream_after_film(m.stream, q, READ_MUSIC);
    m.spot = m.set = m.fight_set = m.tune = m.tune_set = -1;
    m.layer = 0;
    m.since = 0.0f, m.calm = 1e6f;
    m.random = random;
    m.level = m.waits = 0.0f, m.spoken = 1.0f;
    m.starved = false;
    m.starvings = starvings, m.fade_starvings = fade_starvings;
}

int music_choose(Music &m, const Tunes &t, const Hears &h, float seconds) {
    m.since += seconds, m.calm += seconds;
    if (h.fight) m.calm = 0.0f;
    if (h.place < 0) return m.tune;
    // The spot that one is deepest in.
    int spot = -1;
    float deep = 2.0f;
    for (uint32_t i = 0; i < t.spot_count; i++) {
        const Spot &s = t.spots[i];
        if (s.place != h.place) continue;
        const float d[3] = {h.at[0] - s.at[0], h.at[1] - s.at[1], h.at[2] - s.at[2]};
        const float far = s.reach > 0.0f ? sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) / s.reach : 1.5f;
        if ((far <= 1.0f || s.reach == 0.0f) && far < deep) spot = int(i), deep = far;
    }
    if (spot != m.spot) {
        m.spot = spot;
        const Spot *s = spot < 0 ? nullptr : t.spots + spot;
        // Another place with the same music goes on with it.
        if (!s || !s->sets) m.set = -1;
        else if (m.set < s->set || m.set >= s->set + s->sets) m.set = s->set + int(below(m.random, s->sets));
        m.fight_set = s && s->fights ? s->fight + int(below(m.random, s->fights)) : -1;
        m.layer = 0;
        m.since = STAYS;
    }
    if (spot < 0) return m.tune_set = -1;
    const bool fight = m.calm < FIGHT_GOES_ON;
    const bool own = m.set >= 0 && t.sets[m.set].fights; // it has a layer for that
    int set = m.set, layer = 0;
    if (fight && !own && m.fight_set >= 0) set = m.fight_set;
    else if (own) layer = fight ? 2 : 0;
    else if (set >= 0) {
        const Spot &s = t.spots[spot];
        layer = s.reach == 0.0f || deep > s.middle ? 0 : deep > s.inner ? 1 : 2;
        if (layer != m.layer && m.since < STAYS) layer = m.layer;
    }
    if (layer != m.layer) m.layer = layer, m.since = 0.0f;
    m.tune_set = set;
    if (set < 0) return -1;
    while (t.sets[set].tune[layer] == NO_TUNE) layer--;
    return t.sets[set].tune[layer];
}

static float towards(float from, float to, float step) { return from < to ? fminf(to, from + step) : fmaxf(to, from - step); }

void music_step(Music &m, const Tunes &t, const Hears &h, int wanted, uint32_t file, float seconds) {
    Stream &s = m.stream;
    if (h.loud <= 0.0f) wanted = -1;
    const float read = s.active && s.known ? float(s.read - s.heard) * 1.75f / float(s.head.rate) : 0.0f;
    if (read < LITTLE && !m.starved) {
        m.starved = true;
        if (m.level > 0.0f) {
            if (h.place >= 0 && wanted == m.tune) m.starvings++;
            else m.fade_starvings++;
        }
    } else if (read > ENOUGH) m.starved = false;
    const bool heard = h.place >= 0 && wanted == m.tune && !m.starved;
    // Half of the time for the one that goes, half for the one that comes.
    const float fade = h.place < 0 || m.starved || m.tune_set < 0 ? SINKS : fmaxf(0.5f, 0.05f * float(t.sets[m.tune_set].fade));
    m.level = towards(m.level, heard ? 1.0f : 0.0f, seconds / fade);
    m.spoken = towards(m.spoken, h.spoken ? SPOKEN : 1.0f, seconds / (h.spoken ? GIVES_WAY : COMES_BACK));
    if (m.level > 0.0f || h.place < 0) return;
    if ((m.waits -= seconds) > 0.0f && wanted == m.tune) return;
    if (wanted == m.tune && (wanted < 0 || s.active)) return;
    // The same music with another number of layers goes on where it was.
    uint32_t from = 0;
    if (wanted >= 0 && m.tune >= 0 && s.known)
        for (uint32_t i = 0; i < t.set_count; i++) {
            const uint16_t *k = t.sets[i].tune;
            const bool has = k[0] == wanted || k[1] == wanted || k[2] == wanted;
            if (has && (k[0] == m.tune || k[1] == m.tune || k[2] == m.tune)) from = s.heard % s.head.bytes / s.ring * s.ring;
        }
    stream_stop(s);
    m.tune = wanted;
    m.starved = true;
    m.waits = TRIES;
    if (wanted >= 0) stream_play(s, uint32_t(wanted), file + t.tunes[wanted].first, t.tunes[wanted].sectors, from);
}

void speech_order(VoicesOrder &o, Stream &s, const float sides[2]) {
    uint32_t to = 0;
    o.bytes = stream_order(s, o.stream[0], o.data, to);
    o.to = STREAM_FIRST + to;
    o.stream[0].left = uint16_t(fminf(1.0f, sides[0]) * float(VOICES_LOUDEST));
    o.stream[0].right = uint16_t(fminf(1.0f, sides[1]) * float(VOICES_LOUDEST));
}

void music_order(VoicesOrder &o, Music &m, float loud) {
    uint32_t to = 0;
    // While nobody hears it, it stands still: what is read is kept for later.
    const uint32_t bytes = stream_order(m.stream, o.stream[1], o.bytes ? nullptr : o.data, to, m.level <= 0.0f);
    if (bytes) o.bytes = bytes, o.to = MUSIC_FIRST + to;
    o.stream[1].left = o.stream[1].right = uint16_t(fminf(1.0f, 0.70710678f * m.level * m.spoken * loud) * float(VOICES_LOUDEST));
}
