// Saves on memory cards: what to do next, so that a good one stays whatever happens. Knows no console: whoever asks does it in their own
// time and tells how it went. Each card has two saves (format/save.md); the new one takes the place of the older one.
#pragma once
#include <stdint.h>

#include "save.h"

namespace play {

constexpr int CARDS = 2, SAVES = 2;
enum class CardFile : uint8_t { SAVE0, SAVE1, ICON, ICON_SYS };
constexpr uint32_t PAGE_BYTES = 512, PAGES = 8; // of a card as it is, formatted or not; so many are read at a time

struct CardDo {
    enum What : uint8_t { LOOK, STILL, FOLDER, READ, WRITE, RAW, FORMAT } what;
    uint8_t card;
    CardFile file;
    void *at;       // READ: room for `bytes`; WRITE: they are there; RAW: room for PAGES pages
    uint32_t bytes;
    const uint16_t *pages; // RAW: which
};
// What is told back:
//   LOOK    free KiB, or CARD_NONE, CARD_OTHER or CARD_RAW
//   STILL   0: it is the card of the last LOOK
//   FOLDER  0, also when it was there already
//   READ    how many bytes of the file are there now, or CARD_NOTHING: there is no such file
//   WRITE   how many were written; the file has no others
//   RAW     0: all of these pages are there now
//   FORMAT  0
// and CARD_FAILED for all that went wrong.
enum : int32_t { CARD_NONE = -1, CARD_RAW = -2, CARD_NOTHING = -3, CARD_FAILED = -4, CARD_OTHER = -5 }; // RAW: not formatted; OTHER: not for this console

enum class CardNews : uint8_t {
    NOTHING, LOOKING, SAVING, LOADING, FORMATTING, // at work
    READY,          // to save: `view` says what would be replaced, and keeper_agree goes on
    LISTED,         // `view` has the saves of both cards
    SAVED, LOADED,
    // What was not possible; of two cards the later one is told.
    NO_CARD, OTHER_CARD,
    NOT_FORMATTED,  // and there is something on it, or it cannot be read
    EMPTY,          // not formatted, and nothing is on it: keeper_format goes on
    FULL, NO_SAVE, FAILED,
    GONE,           // taken out in between
    NO_FORMAT, DAMAGED,
    OTHER_VERSION   // whole, but this engine or this story cannot read it
};
constexpr bool card_works(CardNews n) { return n >= CardNews::LOOKING && n <= CardNews::FORMATTING; }
constexpr bool card_wrong(CardNews n) { return n > CardNews::LOADED; }

struct Found { // one of the places for a save; OTHER: whole, but of another version
    enum What : uint8_t { NOTHING, BAD, UNREAD, OTHER, GOOD } what; // in this order a new save takes the place of one, when none is good
    uint8_t card, slot;
    uint32_t bytes, serial;
    SaveTitle title; // of a GOOD one; the serial is that of an OTHER one, too
};
struct CardView { // for whoever looks at a page
    uint8_t card, slot, count; // READY: where the save goes; EMPTY: which card
    uint32_t need;             // FULL: KiB that a save takes there
    Found found[CARDS * SAVES]; // READY: what is on that card; LISTED: the good saves of all cards; the newest first
};

struct KeeperFiles { // they stay where they are
    uint32_t story, state; // which saves are good (save.h)
    void *room;            // to read into: `most` bytes on 64, at least PAGES pages
    uint32_t most;         // no save is larger
    const void *icon, *icon_sys;
    uint32_t icon_bytes, icon_sys_bytes;
};

struct Keeper {
    KeeperFiles files;
    CardNews news;     // LOADED: `files.room` begins with the save. Who has seen the end puts NOTHING
    CardNews stands;   // how it ended last: READY, LISTED and EMPTY can be gone on with
    CardView view;
    enum Step : uint8_t { REST, LOOKS, READS, AGAIN, FOLDER, KNOWS, STILL, ICON, SYS, WRITES, PROVES, RAWS, FORMATS, AFTER } step, then; // then: after STILL
    bool asked;
    enum Job : uint8_t { SAVE, LOAD, LIST } job;
    uint8_t home;      // the card of the last save
    uint32_t last;     // its number
    uint8_t card, slot, tries, looked, over; // looked: how many cards; over: how often it began again because of another card
    uint8_t raws, part;                      // a bit for each card that is not formatted; which of its pages come next
    bool shows, agrees;                      // the player is shown first what is replaced; and has seen `agreed`
    struct { uint8_t card, slot, what; uint32_t serial; } agreed;
    enum : uint8_t { NO, MAY, DONE } formats; // the player has said yes, for the card `agreed.card`
    CardNews why;      // the worst reason so far
    void *save;
    uint32_t bytes, number;
    int32_t free;
    Found slots[SAVES];
    struct { bool any; uint8_t card, slot; uint32_t serial; } best;
};

void keeper_start(Keeper &, const KeeperFiles &);
// None of these while it works. `save`: from save_make, on 64; it gets its number and must stay there until the end.
// `shows`: nothing is written before the player has seen what is replaced (READY).
void keeper_save(Keeper &, void *save, uint32_t bytes, bool shows = false);
void keeper_agree(Keeper &);  // after READY: saves there. If something else is there now it is READY once more
void keeper_format(Keeper &); // after EMPTY: formats that card and saves on it
void keeper_list(Keeper &);
void keeper_load(Keeper &);              // the newest of all
void keeper_load(Keeper &, int which);   // after LISTED: this one. If another card is there now it is LISTED once more
inline bool keeper_works(const Keeper &k) { return k.step != Keeper::REST; }
// What is to be done now. False: nothing, or the last thing has not been told yet.
bool keeper_next(Keeper &, CardDo &);
void keeper_told(Keeper &, int32_t result);

} // namespace play
