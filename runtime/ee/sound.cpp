#include "sound.h"
#include "disc.h"
#include "flow.h"
#include "region.h"
#include "speech.h"
#include "system.h"

#include <kernel.h>
#include <loadfile.h>
#include <malloc.h>
#include <stddef.h>
#include <sifrpc.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// Weak: a build without the modules in modules.S is silent, not broken.
extern "C" [[gnu::weak]] u8 libsd_start[], libsd_end[], voices_start[], voices_end[];

// With names of their own, so that tools/sound_check.py finds them in memory.
Mixer sound_mixer;
alignas(64) VoicesOrder sound_order;
Around sound_around;
Music sound_music;
static_assert(sizeof(Sounding) == 68 && offsetof(Sounding, left) == 52 && offsetof(Mixer, start) == 1768); // it counts on these
static_assert(sizeof(Going) == 72 && offsetof(Around, start) == 72 * GOING + 24);

namespace {

constexpr int TRIES = 2000;      // about a second for the driver to appear
constexpr float LONGEST = 0.25f; // of a frame; more was a pause
constexpr u32 PIECE = 64 << 10, MOST_TABLE = 256 << 10;
static_assert(SECTOR == BANK_SECTOR && PIECE % UPLOAD_BYTES == 0 && PIECE % SECTOR == 0);
constexpr u32 IDLE = 8000;       // microseconds between orders while a file is waited for

bool ready;
volatile bool sending; // cleared by the interrupt that says the driver is done
volatile u32 answered; // when that was
bool asked;            // the last answer has not been looked at yet
SifRpcClientData_t driver;
SoundRecord table[SOUNDS];
Ear ear;
Noise noises[NOISES];
u32 before;
alignas(64) VoicesAnswer answer;
Listener listener;
Bank bank;  // of a file of version 2
u32 sector; // where that is
VoicesUpload *part;
Hears here{-1, {}, false, false, 1.0f}; // where the player is, for the music
int wanted = -1;                       // the piece that belongs there
u32 turned;                            // when the music went on last
alignas(64) u8 stage[MUSIC_RING_STAGE];

bool module(u8 *start, u8 *end) {
    if (start == end) return false;
    int result = 1;
    return SifExecModuleBuffer(start, static_cast<u32>(end - start), 0, nullptr, &result) >= 0 && (result & 3) != 1; // 1: did not stay
}

bool call(int function, void *data, int size) {
    answer.result = -1;
    return sceSifCallRpc(&driver, function, 0, data, size, &answer, sizeof answer, nullptr, nullptr) >= 0 && answer.result == 0;
}

const char *begin_driver() {
    if (!module(libsd_start, libsd_end) || !module(voices_start, voices_end)) return "sounds: no driver";
    for (int i = 0; !driver.server; ++i) {
        if (i == TRIES || sceSifBindRpc(&driver, VOICES_ID, 0) < 0) return "sounds: the driver does not answer";
        if (!driver.server) for (u32 from = cycles(); cycles() - from < 500 * EE_MHZ;) {}
    }
    if (!call(VOICES_START, nullptr, 0)) return "sounds: the SPU2 does not start";
    part = static_cast<VoicesUpload *>(memalign(64, sizeof(VoicesUpload) + 48));
    static_assert((sizeof(VoicesUpload) + 48) % 64 == 0);
    return part ? nullptr : "sounds: out of memory";
}

// `to`: bytes in the SPU2. No order may be on its way.
bool upload(u32 to, const u8 *data, u32 bytes) {
    part->address = to;
    part->bytes = bytes;
    memcpy(part->data, data, bytes);
    return call(VOICES_UPLOAD, part, sizeof *part);
}

const char *begin(const SoundHeader *file, u32 size) {
    if (const char *problem = sounds_check(file, size)) return problem;
    if (const char *problem = begin_driver()) return problem;
    const u8 *data = reinterpret_cast<const u8 *>(file) + file->data_offset;
    for (u32 done = 0; done < file->data_bytes; done += UPLOAD_BYTES) {
        const u32 left = file->data_bytes - done;
        if (!upload(SPU_FIRST + done, data + done, left < UPLOAD_BYTES ? left : static_cast<u32>(UPLOAD_BYTES))) return "sounds: the SPU2 did not take them";
    }
    memcpy(table, sounds_table(file), sizeof table);
    return nullptr;
}

void sent(void *) {
    answered = cycles();
    sending = false;
}

void answers() {
    static u32 before_that;
    speech_answer(answer, answered);
    stream_answer(sound_music.stream, answer.at[1], static_cast<float>(answered - before_that) / (EE_MHZ * 1e6f));
    before_that = answered;
    asked = false;
}

// Music takes what the disc and the order have left.
void play_music() {
    const u32 now = cycles();
    const float dt = static_cast<float>(now - turned) / (EE_MHZ * 1e6f);
    turned = now;
    reads_pass(disc_queue(), dt);
    if (!bank.music.tune_count) {
        sound_order.stream[1] = {};
        return;
    }
    music_step(sound_music, bank.music, here, wanted, sector, dt < LONGEST ? dt : LONGEST);
    const Stream &s = sound_music.stream;
    if (here.place >= 0 && wanted == sound_music.tune && sound_music.level > 0.0f && s.active && s.known && s.head.rate) {
        const u32 bytes_ahead = s.read > s.heard ? s.read - s.heard : 0;
        const u32 ahead_us = static_cast<u32>(static_cast<float>(bytes_ahead) * 1.75e6f / static_cast<float>(s.head.rate));
        if (ahead_us < flow.music_least_us) flow.music_least_us = ahead_us;
    }
    disc_turn();
    static u32 since;
    const bool was = sound_music.stream.reading;
    const bool deferred = stream_turn(sound_music.stream, disc_queue(), READ_MUSIC, here.place >= 0);
    if (was && !sound_music.stream.reading && !deferred && (now - since) / EE_MHZ > flow.music_read_us) flow.music_read_us = (now - since) / EE_MHZ;
    if (sound_music.stream.reading && !was) {
        since = now;
        flow.music_reads = flow.music_reads + 1;
    }
    disc_turn();
    music_order(sound_order, sound_music, here.loud);
    flow.tune = sound_music.tune;
    flow.starved = sound_music.starvings;
    flow.music_failed = sound_music.stream.failed;
    flow.music_level = static_cast<u32>(sound_music.level * 100.0f);
}

void send() {
    if (sending) return; // the driver is behind; what begins now waits for the next frame
    if (asked) answers();
    mix_order(sound_mixer, table, sound_order.set);
    if (bank.file) around_order(sound_around, sound_mixer, sound_order.set);
    speech_order(sound_order, listener);
    play_music();
    const u32 size = sound_order.bytes ? sizeof sound_order : offsetof(VoicesOrder, data);
    sending = true;
    if (sceSifCallRpc(&driver, VOICES_ORDER, SIF_RPC_M_NOWAIT, &sound_order, static_cast<int>(size), &answer, sizeof answer, sent, nullptr) < 0) {
        sending = false;
        return;
    }
    asked = true;
    mix_sent(sound_mixer);
    around_sent(sound_around);
    speech_sent();
    stream_sent(sound_music.stream);
}

// Seconds since the last frame.
float passed() {
    const u32 now = cycles();
    const float dt = static_cast<float>(now - before) / (EE_MHZ * 1e6f);
    before = now;
    return dt;
}

void play(const Noise *list, int count, const Listener &l, bool fire) {
    const float dt = passed();
    mix(sound_mixer, table, list, count, l, fire, dt < LONGEST ? dt : LONGEST);
    listener = l;
    send();
}

// While a file is waited for there are no frames, and a line goes on.
void idle() {
    static u32 last;
    if (cycles() - last < IDLE * EE_MHZ) return;
    last = cycles();
    send();
}

// Waits for the order that is on its way, and takes its answer: the next one overwrites it.
void settle() {
    for (u32 from = cycles(); sending && cycles() - from < 20000 * EE_MHZ;) {}
    if (asked && !sending) answers();
}

// Reads a part of the bank and gives it to the SPU2. `head` gets what must stay, `memory` has PIECE bytes. Speech goes on.
const char *take(u32 number, void *head, void *memory) {
    const BankPart &p = bank.parts[number];
    if (!disc_read_sectors(sector + p.first, p.data, head)) return "sounds: cannot be read";
    if (const char *problem = bank_take(bank, number, head)) return problem;
    const auto *takes = static_cast<const BankTake *>(head);
    const u8 *data = static_cast<const u8 *>(memory);
    for (u32 done = 0; done < p.bytes; done += PIECE) {
        const u32 bytes = p.bytes - done < PIECE ? p.bytes - done : PIECE;
        if (!disc_read_sectors(sector + p.first + p.data + done / SECTOR, (bytes + SECTOR - 1) / SECTOR, memory)) return "sounds: cannot be read";
        if (const char *problem = bank_blocks(bank, takes, p.takes, done, data, bytes)) return problem;
        for (u32 at = 0; at < bytes; at += UPLOAD_BYTES) {
            if (ready) idle(), settle();
            disc_meanwhile_tick(); // keep the loading emblem turning during sound uploads (#53.2)
            if (sending || !upload(bank.from[number != 0] + done + at, data + at, bytes - at < UPLOAD_BYTES ? bytes - at : static_cast<u32>(UPLOAD_BYTES))) return "sounds: the SPU2 did not take them";
        }
    }
    return nullptr;
}

// A file of version 2: the table and the recordings for everywhere.
const char *begin_bank(u32 sectors, u32 size) {
    if (sectors == 0 || sectors > size / SECTOR || sectors > MOST_TABLE / SECTOR) return "sounds: table out of range";
    void *file = memalign(64, sectors * SECTOR); // these two stay
    if (!file || !disc_read_sectors(sector, sectors, file)) return "sounds: cannot be read";
    if (const char *problem = bank_open(bank, file, sectors * SECTOR, size)) return problem;
    void *head = memalign(64, (bank.parts[0].data + 1) * SECTOR), *memory = memalign(64, PIECE);
    if (!head || !memory) return "sounds: out of memory";
    const char *problem = begin_driver();
    if (!problem) problem = take(0, head, memory);
    free(memory);
    return problem;
}

} // namespace

