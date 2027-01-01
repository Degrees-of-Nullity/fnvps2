/* Plays on the SPU2 what the EE asks for once a frame. The EE decides everything; this only passes
   it on to libsd. The voices are those of core 1, whose output is the console's. */
#include <intrman.h>
#include <irx.h>
#include <libsd.h>
#include <loadcore.h>
#include <sifcmd.h>
#include <thbase.h>

#include "voices.h"

IRX_ID("voices", 1, 0);

#define CORE 1
#define ALL ((1u << VOICES) - 1)

#define STREAM(i) (VOICES + (i))
#define RING(i) (STREAM_FIRST + (i) * STREAM_RING) /* only the last ring may be longer */

typedef char music_is_last[RING(STREAMS - 1) == MUSIC_FIRST ? 1 : -1];

typedef char all_fit_in_a_core[STREAM(STREAMS) <= 24 ? 1 : -1];
/* The upper half of a position never changes, so its two halves always belong together. */
typedef char one_half[STREAM_FIRST >> 17 == (MUSIC_FIRST + MUSIC_RING - 1) >> 17 ? 1 : -1];

static union {
    struct VoicesOrder all;
    struct VoicesUpload upload;
} order __attribute__((aligned(16)));
static struct VoicesAnswer answer __attribute__((aligned(16)));

static int start(void) {
    int i;
    if (sceSdInit(0) < 0) return -1;
    for (i = 0; i < STREAM(STREAMS); i++) {
        /* At once to full, stays there, and about 40 ms to silence when stopped. */
        sceSdSetParam(SD_VOICE(CORE, i) | SD_VPARAM_ADSR1, SD_SET_ADSR1(SD_ADSR_AR_LINEARi, 0, 15, 15));
        sceSdSetParam(SD_VOICE(CORE, i) | SD_VPARAM_ADSR2, SD_SET_ADSR2(SD_ADSR_SR_LINEARi, 127, SD_ADSR_RR_LINEARd, 10));
    }
    sceSdSetParam(CORE | SD_PARAM_MVOLL, VOICES_LOUDEST);
    sceSdSetParam(CORE | SD_PARAM_MVOLR, VOICES_LOUDEST);
    return 0;
}

static int copy(const u8 *from, u32 to, u32 bytes) {
    if (sceSdVoiceTrans(0, SD_TRANS_WRITE | SD_TRANS_MODE_DMA, (u8 *)from, (u32 *)to, bytes) < 0) return -1;
    sceSdVoiceTransStatus(0, 1);
    return 0;
}

static int upload(const struct VoicesUpload *u) {
    if (u->bytes == 0 || u->bytes > UPLOAD_BYTES) return -1;
    return copy(u->data, u->address, u->bytes);
}

static int carry_out(const struct VoicesOrder *o) {
    const struct VoicesSet *s = &o->set;
    u32 on = s->start & ALL, off = s->stop & ALL;
    int i, result = 0;
    if (o->bytes > 0) result = o->bytes <= STREAM_PART ? copy(o->data, o->to, o->bytes) : -1;
    for (i = 0; i < VOICES; i++) {
        const struct VoiceSet *v = &s->voice[i];
        sceSdSetParam(SD_VOICE(CORE, i) | SD_VPARAM_VOLL, v->left);
        sceSdSetParam(SD_VOICE(CORE, i) | SD_VPARAM_VOLR, v->right);
        sceSdSetParam(SD_VOICE(CORE, i) | SD_VPARAM_PITCH, v->pitch);
        if (s->start >> i & 1) sceSdSetAddr(SD_VOICE(CORE, i) | SD_VADDR_SSA, v->address);
    }
    for (i = 0; i < STREAMS; i++) {
        const struct StreamSet *v = &o->stream[i];
        sceSdSetParam(SD_VOICE(CORE, STREAM(i)) | SD_VPARAM_VOLL, v->left);
        sceSdSetParam(SD_VOICE(CORE, STREAM(i)) | SD_VPARAM_VOLR, v->right);
        sceSdSetParam(SD_VOICE(CORE, STREAM(i)) | SD_VPARAM_PITCH, v->pitch);
        if (v->start) sceSdSetAddr(SD_VOICE(CORE, STREAM(i)) | SD_VADDR_SSA, RING(i));
        if (v->start) on |= 1u << STREAM(i);
        else if (v->stop) off |= 1u << STREAM(i);
    }
    if (off) sceSdSetSwitch(CORE | SD_SWITCH_KOFF, off);
    if (on) sceSdSetSwitch(CORE | SD_SWITCH_KON, on);
    for (i = 0; i < STREAMS; i++) answer.at[i] = sceSdGetAddr(SD_VOICE(CORE, STREAM(i)) | SD_VADDR_NAX) - RING(i);
    return result;
}

static void *serve(int function, void *data, int size) {
    (void)size;
    switch (function) {
    case VOICES_START: answer.result = start(); break;
    case VOICES_UPLOAD: answer.result = upload(data); break;
    case VOICES_ORDER: answer.result = carry_out(data); break;
    default: answer.result = -1;
    }
    return &answer;
}

static void run(void *nothing) {
    static SifRpcDataQueue_t queue;
    static SifRpcServerData_t server;
    (void)nothing;
    sceSifInitRpc(0);
    sceSifSetRpcQueue(&queue, GetThreadId());
    sceSifRegisterRpc(&server, VOICES_ID, serve, &order, 0, 0, &queue);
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
    thread.stacksize = 0x800;
    thread.priority = 40;
    id = CreateThread(&thread);
    if (id <= 0 || StartThread(id, 0) < 0) return MODULE_NO_RESIDENT_END;
    return MODULE_RESIDENT_END;
}
