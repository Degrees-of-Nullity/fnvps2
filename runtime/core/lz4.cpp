#include "lz4_inner.h"

void lz4_go(Lz4 &z, const uint8_t *there, const uint8_t *stop) { lz4::go<lz4::Wide>(z, there, stop); }
