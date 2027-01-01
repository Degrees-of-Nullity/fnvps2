// Whose turn it is at the disc. Speech goes first; a file is read in pieces, so that speech never waits
// for more than one of them. Music comes last, and only when nobody else has wanted anything for a while: who reads
// a file does so in several calls, and a seek between two of them would cost more than the music's own piece. Knows nothing of the console: ee/disc.cpp does what `reads_next` says.
#pragma once
#include "voices.h"

constexpr uint32_t SECTOR = 2048;
constexpr uint32_t READ_MOST = 64; // sectors at a time
constexpr int READ_TRIES = 5;      // for each piece
constexpr int READ_SPEECH = 0, READ_FILE = 1, READ_LAND = 2, READ_MUSIC = 3, READERS = 4; // the first goes first
constexpr float READ_QUIET = 0.4f; // seconds
// What of the new land is drawn (ee/shapeland.h) is read all the time while one walks. Music that has waited so long goes before it, with all it wants.
constexpr float READ_PATIENCE = 0.5f; // seconds

struct Read {
    uint32_t sector, sectors;
    uint8_t *to;
};
// All zero: nothing to do.
struct Reads {
    struct {
        Read left; // sectors 0: nothing
        int tries, result;
    } of[READERS];
    int now;       // who is being read for, plus 1; 0: the drive is free
    uint32_t part; // sectors being read
    float quiet;   // seconds since speech or a file wanted something
    float calm;    // and since the land did
    float waited;  // seconds since music asked
};

// One at a time for each: the last must have ended or been dropped.
void reads_ask(Reads &q, int who, const Read &r);
// Forgets what is wanted. False when a piece is on its way: that one still arrives, and ends as `reads_result` says.
bool reads_drop(Reads &q, int who);
// What the drive should do now. False: nothing, or it is busy.
bool reads_next(Reads &q, Read &piece);
void reads_ended(Reads &q, bool good);
// Time goes by; before the turns of a picture.
void reads_pass(Reads &q, float seconds);
// The drive did not take the piece: it is not ready. The same is said again next time.
void reads_refused(Reads &q);
// 1 all read, -1 it failed, said once; 0 otherwise.
int reads_result(Reads &q, int who);
