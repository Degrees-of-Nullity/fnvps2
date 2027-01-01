#include "speech.h"
#include "disc.h"
#include "flow.h"
#include "music.h"
#include "stream.h"
#include "system.h"

#include <kernel.h>
#include <malloc.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>

namespace {

static_assert(offsetof(VoicesOrder, data) % 64 == 0 && sizeof(VoicesOrder) % 64 == 0 && sizeof(VoicesAnswer) == 64);

Stream stream;
alignas(64) u8 stage[STREAM_STAGE];
u32 *table; // where each clip begins, from the start of the file; one more than there are clips
u32 clips, file_sector, file_size;
// Of the line.
float place[3], level;
bool placed;
u32 before;             // when the last answer came
u32 wished, began, asked; // when, in cycles
bool was_begun, was_reading;
bool for_line; // the story asked for this voice: what is left of it is told

const char *open_file() {
    u32 size;
    if (!disc_find("SPEECH.DAT", &file_sector, &size)) return nullptr; // a disc without speech
    if (!disc_read_sectors(file_sector, 1, stage)) return "speech: cannot be read";
    const auto *head = reinterpret_cast<const SpeechHeader *>(stage);
    const u32 sectors = head->table;
    if (sectors == 0 || sectors > size / SECTOR) return "speech: table out of range";
    auto *file = static_cast<u8 *>(memalign(64, sectors * SECTOR));
    if (!file) return "speech: out of memory";
    const char *problem = "speech: cannot be read";
    if (disc_read_sectors(file_sector, sectors, file)) {
        head = reinterpret_cast<const SpeechHeader *>(file);
        problem = speech_check(head, sectors * SECTOR, size);
    }
    if (problem) {
        free(file);
        return problem;
    }
    table = reinterpret_cast<u32 *>(file + sizeof(SpeechHeader));
    clips = head->clips;
    file_size = size;
    return nullptr;
}

void most(volatile u32 &v, u32 now) {
    if (now > v) v = now;
}

void turn() {
    disc_turn();
    stream_turn(stream, disc_queue(), READ_SPEECH);
    disc_turn(); // what is wanted now begins at once
    if (stream.reading && !was_reading) asked = cycles();
    if (!stream.reading && was_reading) most(flow.read_us, (cycles() - asked) / EE_MHZ);
    was_reading = stream.reading;
}

} // namespace

void *speech_acts(u32 *size) {
    if (!table || table[clips] * SECTOR >= file_size) return nullptr;
    *size = file_size - table[clips] * SECTOR;
    const u32 sectors = (*size + SECTOR - 1) / SECTOR;
    void *acts = memalign(64, sectors * SECTOR);
    if (acts && disc_read_sectors(file_sector + table[clips], sectors, acts)) return acts;
    free(acts);
    return nullptr;
}

void speech_start() {
    stream.stage = stage, stream.piece = STREAM_PIECE, stream.ring = STREAM_RING;
    if (const char *problem = open_file()) printf("%s\n", problem);
    flow.clips = clips;
}

static bool speak(u32 clip, const float *at, float loud) {
    if (clip >= clips) return false;
    stream_play(stream, clip, file_sector + table[clip], table[clip + 1] - table[clip]);
    placed = at != nullptr;
    for (int i = 0; i < 3; ++i) place[i] = at ? at[i] : 0.0f;
    level = loud;
    wished = cycles();
    was_begun = false;
    flow.lines = flow.lines + 1;
    flow.active = 1;
    volatile u32 *const line[] = {&flow.read_us, &flow.wait_us, &flow.uneven, &flow.last_us, &flow.begin_us};
    for (volatile u32 *v : line) *v = 0;
    return true;
}

bool speech_play(u32 clip, const float *at, float loud) {
    for_line = false;
    return speak(clip, at, loud);
}
bool speech_ask(u32 clip, const float *at, float loud) { return for_line = speak(clip, at, loud); }

void speech_stop() { stream_stop(stream); }
bool speech_done() { return !stream.active; }
float speech_mouth() { return stream_mouth(stream); }
float speech_left() { return for_line ? stream_left(stream) : 0.0f; }

void speech_answer(const VoicesAnswer &a, u32 when) {
    const u32 passed = when - before, heard = stream.heard;
    const bool even = stream.begun && !stream.order.start && !stream.still && !stream.order.held && heard > 0;
    before = when;
    stream_answer(stream, a.at[0], static_cast<float>(passed) / (EE_MHZ * 1e6f));
    if (even && stream.active) {
        const int off = static_cast<int>(stream.heard - heard) - static_cast<int>(static_cast<float>(passed / EE_MHZ) * 1e-6f * static_cast<float>(stream.head.rate) * (16.0f / 28.0f));
        most(flow.uneven, static_cast<u32>(off < 0 ? -off : off));
        most(flow.wait_us, passed / EE_MHZ);
    }
    if (flow.active && !stream.active) {
        flow.active = 0;
        if (was_begun) flow.last_us = (when - began) / EE_MHZ;
    }
    flow.orders = flow.orders + 1;
    flow.at = a.at[0];
    flow.sent = stream.sent;
    flow.heard = stream.heard;
    flow.bytes = stream.head.bytes;
    flow.rate = stream.head.rate;
    flow.held = stream.held;
    flow.lost = stream.lost;
    flow.failed = stream.failed;
    if (stream.head.rate) flow.least_us = static_cast<u32>(static_cast<float>(stream.least) * 1.75e6f / static_cast<float>(stream.head.rate));
}

void speech_order(VoicesOrder &o, const Listener &l) {
    turn();
    float sides[2] = {0.70710678f, 0.70710678f};
    if (placed) loudness(l, place, sides);
    for (float &s : sides) s *= level;
    speech_order(o, stream, sides);
}

void speech_sent() {
    stream_sent(stream);
    if (!stream.begun || was_begun) return;
    was_begun = true;
    began = cycles();
    flow.begin_us = (began - wished) / EE_MHZ;
}

void speech_after_film() {
    stream_after_film(stream, disc_queue(), READ_SPEECH);
    was_begun = was_reading = false;
    flow.active = 0;
}
