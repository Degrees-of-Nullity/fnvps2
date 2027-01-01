// The table of the spoken lines.
#include "core/stream.cpp"

#include "any.h"

int main() {
    uint32_t size;
    const uint32_t file = nondet_uint();
    const auto *f = any<SpeechHeader>(size, SECTOR + 3);
    only(size < sizeof *f || f->clips <= 5);
    if (speech_check(f, size, file)) return 0;
    const uint32_t *first = reinterpret_cast<const uint32_t *>(f + 1), i = below(f->clips);
    law(first[i] < first[i + 1] && first[i + 1] <= file / SECTOR, "a clip lies in the file");
    reached();
}
