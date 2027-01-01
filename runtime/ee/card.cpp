#include "card.h"
#include "raw.h"

#include <kernel.h>
#include <libmc.h>
#include <sifrpc.h>
#include <stdio.h>
#include <string.h>
#include <tamtypes.h>

using play::CardDo;
using play::CardFile;

namespace {

char folder[16];
bool works; // there is a driver
CardDo now;
enum Step : u8 { FREE, ASKS, MAKES, OPENS, MOVES, SHUTS, FORMATS, PEEKS } step; // how far `now` is; FREE: there is none
int handle, moved;                                             // of the open file, and how many bytes went
int type, room, formatted;                                     // the driver writes them
// Something else than ASKS met another card, or none, since the last LOOK. The driver tells that only once, so the next STILL would not hear of it.
bool doubted[play::CARDS];

// Pages as they are come from a module of our own (iop/raw.c).
SifRpcClientData_t raw;
RawOrder order alignas(64);
RawAnswer answer alignas(64);
static_assert(RAW_PAGES == play::PAGES && RAW_PAGE == play::PAGE_BYTES);

bool peeks() {
    if (!raw.server && (SifBindRpc(&raw, RAW_ID, 0) < 0 || !raw.server)) return false;
    order.port = now.card;
    for (int i = 0; i < RAW_PAGES; ++i) order.page[i] = now.pages[i];
    return SifCallRpc(&raw, 0, SIF_RPC_M_NOWAIT, &order, sizeof order, &answer, sizeof answer, nullptr, nullptr) >= 0;
}

// The first call for `now`. False: the driver does not take it.
bool begins() {
    static const char *const NAMES[] = {"save0", "save1", "icon.icn", "icon.sys"};
    char path[32];
    switch (now.what) {
    case CardDo::LOOK: case CardDo::STILL:
        step = ASKS;
        return mcGetInfo(now.card, 0, &type, &room, &formatted) == 0;
    case CardDo::FOLDER:
        step = MAKES;
        snprintf(path, sizeof path, "/%s", folder);
        return mcMkDir(now.card, 0, path) == 0;
    case CardDo::FORMAT:
        step = FORMATS;
        return mcFormat(now.card, 0) == 0;
    case CardDo::RAW:
        step = PEEKS;
        return peeks();
    default:
        step = OPENS;
        snprintf(path, sizeof path, "/%s/%s", folder, NAMES[static_cast<int>(now.file)]);
        // Written ones are made anew, so that nothing is left of a longer one.
        return mcOpen(now.card, 0, path, now.what == CardDo::WRITE ? sceMcFileAttrWriteable | sceMcFileCreateFile : sceMcFileAttrReadable) == 0;
    }
}

bool shuts(int bytes) {
    moved = bytes;
    step = SHUTS;
    return mcClose(handle) == 0;
}

// What came of a call. False: another one is under way. True: `now` is done, and `result` is what the keeper is told.
bool ended(int r, int &result) {
    const bool writes = now.what == CardDo::WRITE;
    if (step != ASKS && (r == sceMcResChangedCard || r <= sceMcResFailResetAuth)) doubted[now.card] = true;
    switch (step) {
    case ASKS:
        if (now.what == CardDo::STILL) {
            if (r == sceMcResSucceed && !doubted[now.card]) result = 0;
            return true;
        }
        doubted[now.card] = false;
        result = room;
        if (r == sceMcResNoFormat || formatted == MC_UNFORMATTED) result = play::CARD_RAW;
        if (type != sceMcTypePS2 || r < sceMcResNoFormat) result = type == sceMcTypeNoCard || type == sceMcTypePS2 ? play::CARD_NONE : play::CARD_OTHER;
        return true;
    case MAKES: // for a folder that is there already it says that there is none
        if (r == sceMcResSucceed || r == sceMcResNoEntry) result = 0;
        return true;
    case FORMATS:
        if (r == sceMcResSucceed) result = 0;
        return true;
    case OPENS:
        if (r == sceMcResNoEntry && !writes) result = play::CARD_NOTHING;
        if (r < 0) return true;
        handle = r;
        step = MOVES;
        if ((writes ? mcWrite(handle, now.at, static_cast<int>(now.bytes)) : mcRead(handle, now.at, static_cast<int>(now.bytes))) == 0) return false;
        return !shuts(-1);
    case MOVES: return !shuts(r);
    default:
        if (r >= 0 && moved >= 0) result = moved;
        return true;
    }
}

} // namespace

void card_start(uint32_t story) {
    snprintf(folder, sizeof folder, "KILN%08lX", static_cast<unsigned long>(story));
    works = mcInit(MC_TYPE_XMC) >= 0;
}

void card_turn(play::Keeper &k) {
    for (;;) {
        int result = play::CARD_FAILED;
        if (step == FREE) {
            if (!play::keeper_next(k, now)) return;
            if (works && begins()) return;
        } else if (step == PEEKS) {
            if (SifCheckStatRpc(&raw)) return;
            if (answer.result == 0) memcpy(now.at, answer.page, sizeof answer.page), result = 0;
            else doubted[now.card] = true;
        } else {
            int r = sceMcResFailDetect;
            if (mcSync(MC_NOWAIT, nullptr, &r) == 0 || !ended(r, result)) return;
        }
        step = FREE;
        play::keeper_told(k, result);
    }
}
