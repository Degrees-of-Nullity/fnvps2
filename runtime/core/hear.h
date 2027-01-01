// What the fight sounds like. `hear` compares the fight with the frame before and names what was to
// be heard; `mix` gives those sounds voices and works out how loud each voice is on either side.
// Knows nothing of the console. The file is described in format/sounds.md.
#pragma once
#include "combat.h"
#include "voices.h"

// The order in the file. A step has STEPS variants.
enum class Sound : uint8_t { SHOT, RELOAD, HIT, SHATTER, ENEMY_SHOT, PELLET, HURT, WAVE, BEATEN, STEP, FIRE = STEP + 4 };
constexpr int STEPS = 4, SOUNDS = 14;

struct SoundHeader {
    char magic[4]; // SNDS
    uint32_t version, sounds, data_offset, data_bytes, zero[3];
};
struct SoundRecord {
    uint32_t offset, bytes; // from the start of the data
    uint32_t rate, loops;   // samples a second; 1: without end
};
static_assert(sizeof(SoundHeader) == 32 && sizeof(SoundRecord) == 16);
// Null when the file can be played. A file that passes cannot make the SPU2 read past a sound.
const char *sounds_check(const SoundHeader *file, uint32_t size);
inline const SoundRecord *sounds_table(const SoundHeader *file) { return reinterpret_cast<const SoundRecord *>(file + 1); }

struct Noise {
    Sound sound;
    bool mine;           // made by the listener: the same on both sides, `at` does not count
    float at[3];
    float level, pitch;  // 1: as recorded
};

// What is remembered of the frame before.
struct Ear {
    bool placed, down;
    int shots, wave;
    float reloading, feet[2], walked;
    uint32_t step, random;
    struct { Doing doing; float health, stride; } fighters[FIGHTERS];
    struct { float at[3], speed[3], life; } pellets[PELLETS];
};
// Every pellet can be fired and end in one frame, every figure be hit and take a step.
constexpr int NOISES = 2 * PELLETS + 2 * FIGHTERS + 6;

// Before the first frame, and after the room changed.
void ear_start(Ear &ear);
// Once after every combat_step. Returns how many it wrote.
int hear(Ear &ear, const Combat &c, Noise out[NOISES]);

struct Listener {
    float at[3], yaw;
};
struct Source;
// How loud something is on the left and on the right.
void hears(const Listener &l, const Source &s, float sides[2]);
// How loud a place is on the left and on the right, 0 to 1. The squares of the two add up to the
// square of what the distance leaves.
void loudness(const Listener &l, const float at[3], float sides[2]);

// A recording in the SPU2, and how it is to be heard.
struct Source {
    bool mine;            // as in Noise
    float at[3];
    float level;          // 1: as recorded
    float near, far;      // full loudness up to near, nothing from far
    const uint8_t *curve; // how loud at five places between them, 255 full; null: halved with every doubling
    float weight;         // how much it matters when voices run out
    uint32_t kind;        // only a few of a kind are heard at once
    uint32_t address;
    float rate, length;   // samples a second; seconds
};
struct Sounding {
    Source source;
    float left, length; // seconds; left 0: the voice is free
    float sides[2];     // how loud it is now
};
struct Later { // begins when the time has come
    Source source;
    float wait;         // seconds; below 0: nothing
};
constexpr int LATER = 12;
struct Mixer {
    Sounding voices[SHOTS];
    Later later[LATER];
    float fire;         // the background, 0 to 1
    bool burning;
    uint32_t start, stop, dropped;
    float loud;         // what the player chose; 1: as it is
};
void mix_start(Mixer &m);
// Ends everything at once: for a room change. What lies before `keep` in the SPU2 goes on to its end.
void mix_silence(Mixer &m, uint32_t keep = 0);
// Time passes: what was there before goes on, before new sounds come.
void mix_step(Mixer &m, const Listener &l, float dt);
// A voice for this, now or after some seconds, when nothing that matters more has them all.
void mix_play(Mixer &m, const Listener &l, const Source &s, float after = 0.0f);
// For the demo's sounds: one step with all of these, and the background.
void mix(Mixer &m, const SoundRecord *table, const Noise *noises, int count, const Listener &l, bool fire, float dt);
// Every voice as it should be. Voices that begin stay marked until mix_sent, so nothing is lost
// when an order could not be sent.
void mix_order(const Mixer &m, const SoundRecord *table, VoicesSet &out);
void mix_sent(Mixer &m);
