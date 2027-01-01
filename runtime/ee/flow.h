// For tests on the PC, beside report.h: how sound and files come from the disc. tools/speech_check.py finds it by the
// symbol `flow`. Nothing uses it on a console.
#pragma once
#include <tamtypes.h>

struct Flow {
    u32 clips;                    // on the disc; 0: no speech
    u32 lines, active;            // begun since the start; a line is spoken now
    u32 orders, at, sent, heard;  // answers of the driver, its own position in the ring, bytes given and played
    u32 bytes, rate;              // of the line
    u32 held, lost, failed;       // see Stream
    u32 least_us;                 // sound ahead of the voice at the worst moment of the line
    u32 begin_us, last_us;        // from the wish to the voice; from the voice to the known end
    u32 read_us, wait_us;         // the longest of the line: a read of speech, the time between two answers
    u32 uneven;                   // bytes by which the voice was at most off its even pace between two answers
    u32 errors;                   // failed reads
    u32 file_kib, file_us;        // the last whole file that was read, and how long that took
    u32 beside_kib, beside_us;    // the last file read while the game went on
    // Written by the test, set back to 0 when taken.
    u32 say;                      // n: speaks clip n - 1
    u32 here;                     // 1: from where the player stands then; else from everywhere. Stays
    u32 hush;                     // 1: stops it
    u32 beside;                   // n: reads room n - 1 while the game goes on, into free memory, and forgets it
    // Of music: the piece, or -1; how loud, of 100; how often too little of it was read in time; pieces that could not be read; reads.
    s32 tune;
    u32 music_level, starved, music_failed, music_reads, music_read_us; // the longest from asking to its end
    u32 music_least_us; // least music ahead while audible and playing
};
extern "C" volatile Flow flow;
// Once a frame: does what the test asks for.
void flow_turn();
