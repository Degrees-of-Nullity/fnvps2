// The sounds of a fight.
#include "core/hear.cpp"

#include "any.h"

int main() {
    uint32_t size;
    const auto *f = any<SoundHeader>(size, 64 + SOUNDS * sizeof(SoundRecord) + 64);
    if (sounds_check(f, size)) return 0;
    const SoundRecord &r = sounds_table(f)[below(SOUNDS)];
    law(uint64_t(f->data_offset) + r.offset + r.bytes <= size, "a sound lies in the file");
    reached();
}