bool sound_start() {
    u32 size = 0;
    if (ready || !disc_find("SOUNDS.DAT", &sector, &size)) return ready;
    const char *problem = nullptr;
    auto *first = static_cast<BankHeader *>(memalign(64, BANK_SECTOR));
    if (!first || !disc_read_sectors(sector, 1, first)) problem = "sounds: cannot be read";
    else if (first->version == 2) problem = begin_bank(first->table, size);
    else {
        void *file = disc_read("SOUNDS.DAT", &size);
        problem = file ? begin(static_cast<const SoundHeader *>(file), size) : "sounds: cannot be read";
        free(file);
    }
    free(first);
    if (problem) printf("%s\n", problem);
    ear_start(ear);
    mix_start(sound_mixer);
    around_start(sound_around);
    music_start(sound_music, stage, MUSIC_SLOTS);
    flow.music_least_us = bank.music.tune_count ? 0xffffffffu : 0;
    before = turned = cycles();
    if (problem) return false;
    speech_start();
    disc_meanwhile(idle);
    return ready = true;
}

void sound_room(u32 number) {
    if (!ready || !bank.file || number >= bank.file->rooms) return;
    const BankPart &p = bank.parts[number + 1];
    if (p.data == 0) return;
    void *head = region_take(p.data * SECTOR); // stays
    const u32 mark = region_mark();
    void *memory = head ? region_take(PIECE) : nullptr;
    const char *problem = "sounds: a room's do not fit in memory";
    if (memory) problem = take(number + 1, head, memory);
    region_back(mark);
    if (!problem) return;
    printf("%s\n", problem);
    bank_leave(bank);
    around_start(sound_around);
}

