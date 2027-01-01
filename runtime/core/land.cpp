#include "land.h"
#include "chain.h"

#include <math.h>
#include <string.h>

constexpr float EDGE = 24.0f;      // this far beyond a border pieces are exchanged, so that nobody makes them flicker
constexpr float AHEAD = 1400.0f;   // borders farther away than this are of no interest yet
constexpr float SHORT = 160.0f;    // squares of which one will only touch a corner are passed over
constexpr float SMOOTH = 0.3f;     // seconds
constexpr float STANDING = 30.0f;  // units a second
constexpr float SURE = 0.35f;      // a wish has to last this long before something else is given up for it
constexpr float INSIDE = 96.0f;     // as far as this in another square there is nothing left to wait for
constexpr float PAUSE = 1.0f;      // before a read that failed is tried again
constexpr float RIM = 48.0f;       // of the solids that nobody walks on: they have to surround the body

static bool finite(float v) { return v - v == 0.0f; }

static PackedHeader packed_head(const LandPiece &p) { return {{'P', 'A', 'C', 'K'}, p.bytes, p.room, p.packed}; }
static uint32_t given_memory(const LandHeader *f) { return ((f->most_memory ? f->most_memory : f->most_bytes) + 2047) & ~2047u; }

uint32_t land_memory(const LandHeader *f) {
    uint64_t need = given_memory(f);
    if (f->across <= 256 && f->down <= 256 && sizeof(LandHeader) + uint64_t(f->across) * f->down * sizeof(LandPiece) <= f->bytes) {
        for (uint32_t i = 0; i < f->across * f->down; i++) {
            const LandPiece &p = land_pieces(f)[i];
            if (p.packed && p.room >= p.packed && p.room - p.packed <= 0xffffffc0u) {
                const uint64_t sectors = (uint64_t(p.packed) + 2047) / 2048 * 2048;
                const uint64_t end = (uint64_t(packed_place(packed_head(p))) + sectors + 2047) / 2048 * 2048;
                if (end > need) need = end;
            }
        }
    }
    return need > 0xffffffffu ? 0xffffffffu : uint32_t(need);
}

Coming coming_start(const LandPiece &p, uint8_t *memory) {
    const PackedHeader h = packed_head(p);
    const uint8_t *const to = memory + (p.packed ? packed_place(h) : 0);
    return {h, to, packed_start(h, to, memory), false};
}

int coming_go(Coming &c, const LandPiece &p, uint32_t read, uint32_t most) {
    if (!p.packed) return read >= p.bytes;
    if (read < sizeof(PackedHeader)) return 0;
    if (!c.looked && memcmp(c.to, &c.head, sizeof c.head)) return -1;
    c.looked = true;
    packed_go(c.z, c.head, read, most);
    return c.z.failed ? -1 : lz4_done(c.z) && read >= p.packed;
}

const char *land_check(const LandHeader *f, uint32_t size) {
    if (size < sizeof(LandHeader) || memcmp(f->magic, "LAND", 4) != 0) return "land: no such file";
    if (f->version != 3) return "land: unknown version";
    if (f->across == 0 || f->down == 0 || f->across > 256 || f->down > 256) return "land: bad size";
    if (f->bytes > size || sizeof(LandHeader) + f->across * f->down * sizeof(LandPiece) > f->bytes) return "land: index out of range";
    bool good = finite(f->low[0]) && finite(f->low[1]) && finite(f->side) && f->side >= 256.0f && finite(f->reach) && f->reach >= 256.0f && fabsf(f->yaw) < 100.0f;
    for (float v : f->start) good = good && finite(v);
    if (!good) return "land: bad numbers";
    constexpr uint32_t WHOLE = 32u << 20;
    if (f->most_bytes > WHOLE || f->most_memory > WHOLE || f->most_batches > WHOLE / 48 || f->most_changes > f->most_batches || f->most_textures > WHOLE / 16) return "land: pieces too large";
    const uint32_t given = given_memory(f);
    for (uint32_t i = 0; i < f->across * f->down; i++) {
        const LandPiece &p = land_pieces(f)[i];
        if (p.bytes > f->most_bytes || p.bytes > given || (p.bytes > 0 && p.bytes < sizeof(RoomHeader))) return "land: bad piece";
        if (p.packed) {
            const PackedHeader h = packed_head(p);
            if (packed_check(h, p.packed) || (uint64_t(packed_place(h)) + p.packed + 2047) / 2048 * 2048 > given) return "land: bad piece";
        }
        for (float v : p.origin) if (!finite(v)) return "land: bad piece";
    }
    if (land_memory(f) > WHOLE) return "land: pieces too large";
    return nullptr;
}

const char *land_piece_check(const LandHeader *f, const RoomHeader *room, uint32_t size) {
    if (const char *problem = room_check(room, size)) return problem;
    const RoomLoad load = room_load(room);
    return load.batches > f->most_batches || load.changes > f->most_changes || room->textures > f->most_textures ? "land: a piece is larger than the index says" : nullptr;
}

static int piece_at(const LandHeader *f, float x, float y) {
    const float cx = floorf((x - f->low[0]) / f->side), cy = floorf((y - f->low[1]) / f->side);
    if (!(cx >= 0.0f && cy >= 0.0f && cx < float(f->across) && cy < float(f->down))) return -1;
    const int i = int(cy) * int(f->across) + int(cx);
    return land_pieces(f)[i].bytes > 0 ? i : -1;
}

