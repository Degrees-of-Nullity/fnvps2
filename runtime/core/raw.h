/* What the EE asks of the reader of raw pages on the I/O processor (runtime/iop/raw.c). Plain C, for both. */
#ifndef RAW_H
#define RAW_H
#include <stdint.h>

enum {
    RAW_ID = 0x4b494c52, /* of the RPC server */
    RAW_PAGES = 8,       /* at a time */
    RAW_PAGE = 512
};
struct RawOrder {
    int32_t port, zero[3];
    uint32_t page[RAW_PAGES];
};
struct RawAnswer { /* the pages first: they are to lie where the caller wants them, on 64 */
    uint8_t page[RAW_PAGES][RAW_PAGE];
    int32_t result, zero[15]; /* 0, or why one of them could not be read */
};
#endif
