#include "bank.h"

#include <math.h>
#include <string.h>

constexpr float LOUD = 0.6f;       // of what the game's records say: several at once must have room
constexpr float VARIES = 0.05f;
static_assert(SPU_FIRST + SPU_MOST <= STREAM_FIRST);

static uint32_t next(uint32_t &r) {
    r ^= r << 13;
    r ^= r >> 17;
    r ^= r << 5;
    return r;
}
static uint32_t below(uint32_t &r, uint32_t most) { return (next(r) >> 8) % most; }

const char *bank_open(Bank &b, const void *file, uint32_t bytes, uint32_t size) {
    b = {};
    const auto *f = static_cast<const BankHeader *>(file);
    if (bytes < sizeof *f || memcmp(f->magic, "SNDS", 4) != 0 || f->version != 2) return "sounds: not a version 2 file";
    if (f->tones > BANK_TONES || f->names > 0x10000 || f->rooms > 0x1000 || f->table > bytes / BANK_SECTOR || bytes > size) return "sounds: table out of range";
    const uint32_t needs = uint32_t(sizeof *f + f->tones * sizeof(Tone) + f->names * sizeof(BankName) + (f->rooms + 1) * sizeof(BankPart));
    if (needs > f->table * BANK_SECTOR || needs > bytes) return "sounds: table out of range";
    const auto *tones = reinterpret_cast<const Tone *>(f + 1);
    const auto *names = reinterpret_cast<const BankName *>(tones + f->tones);
    const auto *parts = reinterpret_cast<const BankPart *>(names + f->names);
    for (uint32_t i = 0; i < f->tones; i++)
        if (tones[i].near >= tones[i].far || tones[i].weight == 0 || tones[i].pitch < 0x400 || tones[i].pitch > 0x4000 || tones[i].flags > 7) return "sounds: bad tone";
    for (uint32_t i = 0; i < f->names; i++) {
        const BankName &n = names[i];
        if (n.tone >= (n.cue == uint8_t(Cue::MADE_OF) ? SURFACES : f->tones)) return "sounds: name of no sound";
        if (n.cue != uint8_t(Cue::MADE_OF) && tones[n.tone].flags & TONE_LOOPS) return "sounds: a loop would never end";
        if (i && (names[i - 1].form > n.form || (names[i - 1].form == n.form && names[i - 1].cue > n.cue))) return "sounds: names out of order";
    }
    const uint32_t sectors = size / BANK_SECTOR;
    for (uint32_t i = 0; i <= f->rooms; i++) {
        const BankPart &p = parts[i];
        if (p.first < f->table || p.first > sectors || p.data > sectors - p.first || p.bytes % 64 != 0 || p.takes > 0x1000 || p.map > p.data * BANK_SECTOR || p.takes * sizeof(BankTake) > p.data * BANK_SECTOR - p.map ||
            p.map % 4 != 0 || p.sources > 0x1000 || p.sources * sizeof(BankSource) > p.data * BANK_SECTOR - p.map - p.takes * sizeof(BankTake) || (i == 0 && p.sources))
            return "sounds: bank out of range";
        if (p.bytes > (sectors - p.first - p.data) * BANK_SECTOR) return "sounds: bank out of range";
        if (p.bytes > SPU_MOST - (i ? parts[0].bytes : 0)) return "sounds: too much for the SPU2";
    }
    const auto *spots = reinterpret_cast<const Spot *>(parts + f->rooms + 1);
    const auto *sets = reinterpret_cast<const TuneSet *>(spots + f->spots);
    b.music = {spots, sets, reinterpret_cast<const Tune *>(sets + f->sets), f->spots, f->sets, f->tunes};
    if (const char *problem = tunes_check(b.music, f->table * BANK_SECTOR - needs, f->table, sectors)) return problem;
    b.file = f, b.tones = tones, b.names = names, b.parts = parts;
    b.random = 0x1f123bb5;
    b.from[0] = SPU_FIRST, b.from[1] = SPU_FIRST + parts[0].bytes;
    return nullptr;
}

