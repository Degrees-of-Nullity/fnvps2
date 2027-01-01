// The game's own sounds: which form makes which when, where its recordings lie in the SPU2, and what floors and walls are
// made of. Knows nothing of the console. The file is SOUNDS.DAT version 2, described in format/sounds.md.
#pragma once
#include "hear.h"
#include "music.h"

// What happens. The numbers are in the file; those with a surface or a button have it added.
enum class Cue : uint8_t {
    ASKED,       // a script wants the sound that is the form itself
    OPENS, CLOSES,
    USED,        // something is switched, eaten, taken in
    TAKEN, DROPPED,
    FIRES,       // a shot of the player's; FIRES_THERE: of somebody else
    FIRES_THERE,
    EMPTY,       // a trigger without rounds
    RELOADS, DRAWN, PUT_AWAY,
    IDLES, NOTICES, ATTACKS, HURT, DIES,
    MADE_OF,     // no sound: the surface of what the form is
    BURSTS,      // something that was thrown
    FOOT = 20,   // of a creature: left, right, and those behind
    MENU = 24,   // and a Click
    HITS = 32,   // and what is hit
    STEP = 48,   // of a person's left foot, and on what
    STEP_RIGHT = 64,
    VATS = 80,   // and a VatsClick (23.21)
};
enum Click : uint8_t { CLICK_MOVE, CLICK_CHOOSE, CLICK_BACK, CLICK_TURN, CLICK_BOX, CLICK_BOOK, CLICK_BOOK_SHUT, CLICK_ALL };
enum VatsClick : uint8_t { VATS_ENTER, VATS_MOVE, VATS_QUEUE, VATS_REFUSE, VATS_GO, VATS_EXIT };
constexpr uint32_t BODY = 0xff000000; // a form from here on is whoever has this body in the story
constexpr uint32_t MY_BODY = 0xff00ffff;
constexpr uint32_t SURFACES = 16;

struct BankHeader {
    char magic[4]; // SNDS
    uint32_t version, tones, names, rooms, table; // table: sectors with all of this
    uint16_t spots, sets; // music, behind the parts (core/music.h)
    uint32_t tunes;
};
struct Tone { // how a sound is to be heard
    uint16_t near, far;  // units
    uint8_t curve[5];    // how loud at five places from near to far
    uint8_t weight, flags, zero;
    uint16_t level, pitch; // 0x4000 and 0x1000: as recorded
};
enum : uint8_t { TONE_FLAT = 1, TONE_VARIES = 2, TONE_LOOPS = 4 }; // FLAT: the same everywhere; LOOPS: its recording goes round and round
struct BankName {    // sorted by form and cue
    uint32_t form;
    uint8_t cue, chance; // percent
    uint16_t tone;       // of MADE_OF: a surface
    uint16_t after, zero; // thousandths of a second
};
struct BankPart {        // for everywhere, then for each room
    uint32_t first, data; // sectors: from the start of the file, and from there to the data
    uint32_t takes, map, bytes; // recordings; bytes of the map; bytes of data
    uint32_t sources, zero[2];  // what is heard by itself, behind the map
};
struct BankTake { // a recording, sorted by tone
    uint32_t tone, rate, offset, bytes;
};
struct BankMap { // what a place is made of
    float origin[3], ground[2];
    uint32_t cubes, wide, high, usual; // usual: the surface of what no cube tells
    float cube;                        // units along an edge
    uint32_t zero[2];
    // then a word for each cube, sorted: x << 22 | y << 12 | z << 5 | floor << 4 | surface; and 4 bits for each square of ground
};
struct BankSource { // something that is heard by itself where it stands
    float at[3];
    uint16_t tone;
    uint8_t chance, flags; // percent in each second; 0: a loop
    uint32_t form;         // in the story, which may take it away; 0: it is always there
};
enum : uint8_t { SOURCE_BED = 1, SOURCE_AROUND = 2 }; // BED: a loop that is in all the air; AROUND: somewhere about the listener, one of these now and then
static_assert(sizeof(BankSource) == 20);
static_assert(sizeof(BankHeader) == 32 && sizeof(Tone) == 16 && sizeof(BankName) == 12 && sizeof(BankPart) == 32 && sizeof(BankTake) == 16 && sizeof(BankMap) == 48);
constexpr uint32_t BANK_SECTOR = 2048, BANK_TONES = 1024;

// Something that is heard. Without `at` it is the listener's own.
struct Happening {
    uint8_t cue;
    bool mine;
    uint32_t what, on;   // the form that makes it; of HITS: what is hit, 0 the room
    float at[3], normal[3]; // normal: of what is hit
};

struct Bank {
    const BankHeader *file; // null: none
    Tunes music;
    const Tone *tones;
    const BankName *names;
    const BankPart *parts;
    const BankTake *takes[2]; // those for everywhere, and those of the room
    uint32_t count[2], from[2]; // from: bytes in the SPU2
    const BankMap *map;
    const BankSource *sources; // of the room
    uint32_t source_count;
    uint32_t random;
    uint8_t last[BANK_TONES]; // which recording was heard last
};

// Null when it can be used. `bytes`: those of the table, which must stay where they are. `size`: of the whole file.
const char *bank_open(Bank &, const void *file, uint32_t bytes, uint32_t size);
// The recordings of a part, which must stay too: `head` is what lies before its data.
const char *bank_take(Bank &, uint32_t part, const void *head);
// The room's recordings are not in the SPU2 any more.
void bank_leave(Bank &);
// Some of the data of a part, before it goes to the SPU2: whether every recording ends where it says. `from`: a multiple of 16.
const char *bank_blocks(const Bank &, const BankTake *, uint32_t takes, uint32_t from, const uint8_t *data, uint32_t bytes);
// What a point on a floor or a wall is made of.
uint32_t bank_surface(const Bank &, const float at[3], const float normal[3]);
// Its loudness, as `Source::level`.
float bank_level(const Tone &);
// The recording of a tone, another one than last time if there is one, and how it is to be heard. False: there is none.
bool bank_source(Bank &, uint32_t tone, Source &);
// Gives voices to what happens. False: nothing in the file is meant for it.
bool bank_play(Bank &, Mixer &, const Listener &, const Happening &);
// What it is among the sounds of version 1, which know no forms. `step`: the last one's, never the same twice. False: none.
bool noise_of(const Happening &, uint32_t &step, Noise &);
