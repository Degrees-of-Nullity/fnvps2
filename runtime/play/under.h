// The bodies of those who have lost some of what they wore, UNDER.DAT (format/under.md): which of them have to be read, and who is drawn as one.
#pragma once
#include "play.h"

struct UnderHeader {
    char magic[4]; // UNDR
    uint32_t version, bytes, count;
};
struct UnderBody {
    uint16_t place, body;   // the number of its cast file, and story::Person::body
    uint16_t without[3];    // what is not worn any more, story forms: from the chest, on the head, before the face; 0: nothing of that
    uint16_t zero;
    uint32_t sector, bytes; // an actor file, from the start of this one
};
static_assert(sizeof(UnderHeader) == 16 && sizeof(UnderBody) == 20);
constexpr uint32_t UNDER_SECTOR = 2048, UNDER_HEAD = 2 * UNDER_SECTOR; // the file starts with its table
constexpr uint32_t UNDER_MOST = (UNDER_HEAD - sizeof(UnderHeader)) / sizeof(UnderBody);
constexpr uint32_t UNDER_AT_ONCE = 6; // so many are in memory
constexpr uint16_t NO_UNDER = 0xffff;

// A message when the table of a file of `size` bytes is damaged, otherwise null.
const char *under_check(const UnderHeader *file, uint32_t size);
// Whether both stand on the same bones and move the same way, so that a pose of one is a pose of the other.
bool under_alike(const ActorHeader *dressed, const ActorHeader *under);

namespace play {
struct Under {
    const UnderHeader *file; // its table; null: the disc has none
    uint32_t count;          // of `read`
    struct {
        uint16_t entry;
        const ActorHeader *body; // null: it did not fit, and is not asked for again as long as somebody here needs it
    } read[UNDER_AT_ONCE];
    // Of each in People::list, as it was looked up last.
    story::Form who[PEOPLE];
    uint16_t wears[PEOPLE]; // an entry; NO_UNDER: their own clothes
    uint32_t turn, rest; // pictures: until one that is in memory may give way to another
};

// The entry for somebody who has no more what their body in this place wears: the one that leaves out the most, and nothing that is still there.
uint16_t under_of(const Game &, const Under &, story::Form who);
// The entries that have to be in memory: those that are there and are still needed, then the nearest. Before anybody is in the list of people
// everybody in this place counts.
uint32_t under_wants(const Game &, const Under &, uint16_t out[UNDER_AT_ONCE]);
// Once for each picture: looks up who has lost what they wore, at once for whoever is new in the list. True: something has to be read. The game
// stands still for that, so with more looks around than fit in memory one waits a while, but never for somebody who has just lost something.
bool under_turn(const Game &, Under &);
// Before a place is entered, also the same one from a save: what was seen there before says nothing of who is there now.
void under_left(Under &);
// What the i-th of the list is drawn from; null: their own body.
const ActorHeader *under_body(const Game &, const Under &, uint32_t i);
} // namespace play
