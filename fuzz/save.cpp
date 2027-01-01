// A save from a memory card. Two saves lie on it, and the input damages the newer one: then the older is loaded, and the game goes on from
// it. A save whose sum is right was written by the engine: its state is believed (format/save.md), so only its head and its packing are tried so.
#include "crc.h"
#include "fuzz.h"
#include "save.h"

#include <stddef.h>

static std::vector<uint8_t> saved(const Set &files, int steps) {
    static const play::Errand list[] = {{play::Errand::GO, 13, 0}};
    Playing *p = files.game(list, 0);
    const Input ahead{0, 1, 0.3f, 0, 0, 0}, none{};
    for (int i = 0; i < steps || !play::save_can(p->game); ++i) {
        const char *wrong = playing_step(p, i % 40 < 20 ? &ahead : &none, nullptr, PICTURE);
        if (wrong || i > 3000) fprintf(stderr, "no save could be made: %s\n", wrong ? wrong : "never calm"), exit(3);
    }
    const uint32_t state = story::Story::needs(p->game.story.file);
    std::vector<uint8_t> out(play::save_most(state) + 64);
    const Block to(play::save_most(state)), work(state);
    std::vector<uint32_t> table(LZ4_TABLE);
    out.assign(to.at(), to.at() + play::save_make(p->game, p->saves.story, to.at(), work.at(), table.data()));
    playing_free(p);
    return out;
}

static void number(std::vector<uint8_t> &save, uint32_t serial) {
    const Block b(save.data(), uint32_t(save.size()));
    play::save_number(*reinterpret_cast<play::SaveHeader *>(b.at()), serial);
    memcpy(save.data(), b.at(), save.size());
}

extern "C" int LLVMFuzzerTestOneInput(const uint8_t *data, size_t bytes) {
    static const Set files = kilnlight();
    static std::vector<uint8_t> old, newer;
    if (old.empty()) {
        old = saved(files, 200), newer = saved(files, 500);
        number(old, 5), number(newer, 6);
    }
    Bytes in{data, bytes};
    const uint8_t how = in.take<uint8_t>();
    std::vector<uint8_t> card = damaged(newer, in);
    if (how & 1) card.insert(card.end(), in.at, in.at + in.left); // there may be more behind it
    Playing *p = files.game(nullptr, 0);
    playing_card_put(p, 0, how >> 1 & 1, old.data(), uint32_t(old.size()));
    playing_card_put(p, 0, 1 - (how >> 1 & 1), card.data(), uint32_t(card.size()));
    playing_step(p, nullptr, nullptr, PICTURE);
    play::keeper_load(p->saves.keeper);
    const Input none{};
    int waits = 0;
    uint32_t serial = 0;
    for (bool there = false; !there; ++waits) {
        LAW(waits < 200, "12.9: loading does not end");
        if (p->saves.keeper.news == play::CardNews::LOADED) serial = static_cast<const play::SaveHeader *>(p->saves.keeper.files.room)->serial, there = true;
        const char *wrong = playing_step(p, &none, nullptr, PICTURE);
        LAW(!wrong, "%s", wrong);
        if (!play::keeper_works(p->saves.keeper) && p->saves.keeper.news != play::CardNews::LOADED) there = true;
    }
    const bool whole = card.size() >= newer.size() && !memcmp(card.data(), newer.data(), newer.size());
    LAW(serial == (whole ? 6u : 5u), "12.4: save %u was loaded, and the newer one is %s", serial, whole ? "whole" : "damaged");
    for (int i = 0; i < 5; ++i) playing_step(p, &none, nullptr, PICTURE);
    playing_free(p);
    return 0;
}
