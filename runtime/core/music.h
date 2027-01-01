// Music: which piece belongs to where the player is, and how one gives way to the next. The file's part of it is described in
// format/sounds.md. The pieces lie on the disc and are read behind everything else (core/reads.h); when they come too late, or
// another one is wanted, the music goes down to nothing first. So it never stops at once. Knows nothing of the console.
#pragma once
#include "stream.h"

struct Spot { // where there is music: around a point, or in the whole of a place
    float at[3], reach; // reach 0: the whole place, where no other spot reaches
    float middle, inner; // how near, as a part of `reach`, the second and the third layer begin
    uint16_t place, zero, sets, set, fights, fight; // how many sets, and the first; the same for when there is a fight
};
constexpr uint16_t NO_TUNE = 0xffff;
struct TuneSet {
    uint16_t tune[3]; // the same music with one, two and three of its layers, equally long. NO_TUNE: as the one before
    uint8_t fade;     // tenths of a second from one to the next
    uint8_t fights;   // 1: the third is for a fight, and the second is not used
};
struct Tune { uint32_t first, sectors; }; // of the file; a clip as in format/speech.md
static_assert(sizeof(Spot) == 36 && sizeof(TuneSet) == 8 && sizeof(Tune) == 8);

struct Tunes { // in the file's table
    const Spot *spots;
    const TuneSet *sets;
    const Tune *tunes;
    uint32_t spot_count, set_count, tune_count;
};
// Null when they can be used. `bytes`: from `spots` to the end of the table; `from`, `sectors`: of the file, where tunes may lie.
const char *tunes_check(const Tunes &, uint32_t bytes, uint32_t from, uint32_t sectors);

struct Hears { // of the game
    int place;      // below 0: it is being changed
    float at[3];
    bool fight, spoken;
    float loud;     // 1: as it was made
};
struct Music {
    Stream stream;
    // What belongs here.
    int spot, set, fight_set, layer; // -1: none
    float since, calm;               // seconds since the layer changed, and since the last fight
    uint32_t random;
    // What is heard.
    int tune, tune_set;              // -1: none
    float level, spoken;             // 0 to 1; less than 1 while somebody speaks
    float waits;                     // seconds until a tune that could not be read is tried again
    bool starved;                    // too little of it has been read
    uint32_t starvings;
    uint32_t fade_starvings;         // dropped below LITTLE while fading out for a door or tune switch
};

void music_start(Music &, uint8_t *stage, uint32_t slots = 1); // slots * MUSIC_STAGE bytes at a multiple of 64
// Resets playback state after the opening film has reused the SPU2 stream rings.
void music_after_film(Music &, Reads &);
// Chooses. Once a picture. The tune, or -1.
int music_choose(Music &, const Tunes &, const Hears &, float seconds);
// Goes on towards that. Before every order; `file`: the sector where the file begins.
void music_step(Music &, const Tunes &, const Hears &, int wanted, uint32_t file, float seconds);
// What goes to the driver, after stream_turn: first speech, on both sides as loud as `sides` say, then music. An order brings data for
// one of them; music takes what speech has left.
void speech_order(VoicesOrder &, Stream &, const float sides[2]);
void music_order(VoicesOrder &, Music &, float loud);
