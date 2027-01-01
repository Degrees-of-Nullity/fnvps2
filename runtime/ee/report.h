// What the engine tells a test on the PC, and what the test may ask for. tools/smoke.py finds it by
// the symbol `report` and reaches it through PCSX2's PINE port. Nothing uses it on a console.
#pragma once
#include <tamtypes.h>

struct Report {
    u32 magic; // 'KILN' once running, 'FAIL' when stopped
    u32 frames, late;               // late: took more than two fields
    u32 triangles, batches, clipped, clip_lost;
    u32 move_us, build_us, draw_us, worst_us; // move: the whole fight; worst: the three together, since the room was loaded; draw_us is of the picture before
    float feet[3], yaw, pitch;
    u32 grounded, room, rooms, free_kib, texture_kib, pal;
    float health;
    u32 rounds, standing, broken, wave, shots, hits, sprites, actors, quads;
    // Written by the test.
    u32 bot, safe;                  // 1: the engine plays itself; the player takes no harm
    u32 drive;                      // 1: use these instead of the controller
    float ahead, right, turn, up;
    u32 place;                      // 1: go to `at`; set back to 0 when done
    float at[3], at_yaw, at_pitch;
    u32 next_room;                  // 1: as if SELECT were pressed; set back to 0
    u32 open;                       // n: goes through door n - 1 of the room; set back to 0
    u32 people, page;               // on a disc for trials (trial.h): how many are shown, and whether the text is
    // Of a game with a story (game.h). There, `bot` 1: the errands of the disc are done (play/bot.h); 2: seen from behind.
    u32 errand, errands, stopped;   // how many are done, of how many; stopped: the next one could not be done
    u32 shows, aim, place_id;       // which page; what the player looks at; where: the last two as the files count
    u32 digest, here, missing, lost, faults; // play_digest; people in the room, those left out; lists that were full; faults of the story
    u32 show_us;                    // of build_us: what play_show took
    u32 load_us;                    // the last change to the next room, all of it
    u32 longest;                    // fields that one picture was shown, at most, since the room was loaded
    u32 ways, ways_most;            // triangles of the walking map looked at in the last step; most since the room was loaded
    u32 quests_at, goals_at, placed_at; // where the story keeps what play_digest counts, to find what differs from the PC
    u32 card, saves, loads;         // what the player was told last of the cards (CardNews, keeper.h); how often it was saved, and loaded
    u32 save_bytes, save_us;        // the last save: its size, and how long it took to put together
    u32 fields;                     // how long all pictures so far were shown: the console's own clock, however slow the PC is
    u32 loose_us;                   // the longest play_loose
    u32 ahead_count, torn;          // pictures that were made while the last one was drawn; those whose memory changed before they were drawn
    u32 dress_us;                   // the last change of the player's body
    u32 watch, ahead_always;        // written by the test. 1: finds the torn ones, which takes long; 1: every picture is made ahead
    u32 style_kib;                  // what stays of the style file
    u32 title_logo;                 // 1 when SHEET_LOGO is loaded and shown on the title (law 47.1)
    u32 heavy;                      // pictures that took more than 30 ms of work, so far
    u32 chain_words, cut_words;     // of the longest chain, and the most for cut triangles, since the room was loaded
    u32 stripped, bare, land_kib; // bodies of those who lost what they wore: asked for, and there; graphics memory for the pictures of the new land
};
extern "C" volatile Report report;
