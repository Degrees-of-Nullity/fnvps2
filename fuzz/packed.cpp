// Packed files (format/packed.md): whatever the block says, nothing outside of its memory is touched, it does not matter in which parts it
// comes, and where the engine takes it, it says the same as an unpacker that is as simple as can be.
#include "fuzz.h"
#include "lz4_pack.h"
#include "packed.h"

// By the description of the format alone. False: the block is wrong.
static bool simple(const uint8_t *in, size_t n, size_t size, std::vector<uint8_t> &out) {
    size_t i = 0;
    const auto more = [&](size_t &v) {
        for (uint8_t b = 255; b == 255;) {
            if (i == n) return false;
            v += b = in[i++];
        }
        return true;
    };
    while (i < n) {
        const uint8_t token = in[i++];
        size_t letters = token >> 4, length = token & 15;
        if ((letters == 15 && !more(letters)) || letters > n - i || letters > size - out.size()) return false;
        out.insert(out.end(), in + i, in + i + letters);
        i += letters;
        if (i == n) return out.size() == size;
        if (n - i < 2) return false;
        const size_t distance = in[i] | in[i + 1] << 8;
        i += 2;
        if (length == 15 && !more(length)) return false;
        length += 4;
        if (!distance || distance > out.size() || length > size - out.size()) return false;
        while (length--) out.push_back(out[out.size() - distance]);
    }
    return false; // it must end with letters
}

static void unpacks(const uint8_t *block, uint32_t packed, uint32_t size, const uint8_t *cuts, size_t cut_count) {
    std::vector<uint8_t> want;
    const bool right = simple(block, packed, size, want);
    const uint32_t whole = packed + uint32_t(sizeof(PackedHeader));
    const PackedHeader h{{'P', 'A', 'C', 'K'}, size, ((size > whole ? size : whole) + 64 + 63) & ~63u, whole};
    if (packed_check(h, whole)) return;
    // At once, from memory of its own.
    {
        const Block in(block, packed), out(size);
        Lz4 z = lz4_start(in.at(), packed, out.at(), size);
        lz4_go(z, z.in_end, z.out_end);
        LAW(lz4_done(z) == right, "10.9: %u bytes for %u: taken %d, right %d", packed, size, lz4_done(z), right);
        LAW(!right || !memcmp(out.at(), want.data(), size), "10.9: other bytes at once");
    }
    // Where it lies, as it comes from the disc and a little in every picture. Only what can be unpacked so: the packer sees to that
    // (crates/pack), and nothing on the console can know it before. So here only the memory must stay whole for all others.
    const uint32_t place = packed_place(h);
    const Block memory(place + whole > size ? place + whole : size); // as ee/disc.cpp takes it
    memcpy(memory.at() + place, &h, sizeof h);
    memcpy(memory.at() + place + sizeof h, block, packed);
    Lz4 z = packed_start(h, memory.at() + place, memory.at());
    uint32_t read = 0;
    for (size_t i = 0; read < whole; ++i) {
        const uint32_t step = i < cut_count ? 1 + cuts[i] : 2048;
        read = whole - read > step ? read + step : whole;
        packed_go(z, h, read, i < cut_count ? 1 + cuts[cut_count - 1 - i] * 4u : 4096);
    }
    for (uint32_t i = 0; i <= size && !z.failed && !lz4_done(z); ++i) packed_go(z, h, whole, 256);
    LAW(z.failed || lz4_done(z), "10.9: a block that neither ends nor fails");
}

extern "C" int LLVMFuzzerTestOneInput(const uint8_t *data, size_t bytes) {
    Bytes in{data, bytes};
    const uint8_t what = in.take<uint8_t>();
    const uint16_t size = in.take<uint16_t>();
    const size_t cuts = what >> 1 & 15;
    if (in.left < cuts + 1) return 0;
    const uint8_t *const cut = in.at;
    in.at += cuts, in.left -= cuts;
    if (what & 1) return unpacks(in.at, uint32_t(in.left), size ? size : 1, cut, cuts), 0;
    // What the console packs itself comes back.
    const uint32_t n = uint32_t(in.left);
    const Block from(in.at, n), packed(lz4_most(n));
    std::vector<uint32_t> table(LZ4_TABLE);
    const uint32_t made = lz4_pack(from.at(), n, packed.at(), table.data());
    LAW(made <= lz4_most(n), "a block of %u bytes for %u", made, n);
    std::vector<uint8_t> back;
    LAW(simple(packed.at(), made, n, back) && !memcmp(back.data(), from.at(), n), "12.3: packed and unpacked it is something else");
    unpacks(packed.at(), made, n, cut, cuts);
    return 0;
}
