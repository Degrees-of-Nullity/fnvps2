// What is written anew for each picture exists twice and is taken in turn: the graphics chip may still draw from the one while the other
// is written. And when that is worth it. What must hold is in docs/invariants.md, 17.
#pragma once
#include "chain.h"

struct Turns {
    struct Turn {
        uint32_t *chain;
        uint32_t *packets[MAX_ACTORS]; // where the corners of an actor are, with room for the largest of the bodies
        uint32_t *sever_moving;        // double-buffered moving packets for Scene::sever (law 21.34)
        Cast cast[MAX_ACTORS];
    } turn[2];
    uint32_t next;                  // the one that is written next
    const Body *wears[MAX_ACTORS];  // what each of the stage's cast is drawn as from now on
};

// Sets both up for a stage whose bodies are made, in what `take` gives: memory on 16 bytes, or null. False when there is not enough.
// Everybody wears one of the bodies. `most` is as for chain_words. `mine_last`: so many bodies at the end are only ever worn by the last of the cast.
bool turns_make(Turns &, Stage &, const Body *bodies, uint32_t count, uint32_t actors, const RoomLoad &most, void *(*take)(uint32_t bytes), uint32_t mine_last = 0);
// Writes the chain of the next picture. Nothing changes that the chain before it refers to.
const uint32_t *turns_build(Turns &, Stage &, const Scene &, uint32_t frame_address, FrameStats &);

// A number for all that the graphics chip reads for a picture: the chain and whatever it refers to. `at` makes a pointer of an address in it.
template <class At> uint32_t chain_sum(const uint32_t *p, At at) {
    uint32_t sum = 0;
    const auto add = [&](const uint32_t *from, uint32_t words) {
        for (const uint32_t *end = from + words; from != end; ++from) sum = (sum << 5 | sum >> 27) + *from;
    };
    for (const uint32_t *back = nullptr;;) {
        const uint32_t id = p[0] >> 28 & 7, words = (p[0] & 0xffff) * 4;
        add(p, 4);
        if (id == 3) add(at(p[1]), words); // REF
        else add(p + 4, words);
        switch (id) {
        case 1: p += 4 + words; break; // CNT
        case 2: p = at(p[1]); break;   // NEXT
        case 3: p += 4; break;
        case 5: back = p + 4 + words, p = at(p[1]); break; // CALL
        case 6: p = back; break;                           // RET
        default: return sum;                               // END
        }
    }
}

// Whether the next picture is made while the last one is drawn. Then each of the two has the whole time of a picture, but what one presses is
// seen a picture later. So it is done only while making and drawing together nearly take that long, and not to and fro.
struct Pace {
    uint32_t calm; // pictures in a row that would have had time enough
    bool ahead;
};
// `us`: how long it took to make a picture and to draw one; `picture_us`: how long each is seen. Returns `ahead`.
bool pace_step(Pace &, uint32_t us, uint32_t picture_us);
