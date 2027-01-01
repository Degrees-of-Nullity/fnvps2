/* Reads pages of a memory card as they are, also of one that is not formatted. The memory card server could do it, but its library refuses to
   ask, and the server does not tell when a page could not be read: it hands over the last one again (seen in both, ps2sdk of May 2026). */
#include <irx.h>
#include <loadcore.h>
#include <mcman.h>
#include <sifcmd.h>
#include <thbase.h>

#include "raw.h"

IRX_ID("raw", 1, 0);

static struct RawOrder order __attribute__((aligned(16)));
static struct RawAnswer answer __attribute__((aligned(16)));
static u8 page[1024] __attribute__((aligned(16))); /* no card has larger ones */

static void *serve(int function, void *data, int size) {
    const struct RawOrder *o = data;
    int i, b;
    (void)function;
    (void)size;
    answer.result = 0;
    for (i = 0; i < RAW_PAGES && answer.result == 0; i++) {
        answer.result = McReadPage(o->port, 0, o->page[i], page);
        for (b = 0; b < RAW_PAGE; b++) answer.page[i][b] = page[b];
    }
    return &answer;
}

static void run(void *nothing) {
    static SifRpcDataQueue_t queue;
    static SifRpcServerData_t server;
    (void)nothing;
    sceSifInitRpc(0);
    sceSifSetRpcQueue(&queue, GetThreadId());
    sceSifRegisterRpc(&server, RAW_ID, serve, &order, 0, 0, &queue);
    sceSifRpcLoop(&queue);
}

int _start(int argc, char *argv[]) {
    iop_thread_t thread;
    int id;
    (void)argc;
    (void)argv;
    thread.attr = TH_C;
    thread.option = 0;
    thread.thread = run;
    thread.stacksize = 0x1000;
    thread.priority = 0x68; /* as the memory card server's own */
    id = CreateThread(&thread);
    if (id <= 0 || StartThread(id, 0) < 0) return MODULE_NO_RESIDENT_END;
    return MODULE_RESIDENT_END;
}