const char *bank_take(Bank &b, uint32_t part, const void *head) {
    if (!b.file || part > b.file->rooms) return "sounds: no such bank";
    const BankPart &p = b.parts[part];
    const auto *t = static_cast<const BankTake *>(head);
    for (uint32_t i = 0; i < p.takes; i++) {
        if (t[i].tone >= b.file->tones || (i && t[i - 1].tone > t[i].tone)) return "sounds: recordings out of order";
        if (t[i].rate < 4000 || t[i].rate > 48000) return "sounds: bad rate";
        if (t[i].offset % 16 != 0 || t[i].bytes % 16 != 0 || t[i].bytes == 0 || t[i].offset > p.bytes || t[i].bytes > p.bytes - t[i].offset) return "sounds: recording out of range";
    }
    const auto *map = p.map ? reinterpret_cast<const BankMap *>(t + p.takes) : nullptr;
    if (map) {
        if (p.map < sizeof *map || map->cubes > (p.map - sizeof *map) / 4 || map->wide > 0x1000 || map->high > 0x1000 || (map->wide * map->high + 1) / 2 > p.map - sizeof *map - 4 * map->cubes ||
            map->usual >= SURFACES || !(map->cube >= 1.0f && map->cube < 1e6f))
            return "sounds: map out of range";
    }
    const auto *s = reinterpret_cast<const BankSource *>(reinterpret_cast<const uint8_t *>(t + p.takes) + p.map);
    for (uint32_t i = 0; i < p.sources; i++) {
        if (s[i].tone >= b.file->tones || s[i].chance > 100 || s[i].flags > SOURCE_AROUND) return "sounds: bad source";
        if ((s[i].chance == 0) != ((b.tones[s[i].tone].flags & TONE_LOOPS) != 0)) return "sounds: a source is a loop or it is not";
        for (const float v : s[i].at) if (!(fabsf(v) < 1e7f)) return "sounds: bad source";
    }
    b.takes[part != 0] = t, b.count[part != 0] = p.takes;
    if (part) b.map = map, b.sources = s, b.source_count = p.sources;
    return nullptr;
}

void bank_leave(Bank &b) {
    b.takes[1] = nullptr, b.count[1] = 0;
    b.map = nullptr;
    b.sources = nullptr, b.source_count = 0;
}

const char *bank_blocks(const Bank &bank, const BankTake *t, uint32_t takes, uint32_t from, const uint8_t *data, uint32_t bytes) {
    for (uint32_t i = 0; i < takes; i++) {
        const bool loops = bank.tones[t[i].tone].flags & TONE_LOOPS;
        const uint32_t end = t[i].offset + t[i].bytes, first = t[i].offset > from ? t[i].offset : from, last = end < from + bytes ? end : from + bytes;
        for (uint32_t at = first; at < last; at += 16) {
            const uint8_t *b = data + (at - from);
            const uint32_t begins = at == t[i].offset, ends = at + 16 == end;
            // A loop comes back to its first block, before which there is something else then: that block must not look back.
            if ((b[0] & 15) > 12 || b[0] >> 4 > 4 || b[1] != (loops ? 2u | begins << 2 | ends : ends) || (loops && begins && b[0] >> 4 != 0)) return "sounds: bad block";
        }
    }
    return nullptr;
}

// The first name of a form for a cue, and how many there are.
static uint32_t find(const Bank &b, uint32_t form, uint32_t cue, const BankName *&first) {
    uint32_t low = 0, high = b.file->names;
    const auto before = [&](const BankName &n) { return n.form < form || (n.form == form && n.cue < cue); };
    while (low < high) {
        const uint32_t middle = (low + high) / 2;
        if (before(b.names[middle])) low = middle + 1;
        else high = middle;
    }
    first = b.names + low;
    uint32_t count = 0;
    while (low + count < b.file->names && first[count].form == form && first[count].cue == cue) count++;
    return count;
}

// A surface, or SURFACES when the map has nothing there.
static uint32_t cube_at(const BankMap &m, const float at[3], bool floor) {
    static constexpr float MOST[3] = {1024.0f, 1024.0f, 128.0f};
    uint32_t c[3];
    for (int i = 0; i < 3; i++) {
        const float v = (at[i] - m.origin[i]) / m.cube;
        if (!(v >= 0.0f && v < MOST[i])) return SURFACES;
        c[i] = uint32_t(v);
    }
    const uint32_t key = c[0] << 18 | c[1] << 8 | c[2] << 1 | uint32_t(floor);
    const auto *cubes = reinterpret_cast<const uint32_t *>(&m + 1);
    uint32_t low = 0, high = m.cubes;
    while (low < high) {
        const uint32_t middle = (low + high) / 2;
        if (cubes[middle] >> 4 < key) low = middle + 1;
        else high = middle;
    }
    return low < m.cubes && cubes[low] >> 4 == key ? cubes[low] & 15 : SURFACES;
}

uint32_t bank_surface(const Bank &b, const float at[3], const float normal[3]) {
    if (!b.map) return 0;
    const BankMap &m = *b.map;
    const bool floor = normal[2] > 0.6f;
    // Where a surface lies between two cubes, it is in either.
    static constexpr float NEAR_BY[] = {0.0f, -8.0f, 8.0f};
    for (const float off : NEAR_BY) {
        const float p[3] = {at[0] + normal[0] * off, at[1] + normal[1] * off, at[2] + normal[2] * off};
        const uint32_t s = cube_at(m, p, floor);
        if (s < SURFACES) return s;
    }
    if (!floor || !m.wide) return m.usual;
    const float x = (at[0] - m.ground[0]) / 128.0f, y = (at[1] - m.ground[1]) / 128.0f;
    if (!(x >= 0.0f && y >= 0.0f && x < float(m.wide) && y < float(m.high))) return m.usual;
    const uint32_t square = uint32_t(y) * m.wide + uint32_t(x);
    const auto *squares = reinterpret_cast<const uint8_t *>(reinterpret_cast<const uint32_t *>(&m + 1) + m.cubes);
    return squares[square / 2] >> (square % 2 * 4) & 15;
}

