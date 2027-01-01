#include "saves.h"
#include "crc.h"
#include "play.h"
#include "save.h"
#include "scratch.h"

namespace play {

uint32_t saves_needs(const story::Header *file) {
    const uint32_t most = save_most(story::Story::needs(file)), pages = PAGES * PAGE_BYTES; // of a raw card, read into the same place
    return ((most > pages ? most : pages) + 63) & ~63u;
}

void saves_start(Saves &s, const story::Header *file, void *memory, void *made, void *there, const SaveIcon &icon) {
    s = {};
    s.file = file, s.memory = memory, s.made = made;
    s.story = crc32(file, file->bytes);
    keeper_start(s.keeper, {s.story, story::Story::needs(file), there, saves_needs(file), icon.icon, icon.sys, icon.icon_bytes, icon.sys_bytes});
}

bool saves_step(Saves &s, Game &g, Choice chosen, bool pic_busy) {
    Keeper &k = s.keeper;
    const bool can = save_can(g);
    g.menus.can_save = can;
    const bool queued_continue = chosen == Choice::GO_ON && g.menus.ask == ASK_LOAD;
    if (chosen == Choice::SEE_CARD || chosen == Choice::SAVE || chosen == Choice::FORMAT || chosen == Choice::SEE_SAVES || chosen == Choice::LOAD || queued_continue) {
        const bool already_listing = !pic_busy && chosen == Choice::SEE_SAVES && k.job == Keeper::LIST && keeper_works(k);
        if (!already_listing) {
            s.pending = chosen;
            s.pending_pick = g.menus.pick;
        }
    }
    if ((s.pending == Choice::SEE_SAVES || s.pending == Choice::LOAD || s.pending == Choice::GO_ON) && g.menus.ask != ASK_LOAD) {
        s.pending = Choice::NOTHING;
    }
    if ((s.pending == Choice::SEE_SAVES || s.pending == Choice::GO_ON) && g.menus.ask == ASK_LOAD && g.menus.card == CardNews::NOTHING) {
        g.menus.card = CardNews::LOOKING;
    } else if (s.pending == Choice::LOAD && g.menus.ask == ASK_LOAD) {
        g.menus.card = CardNews::LOADING;
    }
    if (pic_busy) return false;
    if (!keeper_works(k) && s.pending != Choice::NOTHING) {
        const Choice next = s.pending;
        const uint8_t pick = s.pending_pick;
        s.pending = Choice::NOTHING;
        if (next == Choice::SEE_CARD && can) {
            uint32_t table[LZ4_TABLE];
            keeper_save(k, s.made, save_make(g, s.story, s.made, k.files.room, table), true); // nothing is read yet
        }
        // The world has stood still since that save was made; or, when the card was exchanged meanwhile, this moment is a later one.
        if (next == Choice::SAVE && k.stands == CardNews::READY) keep_now(g), keeper_agree(k);
        if (next == Choice::FORMAT && k.stands == CardNews::EMPTY) keep_now(g), keeper_format(k);
        if (next == Choice::SEE_SAVES) keeper_list(k);
        if (next == Choice::LOAD) {
            if (k.stands == CardNews::LISTED && pick < k.view.count) keeper_load(k, pick);
            else if (g.menus.card_from == 1) keeper_load(k);
        }
        if (next == Choice::GO_ON) {
            if (k.news == CardNews::LISTED) {
                int best = -1;
                for (uint32_t i = 0; i < k.view.count; ++i) {
                    if (k.view.found[i].what == Found::GOOD) {
                        best = int(i);
                        break;
                    }
                }
                if (best >= 0) keeper_load(k, best);
                else {
                    k.news = CardNews::NOTHING;
                    menus_card(g.menus, CardNews::NO_SAVE, k.view);
                }
            } else if (k.news == CardNews::NOTHING) {
                keeper_load(k);
            }
            // Any other finished news (NO_CARD, NOT_FORMATTED, NO_SAVE, DAMAGED, OTHER_VERSION, etc.) falls through below to menus_card.
        }
    }
    const CardNews news = k.news;
    if (news == CardNews::NOTHING) return false;
    if (keeper_works(k)) {
        if (g.menus.card != news) menus_card(g.menus, news, k.view);
        return false;
    }
    k.news = CardNews::NOTHING; // it is told once
    if (news == CardNews::LOADED) save_take(g, s.file, s.memory, k.files.room, s.made);
    menus_card(g.menus, news, k.view);
    return news == CardNews::LOADED;
}

} // namespace play
