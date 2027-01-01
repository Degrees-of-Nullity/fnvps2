// The actors in a room and the packets that VU1 draws them from. An actor's texture coordinates and colours never
// change, so everybody with the same file shares them; the places of the corners are written anew for each picture.
#pragma once
#include "skin.h"

constexpr uint32_t MAX_ACTORS = 12;

// An actor file and what is made of it once.
struct Body {
    const ActorHeader *file;
    const uint32_t *still; // the packets that stay, one batch after the other
    uint32_t texture;      // the first of its textures
    float extent;          // actor_extent()
};
// One actor of the room.
struct Cast {
    const Body *body;
    uint32_t *moving;      // the packets that move: written for every picture, so there are two casts, taken in turn (turns.h)
    const uint32_t *chain; // all batches with their textures, for a frame's chain to call; null: they are listed
};

// Words to set aside, and what goes there. `at` lies on 16 bytes.
uint32_t body_words(const ActorHeader *file);
Body body_build(uint32_t *at, const ActorHeader *file, uint32_t texture);
uint32_t cast_words(const ActorHeader *file);
Cast cast_build(uint32_t *at, const Body &body, const uint64_t *tex0); // `body` and its file stay where they are

// Most words that this actor takes in a frame's chain, without the numbers that come before every moving thing.
uint32_t cast_listed_words(const ActorHeader *file);
