#include "reads.h"

void reads_ask(Reads &q, int who, const Read &r) {
    q.of[who] = {r, 0, 0};
    if (who == READ_MUSIC) q.waited = 0;
}

void reads_pass(Reads &q, float seconds) {
    q.quiet = q.of[READ_SPEECH].left.sectors || q.of[READ_FILE].left.sectors ? 0.0f : q.quiet + seconds;
    q.calm = q.of[READ_LAND].left.sectors ? 0.0f : q.calm + seconds;
    q.waited += seconds;
}

bool reads_drop(Reads &q, int who) {
    if (q.now == who + 1) {
        q.of[who].left.sectors = q.part; // not beyond this piece
        q.of[who].tries = READ_TRIES;    // and not again
        return false;
    }
    q.of[who] = {};
    return true;
}

bool reads_next(Reads &q, Read &piece) {
    if (q.now) return false;
    const bool patient = q.waited < READ_PATIENCE;
    for (int turn = 0; turn < READERS; turn++) {
        const int who = !patient && turn >= READ_LAND ? READ_LAND + READ_MUSIC - turn : turn;
        const Read &left = q.of[who].left;
        if (left.sectors == 0 || (who == READ_MUSIC && (q.quiet < READ_QUIET || (patient && q.calm < READ_QUIET)))) continue;
        q.part = left.sectors < READ_MOST ? left.sectors : READ_MOST;
        piece = {left.sector, q.part, left.to};
        q.now = who + 1;
        return true;
    }
    return false;
}

void reads_ended(Reads &q, bool good) {
    if (!q.now) return;
    auto &r = q.of[q.now - 1];
    q.now = 0;
    if (!good) {
        if (++r.tries < READ_TRIES) return;
        r = {{}, 0, -1};
        return;
    }
    r.tries = 0;
    r.left.sector += q.part;
    r.left.sectors -= q.part;
    r.left.to += q.part * SECTOR;
    if (r.left.sectors == 0) r.result = 1;
}

void reads_refused(Reads &q) { q.now = 0; }

int reads_result(Reads &q, int who) {
    const int result = q.of[who].result;
    q.of[who].result = 0;
    return result;
}
