// What the shims share: a game whose rooms come from memory.
#pragma once
#include "bot.h"
#include "land.h"
#include "saves.h"
#include "stick.h"

#include <vector>

// A memory card that is only memory: it does at once what the keeper asks, one thing in each picture.
struct PlayingCard {
    bool there, has[4]; // the files as CardFile counts them
    bool raw;           // new: not formatted, and nothing on it
    std::vector<uint8_t> files[4];
};

struct PlayingTold { // what the story told while a thing was tried (shim_tries.cpp)
    const char *what, *name; // name: of the function that is lacking
    int32_t a, b;
    float c;
};

// The console's own copy of a room as it came from the disc: only in games that are to have pictures.
struct PlayingPicture {
    std::vector<uint64_t> room;
    RoomPicture shows;
};

struct Playing {
    play::Game game;
    play::Bot bot;
    Scene scene;
    const void *const *rooms, *const *casts, *const *looks;
    const uint32_t *look_sizes;
    int files, looks_count, loads;
    void *memory, *ways_memory;
    int worn; // the look whose body is there; -1: none yet
    bool behind; // the player of code wants to be seen from behind
    const LandHeader *land_file; // null: outdoors is a room as any other
    Land land;
    int land_room, slow, left;   // its number; pictures that reading a piece takes; how many are left of them
    int exchanges, late, waiting;
    const char *wrong;
    play::Saves saves;
    std::vector<uint64_t> made, read; // for the two places of saves_start
    PlayingCard cards[play::CARDS];
    std::vector<PlayingTold> told;
    const uint32_t *room_bytes; // of each room; null: rooms are shared with other games, and nothing is taken out of their pictures
    PlayingPicture picture;
    uint8_t load_shake_max[2]; // highest motor value seen immediately before playing_load (24.5)
    uint16_t lock_last_who;    // stale-lock tracking for playing_step_lock_only (24.6 PC harness)
    uint32_t lock_last_shots, lock_stale;
    uint8_t lock_flick_try;
    core::Stick stick[2]; // the right stick while `by_pad`: its rise is kept from picture to picture (37.1)
    bool by_pad;          // the axes of the right stick in an input are pushes, read as ee/pad.cpp reads them
    bool not_pad;         // 37.4: the input a test gives is taken as what a bot writes (`Input::from_pad` false), as the errands' is
};
// The room game.to_room.
void playing_load(Playing *p);
// Outdoors in pieces: the one around `at` is drawn from now on, without waiting for it. False: there is none.
bool playing_stand(Playing *p, const float *at);