int land_square(const LandHeader *f, const float at[3]) { return piece_at(f, at[0], at[1]); }

float land_beyond(const LandHeader *f, int piece, const float at[3]) {
    const int across = int(f->across), square[2] = {piece % across, piece / across};
    float out[2];
    for (int k = 0; k < 2; k++) {
        const float low = f->low[k] + float(square[k]) * f->side;
        out[k] = fmaxf(fmaxf(low - at[k], at[k] - low - f->side), 0.0f);
    }
    return sqrtf(out[0] * out[0] + out[1] * out[1]);
}

int land_home(const LandHeader *f, const float at[3]) {
    int home = land_square(f, at);
    if (home >= 0) return home;
    float least = f->reach;
    for (int i = 0; i < int(f->across * f->down); i++)
        if (const float far = land_beyond(f, i, at); land_pieces(f)[i].bytes > 0 && far <= least) least = far, home = i;
    return home;
}

void land_start(Land &l, const LandHeader *file, int piece, const float feet[3]) {
    l = {};
    l.file = file;
    l.now = piece;
    l.other = l.wish = -1;
    for (int i = 0; i < 3; i++) l.last[i] = feet[i];
}

// The piece that is needed next: the one that one stands in, or the first on the way. -1: none soon.
static int wanted(const Land &l, const float feet[3], float yaw) {
    const int here = land_home(l.file, feet); // beyond the last squares the nearest one: along the border one goes from the ground of one to that of the next
    if (here >= 0 && here != l.now) return here;
    float x = l.way[0], y = l.way[1], speed = sqrtf(x * x + y * y);
    if (speed < STANDING) x = cosf(yaw), y = sinf(yaw), speed = 1.0f;
    x /= speed;
    y /= speed;
    const float step = l.file->side / 64.0f;
    int found = -1;
    float since = 0.0f;
    for (float far = step; far < AHEAD + SHORT; far += step) {
        const int next = piece_at(l.file, feet[0] + x * far, feet[1] + y * far);
        if (next != found) {
            if (far >= AHEAD) break;
            found = next;
            since = far;
        }
        if (found >= 0 && found != l.now && far - since >= SHORT) return found;
    }
    return -1;
}

LandDo land_step(Land &l, const float feet[3], float yaw, float dt) {
    if (dt > 0.0f) {
        const float part = fminf(dt / SMOOTH, 1.0f);
        for (int k = 0; k < 2; k++) l.way[k] += ((feet[k] - l.last[k]) / dt - l.way[k]) * part;
    }
    for (int k = 0; k < 3; k++) l.last[k] = feet[k];
    l.pause = fmaxf(l.pause - dt, 0.0f);

    if (l.beside == Beside::READY && land_home(l.file, feet) == l.other && land_beyond(l.file, l.now, feet) >= EDGE) {
        const int before = l.now;
        l.now = l.other;
        l.other = before;
        return LandDo::EXCHANGE;
    }
    const int wish = wanted(l, feet, yaw);
    l.wished = wish == l.wish ? l.wished + dt : 0.0f;
    l.wish = wish;
    if (wish < 0 || wish == l.other || l.beside == Beside::LEAVING) return LandDo::NOTHING;
    // What is there may still be good, for turning back or because one only looks around.
    const bool late = wish == land_home(l.file, feet) && land_beyond(l.file, l.now, feet) > INSIDE;
    if (l.beside == Beside::EMPTY ? l.pause > 0.0f : l.wished < SURE && !late) return LandDo::NOTHING;
    if (l.beside == Beside::READING) {
        l.beside = Beside::LEAVING;
        l.other = -1;
        return LandDo::LEAVE;
    }
    l.other = wish;
    l.beside = Beside::READING;
    return LandDo::READ;
}

void land_told(Land &l, LandNews news) {
    if (news == LandNews::READ && l.beside == Beside::READING) l.beside = Beside::BUILDING;
    else if (news == LandNews::BUILT && l.beside == Beside::BUILDING) l.beside = Beside::READY;
    else {
        if (l.beside != Beside::LEAVING) l.pause = PAUSE;
        l.beside = Beside::EMPTY;
        l.other = -1;
    }
}

bool land_ground(const Land &l, const float at[3]) { return land_beyond(l.file, l.now, at) <= l.file->reach - RIM; }

bool land_ends(const LandHeader *f, const float at[3]) {
    const int home = land_home(f, at);
    return home < 0 || land_beyond(f, home, at) > f->reach - RIM;
}

float land_sees(const Land &l, const float from[3], const float dir[3], float far) {
    const auto inside = [&](float t) {
        const float at[3] = {from[0] + dir[0] * t, from[1] + dir[1] * t, 0.0f};
        return land_beyond(l.file, l.now, at) <= l.file->reach;
    };
    if (inside(far)) return far;
    float low = 0.0f; // the places that are near enough to a square have no dents, so there is one end
    for (int i = 0; i < 20; i++) {
        const float middle = (low + far) * 0.5f;
        (inside(middle) ? low : far) = middle;
    }
    return low;
}

bool land_keep(const Land &l, float feet[3], const float before[3]) {
    if (land_ground(l, feet) || land_beyond(l.file, l.now, feet) <= land_beyond(l.file, l.now, before)) return false;
    for (int i = 0; i < 3; i++) feet[i] = before[i];
    return true;
}