void sound_update(const Combat &c, const Listener &l) {
    if (ready) play(noises, hear(ear, c, noises), l, c.count > 0);
}

void sound_play(const Happening *list, int count, const Listener &l, const There &there) {
    if (!ready) return;
    if (bank.file) {
        const float dt = passed();
        mix_step(sound_mixer, l, dt); // all of it: while a room was read, a door has rung on to its end
        for (int i = 0; i < count; ++i) bank_play(bank, sound_mixer, l, list[i]);
        around_step(sound_around, bank, sound_mixer, l, dt, !speech_done(), there);
        listener = l;
        return send();
    }
    static uint32_t step;
    int n = 0;
    for (int i = 0; i < count && n < NOISES; ++i) n += noise_of(list[i], step, noises[n]);
    play(noises, n, l, false);
}

void sound_here(const Hears &h) {
    static u32 last;
    const u32 now = cycles();
    const float dt = static_cast<float>(now - last) / (EE_MHZ * 1e6f);
    last = now;
    here = h;
    if (ready && bank.music.tune_count) wanted = music_choose(sound_music, bank.music, h, dt < LONGEST ? dt : LONGEST);
}
void sound_loud(float effects) { sound_mixer.loud = effects; }

void sound_silence() {
    here.place = -1; // the music goes down while the disc is wanted for something else
    if (!ready) return;
    ear_start(ear);
    mix_silence(sound_mixer, bank.file ? bank.from[1] : 0);
    bank_leave(bank);
    around_start(sound_around);
    // Reading a room takes long: wait for the order before, so that this one goes out now.
    for (u32 from = cycles(); sending && cycles() - from < 20000 * EE_MHZ;) {}
    send();
}

