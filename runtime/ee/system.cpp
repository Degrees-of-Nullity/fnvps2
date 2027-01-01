#include "system.h"
#include "disc.h"

#include <iopcontrol.h>
#include <kernel.h>
#include <loadfile.h>
#include <sbv_patches.h>
#include <sifrpc.h>

extern "C" u8 sio2man_start[], sio2man_end[], padman_start[], padman_end[], mcman_start[], mcman_end[], mcserv_start[], mcserv_end[], raw_start[], raw_end[];

namespace {
void module(u8 *start, u8 *end) {
    int result;
    SifExecModuleBuffer(start, static_cast<u32>(end - start), 0, nullptr, &result);
}
} // namespace

u32 cycles() {
    u32 c;
    asm volatile("mfc0 %0, $9" : "=r"(c));
    return c;
}

void system_start() {
    SifInitRpc(0);
    while (!SifIopReset("", 0)) {}
    while (!SifIopSync()) {}
    SifInitRpc(0);
    // Without these the ROM's module loader refuses modules from memory.
    sbv_patch_enable_lmb();
    sbv_patch_disable_prefix_check();
    module(sio2man_start, sio2man_end);
    module(padman_start, padman_end);
    module(mcman_start, mcman_end);
    module(mcserv_start, mcserv_end);
    module(raw_start, raw_end);
    disc_start();
}
