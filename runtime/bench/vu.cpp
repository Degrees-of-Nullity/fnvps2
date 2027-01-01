// VIF1, VU1 with the engine's own program, DMA chains, and the bus shared with the EE.
#include "words.h"
#include "writer.h"

extern "C" uint32_t World_CodeStart[] __attribute__((section(".vudata")));
extern "C" uint32_t World_CodeEnd[] __attribute__((section(".vudata")));

namespace {

const float WHITE[3] = {1, 1, 1}, TINT[3] = {0.9f, 0.8f, 0.7f};
constexpr u32 BATCHES = 256;
Packet full, small, full_seen;

enum class Between { NOTHING, MATRIX, TEXTURE };

void batches(const char *id, Packet packet, const float *tint, bool run = true, Between between = Between::NOTHING) {
    // Its own copy, so that taking MSCAL out does not change the others.
    auto *copy = reinterpret_cast<u32 *>(arena + 0x80000);
    memcpy(copy, packet.data, packet.qwords * 16);
    if (!run) for (u32 i = packet.qwords * 4; i-- > 0;) if (copy[i] == (MSCAL | PACKED_PROGRAM)) { copy[i] = NOP; break; }
    Words w(arena + 0x100000);
    w.constants(tint);
    for (u32 i = 0; i < BATCHES; ++i) {
        if (between == Between::MATRIX) w.constants(tint);
        if (between == Between::TEXTURE) w.registers({0, gs::TEXFLUSH});
        w.ref(copy, packet.qwords);
    }
    w.finish();
    measure(id, RUNS, [&] { return chain_time(w.start); });
}

} // namespace

void program_load() {
    const u32 pairs = static_cast<u32>(World_CodeEnd - World_CodeStart) / 2;
    Words w(arena);
    program_build(reinterpret_cast<uint32_t *>(w.start), World_CodeStart, pairs);
    // program_build() ends the chain itself; FINISH needs one more.
    w.p = w.start + 4 * ((w.start[0] & 0xffff) + 1);
    w.finish();
    chain_time(w.start);
}

u32 walk(const u8 *memory, u32 bytes, u32 step) {
    u32 sum = 0;
    const u32 from = cycles();
    for (const u8 *p = memory, *end = memory + bytes; p < end; p += step) sum += *reinterpret_cast<const volatile u32 *>(p);
    const u32 took = cycles() - from;
    asm volatile("" : : "r"(sum));
    return took;
}

void vu_tests() {
    program_load();
    { List l; environment(l, {}); l.send(); }
    // Packets as in a file. The first two lie beyond the limits, so VU1 marks every triangle "do not draw"; those of the third are smaller than a pixel.
    constexpr float STEP = 1.0f / 8192.0f;
    Packet made[3];
    for (u32 i = 0; i < 3; ++i) {
        const RoomBatch b{0, 0x10000 + i * 0x1000, i == 1 ? 24u : 72u, 256, {0, 0, 0}, STEP, {i < 2 ? 3.0f : 0.0f, 0, 0}, 0};
        memset(arena + b.packet, 0, 0x1000);
        packet_ready(arena, b, false);
        auto *words = const_cast<uint32_t *>(packet_of(arena, b));
        auto *place = reinterpret_cast<int16_t *>(words + PACKET_PLACES);
        for (u32 k = 0; k < b.count; ++k) {
            *place++ = static_cast<int16_t>(i < 2 ? 12288 : k % 3 == 1 ? 18 : 16);
            *place++ = k % 3 == 2 ? 18 : 16;
            *place++ = 0;
            words[packet_colors(b.count) + k] = 0x80646464;
        }
        made[i] = batch_packet(arena, b);
    }
    full = made[0];
    small = made[1];
    full_seen = made[2];

    // V: 256 batches. 72 and 24 vertices give the cost of a triangle and of a batch.
    batches("V01", full, WHITE);
    batches("V02", small, WHITE);
    batches("V03", full, TINT);
    batches("V04", small, TINT);
    batches("V05", full, WHITE, false); // unpacked, not run
    batches("V06", small, WHITE, false);
    batches("V07", full_seen, WHITE);
    batches("V08", full, WHITE, true, Between::MATRIX);
    batches("V09", full, WHITE, true, Between::TEXTURE);

    // D: the same 1,024 quadwords in one piece, behind a tag each, and referred to 2 KiB apart.
    Words one(arena + 0x100000);
    one.open();
    for (int i = 0; i < 4096; ++i) one.word(NOP);
    one.close();
    one.finish();
    measure("D01", RUNS, [&] { return chain_time(one.start); });
    Words tags(arena + 0x100000);
    for (int i = 0; i < 1024; ++i) { tags.open(); for (int k = 0; k < 4; ++k) tags.word(NOP); tags.close(); }
    tags.finish();
    measure("D02", RUNS, [&] { return chain_time(tags.start); });
    memset(arena + 0x200000, 0, 0x200000);
    Words refs(arena + 0x100000);
    for (u32 i = 0; i < 1024; ++i) refs.ref(arena + 0x200000 + i * 2048, 1);
    refs.finish();
    measure("D03", RUNS, [&] { return chain_time(refs.start); });

    // S: 4 MiB for VIF1 while the EE reads memory, line by line. The chain alone, the EE beside it, the
    // chain beside the EE, the EE alone.
    Words big(arena + 0x100000);
    for (int i = 0; i < 4; ++i) big.ref(arena + 0x200000, 0xffff);
    big.finish();
    measure("S01", RUNS, [&] { return chain_time(big.start); });
    auto both = [&](bool ask_chain) {
        FlushCache(0);
        const int on = DIntr();
        arm_finish();
        *reinterpret_cast<volatile u32 *>(0x10009020) = 0;
        *reinterpret_cast<volatile u32 *>(0x10009030) = reinterpret_cast<u32>(big.start);
        asm volatile("sync.l");
        const u32 from = cycles();
        *reinterpret_cast<volatile u32 *>(0x10009000) = 0x105;
        u32 took = walk(arena + 0x200000, 0x20000, 64);
        if (ask_chain) while (!(*reinterpret_cast<volatile u32 *>(0x12001000) & 2)) walk(arena + 0x220000, 0x1000, 64);
        else wait_finish(from);
        if (ask_chain) took = cycles() - from;
        if (on) EIntr();
        return took;
    };
    measure("S02", RUNS, [&] { return both(false); });
    measure("S03", RUNS, [&] { return both(true); });
    measure("S04", RUNS, [] {
        FlushCache(0);
        const int on = DIntr();
        const u32 took = walk(arena + 0x200000, 0x20000, 64);
        if (on) EIntr();
        return took;
    });
}
