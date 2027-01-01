// Every reader of a file: what its check lets through must be usable for some steps. The first byte says which file is damaged, the second how
// it is used, the rest where the damage is.
#include "fuzz.h"
#include "../converter/crates/corecheck/src/shim_laws.cpp"

#include "around.h"
#include "land.h"
#include "loads.h"
#include "text.h"

extern "C" const char *playing_check(const void *story, uint32_t size);
extern "C" const char *playing_check_acts(const void *acts, uint32_t size);

namespace {

// Whether the model of VU1 can count with the corners: they lie in the boxes of their batches. The console draws some wrong triangles for a box as large as a world, and goes on.
bool near_by(const RoomBatch *b, uint32_t count) {
    for (uint32_t i = 0; i < count; ++i)
        for (int k = 0; k < 3; ++k) if (!(b[i].min[k] > -1e6f && b[i].max[k] < 1e6f)) return false;
    return true;
}

// As ee/renderer.cpp makes the chain of a picture, and as VU1 takes it apart.
void drawn(const RoomHeader *room, const ModelHeader *things, const ActorHeader *const *cast, uint32_t cast_count, const Scene &scene, const float *origin) {
    static Block *const models = block_of("MODELS.DAT");
    static std::vector<Drawn> out(200000);
    static Flat flat[MAX_QUADS];
    if (!near_by(room_table<RoomBatch>(room, room->batch_offset), room->batches) || (things && !near_by(model_table<RoomBatch>(things, things->batch_offset), things->batches))) return;
    LawFiles files{room, models->as<ModelHeader>(), things, {}, cast_count, {}, nullptr, 0};
    for (uint32_t i = 0; i < cast_count; ++i) files.cast[i] = cast[i];
    if (origin) memcpy(files.origin, origin, 12);
    uint32_t count = 0, changes = 0;
    Use use;
    const char *problem = nullptr;
    // Only room for the longest chain that the engine believes possible.
    law_draw(&files, &scene, false, true, 1u << 20, out.data(), int(out.size()), flat, &count, &changes, &use, &problem);
    // A damaged file may give a wrong picture: something may stand where no screen is. It may not give broken packets.
    // (The first complaint is the one that is told, so behind such a one a broken packet goes unseen.)
    LAW(!problem || strstr(problem, "does not fit in"), "a picture of an accepted file: %s", problem);
    LAW(use.words <= use.bound, "2.1: %u words in a chain for %u", use.words, use.bound);
}

void show(Playing *p) {
    if (p->game.travels || !p->game.room) return;
    // Everybody in the cast needs a file, also who is not here: law_draw makes the packets of all.
    const ActorHeader *any = p->game.behind.body.file, *cast[MAX_ACTORS];
    for (const play::Walker &w : p->game.people.list) any = any ? any : w.file;
    for (uint32_t i = 0; i < MAX_ACTORS; ++i) {
        const ActorHeader *own = i < play::PEOPLE ? p->game.people.list[i].who ? p->game.people.list[i].file : nullptr : p->game.behind.body.file;
        cast[i] = own ? own : any;
    }
    float origin[3] = {};
    if (p->game.land) memcpy(origin, land_pieces(p->land_file)[p->land.now].origin, 12);
    drawn(p->game.room, p->game.models, cast, any ? MAX_ACTORS : 0, p->scene, origin);
}

// Some steps in a game with these files. `how`: where, and what the player does there.
void used(const Set &files, uint8_t how, bool yard) {
    using play::Errand;
    static const Errand hall[] = {{Errand::USE, 1000, 0}}, outside[] = {{Errand::PUT, 91, 0}, {Errand::GO, 92, 0}, {Errand::USE, 92, 0}};
    Playing *p = files.game(yard ? outside : hall, yard ? 3 : 0);
    const Input push{how & 1 ? 0.5f : -0.5f, 1, how & 2 ? 0.8f : -0.4f, how & 4 ? 0.3f : 0, uint16_t(how & 8 ? BUTTON_R1 : 0), 0};
    for (int i = 0; i < 16; ++i) {
        playing_mouth(p, i % 4 * 0.3f);
        Input in = push;
        if (how & 16 && i == 6) in.pressed = BUTTON_R2; // from behind
        if (how & 32 && i == 9) in.pressed = BUTTON_CROSS;
        if (how & 64 && i == 12) in.pressed = BUTTON_SELECT;
        if (p->game.aims && i > 9) in.pressed = i == 10 ? BUTTON_L2 : i % 2 ? BUTTON_R1 : BUTTON_CROSS;
        const char *wrong = playing_step(p, yard && i < 8 ? nullptr : &in, files.font, PICTURE);
        if (wrong) break; // it says so, and the console stops with that
        for (const float v : p->game.me.feet) LAW(v - v == 0, "the player is nowhere");
    }
    if (!p->wrong) show(p);
    playing_free(p);
}

void sounds(const Block &f) {
    if (sounds_check(f.as<SoundHeader>(), f.size)) return;
    Mixer m;
    mix_start(m);
    const Listener l{{0, 0, 0}, 1};
    Noise all[SOUNDS];
    for (int i = 0; i < SOUNDS; ++i) all[i] = {Sound(i), i % 2 != 0, {float(i) * 50, 0, 0}, 1, 1};
    for (int i = 0; i < 20; ++i) {
        VoicesSet out{};
        mix(m, sounds_table(f.as<SoundHeader>()), all + i % SOUNDS, 1, l, i % 5 != 0, PICTURE);
        mix_order(m, sounds_table(f.as<SoundHeader>()), out);
        mix_sent(m);
    }
}

// A drive that reads from the file.
struct Drive {
    const Block &file;
    Reads q{};
    void turn(bool good) {
        for (Read r; reads_next(q, r);) {
            const uint64_t at = uint64_t(r.sector) * SECTOR, bytes = uint64_t(r.sectors) * SECTOR;
            const bool there = good && at + bytes <= file.size;
            if (there) memcpy(r.to, file.at() + at, bytes);
            reads_ended(q, there);
        }
    }
};
void bank(const Block &f, uint8_t how) {
    if (f.size < BANK_SECTOR) return; // it could not even be read
    const uint32_t sectors = f.as<BankHeader>()->table;
    if (sectors == 0 || sectors > f.size / SECTOR || sectors > 128) return; // begin_bank in ee/sound.cpp
    const Block table(f.at(), sectors * SECTOR);
    Bank b;
    if (bank_open(b, table.at(), table.size, f.size)) return;
    std::vector<Block *> heads;
    bool good = true;
    for (uint32_t part = 0; part < 2 && part <= b.file->rooms && good; ++part) {
        const BankPart &p = b.parts[part];
        if (part && !p.data) break;
        heads.push_back(new Block(f.at() + p.first * SECTOR, (p.data + (part ? 0 : 1)) * SECTOR <= f.size - p.first * SECTOR ? (p.data + (part ? 0 : 1)) * SECTOR : f.size - p.first * SECTOR));
        good = !bank_take(b, part, heads.back()->at());
        for (uint32_t done = 0; good && done < p.bytes; done += 65536) {
            const Block data(f.at() + (p.first + p.data) * SECTOR + done, p.bytes - done < 65536 ? p.bytes - done : 65536);
            good = !bank_blocks(b, heads.back()->as<BankTake>(), p.takes, done, data.at(), data.size);
        }
    }
    if (good) {
        Mixer m;
        Around around;
        mix_start(m), around_start(around);
        static Music music;
        const Block stage(MUSIC_STAGE);
        uint32_t heard = 0;
        music = {};
        music_start(music, stage.at());
        Drive drive{f};
        for (int i = 0; i < 60; ++i) {
            const Listener l{{float(i * 7 % 200), float(how), 10}, float(i)};
            mix_step(m, l, PICTURE);
            for (uint32_t k = 0; k < 4; ++k) {
                const uint32_t n = b.file->names ? (uint32_t(i) * 4 + k) % b.file->names : 0;
                const Happening h{b.file->names ? b.names[n].cue : uint8_t(k), k == 1, b.file->names ? b.names[n].form : 0, 5, {20, 30, 0}, {0, 0, 1}};
                bank_play(b, m, l, h);
            }
            around_step(around, b, m, l, PICTURE, i > 40, {[](const void *, uint32_t form) { return form != 3; }, nullptr});
            VoicesOrder o{};
            mix_order(m, nullptr, o.set);
            around_order(around, m, o.set);
            const Hears here{i < 50 ? 0 : 1, {l.at[0], l.at[1], l.at[2]}, i > 30, i > 40, 1};
            if (b.music.tune_count) {
                const int wanted = music_choose(music, b.music, here, 0.2f);
                music_step(music, b.music, here, wanted, 0, 0.2f);
                reads_pass(drive.q, 0.2f);
                stream_turn(music.stream, drive.q, READ_MUSIC);
                drive.turn(i % 9 != 8);
                stream_turn(music.stream, drive.q, READ_MUSIC);
                music_order(o, music, 1);
                stream_sent(music.stream);
                stream_answer(music.stream, heard = (heard + 4096) % MUSIC_RING, 0.2f);
            }
            mix_sent(m), around_sent(around);
        }
    }
    for (const Block *h : heads) delete h;
}

void speech(const Block &f, uint8_t how) {
    if (f.size < SECTOR) return;
    const uint32_t sectors = f.as<SpeechHeader>()->table;
    const Block table(f.at(), sectors && sectors <= f.size / SECTOR ? sectors * SECTOR : SECTOR);
    const auto *h = table.as<SpeechHeader>();
    if (speech_check(h, table.size, f.size) || !h->clips) return;
    const auto *starts = reinterpret_cast<const uint32_t *>(h + 1);
    static Stream s;
    const Block stage(STREAM_STAGE);
    uint32_t heard = 0;
    s = {};
    s.stage = stage.at(), s.piece = STREAM_PIECE, s.ring = STREAM_RING;
    Drive drive{f};
    for (uint32_t k = 0; k < 2; ++k) {
        const uint32_t n = (how + k) % h->clips;
        stream_play(s, n, starts[n], starts[n + 1] - starts[n]);
        for (int i = 0; i < 40; ++i) {
            stream_turn(s, drive.q, READ_SPEECH);
            drive.turn(i % 11 != 10);
            StreamSet set{};
            static uint8_t data[STREAM_PART];
            uint32_t to = 0;
            const uint32_t bytes = stream_order(s, set, data, to);
            LAW(bytes <= STREAM_PART && to + bytes <= STREAM_RING, "8.2: a part of %u bytes at %u", bytes, to);
            stream_sent(s);
            stream_answer(s, heard = (heard + 2048) % STREAM_RING, 0.1f);
            const float mouth = stream_mouth(s);
            LAW(mouth >= 0 && mouth <= 1, "a mouth of %g", double(mouth));
        }
        stream_stop(s);
    }
}

void models(const Block &f, uint8_t how, const Set &pure) {
    const auto *m = f.as<ModelHeader>();
    if (things_check(m, f.size)) return;
    static Scene s;
    s = {};
    s.camera = {{0, -200, 60}, 1.57f, 0, 0, 0};
    for (uint32_t i = 0; i < MAX_THINGS && i < m->parts; ++i) {
        Placed &t = s.things[s.thing_count++];
        t.part = (i + how) % m->parts;
        for (int k = 0; k < 3; ++k) t.frame.axis[k][k] = 1, t.tint[k] = 1;
        t.frame.at[0] = float(i % 8) * 40 - 160, t.frame.at[1] = float(i / 8) * 100 - 180;
    }
    drawn(static_cast<const RoomHeader *>(pure.rooms[0]), m, nullptr, 0, s, nullptr);
}

void loads_fuzz(const Block &f) {
    if (loads_check_head(f.at(), f.size < LOADS_MAX_HEAD ? f.size : LOADS_MAX_HEAD, f.size)) return;
    const auto *h = f.as<LoadsHead>();
    for (uint32_t i = 0; i < h->pic_count && i < 4; ++i) {
        const LoadsPic &p = loads_pics(h)[i];
        const uint64_t off = uint64_t(p.sector) * LOADS_SECTOR;
        if (off < f.size) (void)loads_check_block(h, f.at() + off, f.size - uint32_t(off), i);
    }
    if (h->emblem_sector && uint64_t(h->emblem_sector) * LOADS_SECTOR + h->emblem_bytes <= f.size)
        (void)loads_check_emblem(f.at() + uint64_t(h->emblem_sector) * LOADS_SECTOR, h->emblem_bytes);
    LoadsSelector sel{};
    const int32_t picked = loads_choose(sel, h, 0, 0, 0, 0);
    LAW(picked < 0 || picked < h->rec_count, "25.5: chosen record out of bounds");
}

} // namespace

