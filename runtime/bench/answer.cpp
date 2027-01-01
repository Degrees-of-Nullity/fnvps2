// Does VU1 compute what world.vsm means, and how late are its results? docs/vu1.md assumes the answers.
#include "words.h"

extern "C" uint32_t Probe_CodeStart[] __attribute__((section(".vudata")));
extern "C" uint32_t Probe_CodeEnd[] __attribute__((section(".vudata")));
extern "C" uint32_t Probe_Chain[] __attribute__((section(".vudata")));
extern "C" uint32_t Probe_Free[] __attribute__((section(".vudata")));
extern "C" uint32_t Probe_Load[] __attribute__((section(".vudata")));
extern "C" const u32 answers[]; // tools/bench.py data

namespace {

constexpr u32 PROBE = 512, CALLS = 64; // where the probes lie, in pairs; runs of one in a chain
constexpr u32 OUTPUT = 218;            // of world.vsm, from TOP

volatile u32 *vu_memory(u32 quadword) { return reinterpret_cast<volatile u32 *>(0x1100c000 + quadword * 16); } // only while VU1 rests

u32 place(const uint32_t *code) { return PROBE + static_cast<u32>(code - Probe_CodeStart) / 2; }

void unpack(Words &w, u32 address, const u32 *from, u32 qwords) {
    w.open();
    w.word(NOP); w.word(NOP); w.word(address & 0x8000 ? NOP : FLUSHE);
    w.word(0x6c000000 | qwords << 16 | address);
    for (u32 i = 0; i < qwords * 4; ++i) w.word(from[i]);
    w.close();
}

void call(Words &w, u32 pair, u32 times) {
    w.open();
    for (u32 i = 0; i < times; ++i) w.word(MSCAL | pair);
    w.close();
}

void load_probes() {
    Words w(arena);
    const u32 pairs = static_cast<u32>(Probe_CodeEnd - Probe_CodeStart) / 2;
    for (u32 at = 0; at < pairs; at += 128) {
        const u32 n = pairs - at < 128 ? pairs - at : 128;
        w.open();
        w.word(NOP); w.word(NOP); w.word(FLUSHE);
        w.word(0x4a000000 | n << 16 | (PROBE + at));
        for (u32 i = 0; i < n * 2; ++i) w.word(Probe_CodeStart[at * 2 + i]);
        w.close();
    }
    const u32 numbers[8] = {0x40000000, 0x40000000, 0x40000000, 0x40000000, 0x40800000, 0x40800000, 0x40800000, 0x40800000};
    unpack(w, 958, numbers, 2);
    w.finish();
    chain_time(w.start);
}

// The first distance from which on the new value is read; 99 if some reading is neither the old nor the new one.
u32 first_new(u32 quadword, int count, u32 old, u32 now) {
    int first = count + 1;
    for (int k = count; k > 0; --k) {
        const u32 got = *vu_memory(quadword + static_cast<u32>(k) - 1);
        if (got == now && first == k + 1) first = k;
        else if (got != old && got != now) return 99;
    }
    return static_cast<u32>(first);
}

struct Compared { u32 words = 0, different = 0, wrong = 0, most = 0; };

u32 apart(u32 a, u32 b) { return a > b ? a - b : b - a; }

// `tolerance`: a console need not round as the model does, and far from the origin a last bit grows; a wrong register, an
// old Q or an old flag gives far more than that.
void compare(Compared &c, u32 got, u32 want, u32 tolerance) {
    const u32 d = apart(got, want);
    ++c.words;
    c.different += d != 0;
    c.wrong += d > tolerance;
    if (d > c.most) c.most = d;
}

} // namespace

void answer_tests() {
    { List l; environment(l, {}); l.send(); }
    program_load();
    load_probes();

    // Q, MAC and clip flags: after how many pairs is the new value read?
    u32 q[RUNS], mac[RUNS], clip[RUNS];
    progress("A01");
    for (int run = 0; run < RUNS; ++run) {
        Words w(arena);
        call(w, PROBE, 1);
        w.finish();
        for (u32 i = 960; i < 988; ++i) *vu_memory(i) = 0xdead;
        chain_time(w.start);
        q[run] = first_new(960, 12, 0x3f000000, 0x3e800000);
        mac[run] = first_new(972, 8, 0, 15);
        clip[run] = first_new(980, 8, 0, 0x15);
    }
    record_sorted("A01", q, RUNS);
    record_sorted("A02", mac, RUNS);
    record_sorted("A03", clip, RUNS);

    // Waiting for a sum and for a load: 128 pairs that need each other, that do not, and 64 loads with a sum.
    const uint32_t *const code[3] = {Probe_Chain, Probe_Free, Probe_Load};
    const char *const name[3] = {"A04", "A05", "A06"};
    for (int i = 0; i < 3; ++i) {
        Words w(arena);
        call(w, place(code[i]), CALLS);
        w.finish();
        measure(name[i], RUNS, [&] { return chain_time(w.start); });
    }

    // The engine's program on batches of every size, against results from the PC. TOP changes with every start.
    progress("A11");
    program_load();
    Compared texture, colour, position, bits; // bits: the GIF tag and "do not draw"
    const u32 *p = answers + 4;
    u32 top = VU_BASE;
    for (u32 batches = answers[0]; batches; --batches) {
        const u32 n = *p;
        p += 4;
        const u32 *constants = p, *input = constants + 32, *want = input + 4 * 3 * n;
        p = want + 4 * 3 * n;
        Words w(arena);
        unpack(w, 0, constants, 8);
        const u32 tag[4] = {n | 1 << 15, 0x30000000, 0x512, 0};
        unpack(w, 0x8000, tag, 1);
        for (u32 kind = 0; kind < 3; ++kind) unpack(w, 0x8001 + 72 * kind, input + 4 * n * kind, n);
        for (u32 i = 0; i <= 3 * n; ++i) for (u32 k = 0; k < 4; ++k) vu_memory(top + OUTPUT + i)[k] = 0xdeadbeef;
        call(w, 0, 1);
        w.finish();
        chain_time(w.start);
        for (u32 k = 0; k < 4; ++k) compare(bits, vu_memory(top + OUTPUT)[k], tag[k], 0);
        for (u32 i = 0; i < n; ++i, want += 12) {
            const volatile u32 *got = vu_memory(top + OUTPUT + 1 + 3 * i);
            for (u32 k = 4; k < 8; ++k) compare(colour, got[k], want[k], 1);
            compare(bits, got[11] >> 15 & 1, want[11] & 1, 0);
            if (want[11] & 2) continue; // outside: near w = 0 rounding decides everything
            for (u32 k = 0; k < 3; ++k) compare(texture, got[k], want[k], 1 << 15); // 0.4%
            for (u32 k = 8; k < 11; ++k) compare(position, got[k], want[k], 32); // two pixels
        }
        top = 2 * VU_BASE + VU_OFFSET - top;
    }
    record("A11", texture.wrong, texture.different, texture.most);
    record("A12", colour.wrong, colour.different, colour.most);
    record("A13", position.wrong, position.different, position.most);
    record("A14", bits.wrong, bits.different, bits.most);
    record("A15", texture.words, colour.words, bits.words);
}
