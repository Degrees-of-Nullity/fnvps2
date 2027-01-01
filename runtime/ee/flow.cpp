#include "flow.h"
#include "disc.h"
#include "region.h"
#include "report.h"
#include "speech.h"
#include "system.h"

#include <malloc.h>
#include <stdio.h>

volatile Flow flow{};

void flow_turn() {
    if (flow.say) {
        const float feet[3] = {report.feet[0], report.feet[1], report.feet[2]};
        speech_play(flow.say - 1, flow.here ? feet : nullptr, 1.0f);
        flow.say = 0;
    }
    if (flow.hush) {
        speech_stop();
        flow.hush = 0;
    }
    static u32 since;
    static bool busy;
    if (flow.beside && !busy) {
        char name[24];
        snprintf(name, sizeof name, "ROOM%02u.DAT", static_cast<unsigned>(flow.beside - 1));
        flow.beside = 0;
        flow.beside_us = 0;
        since = cycles();
        const u32 room = region_left() / SECTOR * SECTOR;
        disc_begin(name, region_spare(), room);
        busy = true;
    }
    if (!busy) return;
    u32 size = 0;
    const Disc state = disc_done(&size);
    if (state == Disc::BUSY) return;
    busy = false;
    flow.beside_kib = size / 1024; // 0: it failed
    flow.beside_us = (cycles() - since) / EE_MHZ;
}
