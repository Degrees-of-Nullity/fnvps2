/* What the EE tells the sound driver on the I/O processor (runtime/iop/voices.c). Plain C, for both. */
#ifndef VOICES_H
#define VOICES_H
#include <stdint.h>

enum {
    VOICES_ID = 0x4b494c4e, /* of the RPC server */
    SHOTS = 16,             /* voices for sounds that end */
    LOOPS = 3,              /* voices for loops that stand somewhere */
    VOICES = SHOTS + 2 + LOOPS, /* and the background, left and right, before those */
    VOICES_LOUDEST = 0x3fff,
    VOICES_PITCH = 0x1000,  /* 48000 samples a second */
    UPLOAD_BYTES = 4096,    /* a multiple of the 64 bytes that go to the SPU2 at a time */
    SPU_FIRST = 0x6000,     /* bytes; what lies below belongs to libsd */
    SPU_MOST = 0x180000,    /* bytes for samples; the end of the 2 MiB belongs to the reverb */
    STREAMS = 2,            /* voices for sound that is read from the disc while it plays: speech, and music */
    STREAM_PART = UPLOAD_BYTES,
    STREAM_RING = 8 * STREAM_PART,
    STREAM_FIRST = 0x188000, /* bytes; the ring of speech, and behind it that of music, all within one 128 KiB (positions in voices.c) */
    MUSIC_RING = 2 * STREAM_RING,
    MUSIC_FIRST = STREAM_FIRST + STREAM_RING
};

enum { VOICES_START, VOICES_UPLOAD, VOICES_ORDER };

struct VoiceSet {
    uint16_t left, right, pitch, zero;
    uint32_t address; /* bytes into SPU2 memory */
};
/* Every voice as it should be now. Bit n of start: voice n begins from its address. */
struct VoicesSet {
    uint32_t start, stop;
    struct VoiceSet voice[VOICES];
};
/* The same for a stream. It always begins at the first byte of its ring. */
struct StreamSet {
    uint16_t left, right, pitch, zero;
    uint32_t start, stop;
};
/* What is sent once a frame. First the data goes to the SPU2, then the voices are set. */
struct VoicesOrder {
    struct VoicesSet set;
    struct StreamSet stream[STREAMS];
    uint32_t to, bytes, zero[(64 - (sizeof(struct VoicesSet) + STREAMS * sizeof(struct StreamSet) + 8) % 64) / 4]; /* bytes 0: no data, and the order ends here */
    uint8_t data[STREAM_PART];
};
struct VoicesAnswer {
    int32_t result;
    uint32_t at[STREAMS]; /* what the voice reads next, from the start of its ring; once the order was carried out */
    uint32_t zero[15 - STREAMS];
};
struct VoicesUpload {
    uint32_t address, bytes, zero[2];
    uint8_t data[UPLOAD_BYTES];
};
#endif
