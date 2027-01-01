#include "reads.h"

#include <stdlib.h>

// The queue of the drive by itself: who is read for next.
extern "C" {
Reads *drive_new() { return static_cast<Reads *>(calloc(1, sizeof(Reads))); }
void drive_free(Reads *q) { free(q); }
void drive_ask(Reads *q, int who, uint32_t sector, uint32_t sectors) { reads_ask(*q, who, {sector, sectors, reinterpret_cast<uint8_t *>(4096)}); } // nothing is read here: only where it goes is counted on
bool drive_drop(Reads *q, int who) { return reads_drop(*q, who); }
void drive_pass(Reads *q, float seconds) { reads_pass(*q, seconds); }
// Who it is for, or -1; where, and how many sectors.
int drive_next(Reads *q, uint32_t *out) {
    Read r;
    if (!reads_next(*q, r)) return -1;
    out[0] = r.sector, out[1] = r.sectors;
    return q->now - 1;
}
void drive_ended(Reads *q, bool good) { reads_ended(*q, good); }
int drive_result(Reads *q, int who) { return reads_result(*q, who); }
float drive_patience() { return READ_PATIENCE; }
float drive_quiet() { return READ_QUIET; }
}