bool sound_ready() { return ready; }

void sound_film_begin() {
    if (!ready) return;
    speech_stop();
    stream_stop(sound_music.stream);
    reads_drop(disc_queue(), READ_SPEECH);
    reads_drop(disc_queue(), READ_MUSIC);
    settle();
    disc_meanwhile(nullptr);
}

bool sound_film_poll(VoicesAnswer &out) {
    if (!ready || sending || !asked) return false;
    out = answer;
    asked = false;
    return true;
}

bool sound_film_can_send() { return ready && !sending; }

bool sound_film_send(const VoicesOrder &order) {
    if (!ready || sending) return false;
    memcpy(&sound_order, &order, sizeof sound_order);
    const u32 size = sound_order.bytes ? sizeof sound_order : offsetof(VoicesOrder, data);
    sending = true;
    if (sceSifCallRpc(&driver, VOICES_ORDER, SIF_RPC_M_NOWAIT, &sound_order, static_cast<int>(size), &answer, sizeof answer, sent, nullptr) < 0) {
        sending = false;
        return false;
    }
    asked = true;
    return true;
}

void sound_film_end(bool send_stop) {
    if (!ready) return;
    settle();
    if (send_stop) {
        memset(&sound_order, 0, sizeof sound_order);
        for (int i = 0; i < STREAMS; ++i) {
            sound_order.stream[i].stop = 1;
            sound_order.stream[i].pitch = 0;
        }
        sending = true;
        if (sceSifCallRpc(&driver, VOICES_ORDER, SIF_RPC_M_NOWAIT, &sound_order, static_cast<int>(offsetof(VoicesOrder, data)), &answer, sizeof answer, sent, nullptr) >= 0) {
            asked = true;
            settle();
        } else {
            sending = false;
        }
    }
    speech_after_film();
    music_after_film(sound_music, disc_queue());
    wanted = -1;
    before = turned = cycles();
    disc_meanwhile(idle);
}