extern "C" int LLVMFuzzerTestOneInput(const uint8_t *data, size_t bytes) {
    static const Set pure = kilnlight();
    enum { STORY, ROOM0, ROOM1, CAST0, CAST1, LOOK, STYLE, LAND, ACTS, VOICED, MODELS, SOUNDS1, BANK, SPEECH, LOADS, AIMED, KINDS };
    static const char *const names[KINDS] = {"STORY.DAT", "ROOM00.DAT", "ROOM01.DAT", "CAST00.DAT", "CAST01.DAT", "ME00.DAT", "STYLE.DAT", "LAND.DAT", "ACTS.DAT", "VOICED.DAT", "MODELS.DAT", "SOUNDS.DAT", "BANK.DAT", "SPEECH.DAT", "LOADS.DAT", "AIMED.DAT"};
    static std::vector<uint8_t> whole[KINDS];
    static Block *const voiced = block_of("VOICED.DAT");
    if (bytes < 2) return 0;
    Bytes in{data, bytes};
    const uint8_t kind = in.take<uint8_t>() % KINDS, how = in.take<uint8_t>();
    if (whole[kind].empty()) whole[kind] = file_of(names[kind]);
    const std::vector<uint8_t> now = damaged(whole[kind], in);
    const Block f(now.data(), uint32_t(now.size()));
    Set set = pure;
    switch (kind) {
    case STORY: case VOICED: case AIMED: if (!playing_check(f.at(), f.size)) set.story = f.at(), set.bytes = f.size, used(set, how, how & 128); break;
    case ROOM0: if (!room_check(f.as<RoomHeader>(), f.size)) set.rooms[0] = f.at(), used(set, how, false); break;
    case ROOM1: if (!room_check(f.as<RoomHeader>(), f.size)) set.rooms[1] = f.at(), used(set, how, true); break;
    case CAST0: if (!cast_check(f.at(), f.size)) set.casts[0] = f.at(), used(set, how, false); break;
    case CAST1: if (!cast_check(f.at(), f.size)) set.casts[1] = f.at(), used(set, how, true); break;
    case LOOK: if (!actor_check(f.as<ActorHeader>(), f.size)) set.looks[0] = f.at(), used(set, how | 16, false); break;
    case STYLE: if (!style_check(f.as<StyleHeader>(), f.size)) set.font = f.at(), used(set, how | 64, false); break;
    case LAND: if (!land_wrong(f.at(), f.size)) set.land = f.at(), used(set, how, true); break;
    case ACTS: if (!playing_check_acts(f.at(), f.size)) set.story = voiced->at(), set.bytes = voiced->size, set.acts = f.at(), used(set, how | 32, false); break;
    case MODELS: models(f, how, pure); break;
    case SOUNDS1: sounds(f); break;
    case BANK: bank(f, how); break;
    case SPEECH: speech(f, how); break;
    case LOADS: loads_fuzz(f); break;
    }
    return 0;
}