float bank_level(const Tone &t) { return LOUD * float(t.level) / 16384.0f; }

bool bank_source(Bank &b, uint32_t of, Source &s) {
    for (int part = 0; part < 2; part++) {
        const BankTake *all = b.takes[part];
        uint32_t low = 0, high = b.count[part];
        while (low < high) {
            const uint32_t middle = (low + high) / 2;
            if (all[middle].tone < of) low = middle + 1;
            else high = middle;
        }
        uint32_t count = 0;
        while (low + count < b.count[part] && all[low + count].tone == of) count++;
        if (count == 0) continue;
        // Never the same twice, when there is another.
        uint32_t which = below(b.random, count);
        if (count > 1 && which == b.last[of]) which = (which + 1) % count;
        b.last[of] = uint8_t(which);
        const BankTake &t = all[low + which];
        const Tone &tone = b.tones[of];
        const float vary = tone.flags & TONE_VARIES ? 1.0f + VARIES * (float(next(b.random) >> 8) / 8388608.0f - 1.0f) : 1.0f;
        s = {};
        s.mine = tone.flags & TONE_FLAT;
        s.level = bank_level(tone);
        s.near = tone.near, s.far = tone.far;
        s.curve = tone.curve;
        s.weight = float(tone.weight) / 16.0f;
        s.kind = 256 + of;
        s.address = b.from[part] + t.offset;
        const float rate = float(t.rate) * float(tone.pitch) / 4096.0f * vary;
        s.rate = rate < 190000.0f ? rate : 190000.0f;
        s.length = float(t.bytes / 16 * 28) / s.rate;
        return true;
    }
    return false;
}

static void play(Bank &b, Mixer &m, const Listener &l, const Happening &h, const BankName &n) {
    Source s;
    if (!bank_source(b, n.tone, s)) return;
    s.mine |= h.mine;
    memcpy(s.at, h.at, sizeof s.at);
    mix_play(m, l, s, float(n.after) / 1000.0f);
}

bool bank_play(Bank &b, Mixer &m, const Listener &l, const Happening &h) {
    if (!b.file) return false;
    uint32_t cue = h.cue, form = h.what;
    const BankName *n;
    if (cue == uint32_t(Cue::HITS)) {
        if (h.on == 0) cue += bank_surface(b, h.at, h.normal);
        else if (find(b, h.on, uint32_t(Cue::MADE_OF), n)) cue += n->tone;
        else cue += b.map ? b.map->usual : 0;
    } else if (cue == uint32_t(Cue::STEP) || cue == uint32_t(Cue::STEP_RIGHT)) {
        static constexpr float UP[3] = {0, 0, 1};
        cue += bank_surface(b, h.at, UP);
        form = 0;
    }
    const uint32_t count = find(b, form, cue, n);
    if (count == 0) return false;
    // These have their parts one after another; of others one is chosen.
    if (cue == uint32_t(Cue::OPENS) || cue == uint32_t(Cue::CLOSES) || cue == uint32_t(Cue::RELOADS)) {
        for (uint32_t i = 0; i < count; i++) play(b, m, l, h, n[i]);
        return true;
    }
    const BankName &one = n[below(b.random, count)];
    if (below(b.random, 100) < one.chance) play(b, m, l, h, one);
    return true;
}

bool noise_of(const Happening &h, uint32_t &step, Noise &out) {
    out = {Sound::SHOT, h.mine, {h.at[0], h.at[1], h.at[2]}, 1.0f, 1.0f};
    switch (Cue(h.cue)) {
    case Cue::FIRES: return true;
    case Cue::FIRES_THERE: out.sound = Sound::ENEMY_SHOT; return true;
    case Cue::RELOADS: out.sound = Sound::RELOAD; return true;
    case Cue::BURSTS: out.sound = Sound::SHATTER; return true;
    case Cue::HITS: out.sound = h.mine ? Sound::HURT : h.on >= BODY ? Sound::HIT : Sound::PELLET; return true;
    case Cue::STEP:
    case Cue::STEP_RIGHT:
        step = (step + 1 + (uint32_t(h.at[0]) & 1)) % STEPS;
        out.sound = Sound(uint32_t(Sound::STEP) + step), out.level = 0.5f;
        return h.mine;
    default: return false;
    }
}
