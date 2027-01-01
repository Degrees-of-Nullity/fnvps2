#include "title_view.h"
#include "disc.h"
#include "keeper.h"
#include "play.h"
#include "renderer.h"
#include "system.h"
#include "title_pic.h"

#include <malloc.h>

namespace {

TitlePicHeader *file_header = nullptr; // allocated on Title only (0 B kept during gameplay)
u32 file_sector = 0;
int32_t last_shown = -1; // persists across Title visits so random pick never repeats
int32_t shown_pic = -1;

// Hover / ASK_LOAD card listing cache (reset when leaving Title).
enum TitleCache : u8 { CACHE_NONE, CACHE_EMPTY, CACHE_LISTED };
TitleCache title_cache = CACHE_NONE;
play::CardView title_view{};
bool title_listing = false;
TitlePicFade title_fade{};

void reset_hover_state(Menus &menus) {
    title_cache = CACHE_NONE;
    title_view = {};
    title_fade = {}; // `title_listing` stays: whoever leaves while the cards are being read is told nothing of them, see title_view_tick
    menus.title_has_save = false;
    menus.title_listing = false;
    menus.title_save_pick = 0;
}

bool upload_entry(Menus &menus, u32 index, bool fade_in) {
    if (!file_header || index >= file_header->count) return false;
    const TitlePicEntry &entry = file_header->entries[index];
    constexpr u32 BUF_BYTES = TITLE_PIC_SECTORS * TITLE_PIC_SECTOR;
    auto *buf = static_cast<u8 *>(memalign(64, BUF_BYTES));
    if (!buf) return false;
    bool ok = false;
    if (disc_read_sectors(file_sector + entry.first_sector, TITLE_PIC_SECTORS, buf) &&
        title_pic_check_data(buf, TITLE_PIC_DATA_BYTES, entry.crc32) &&
        renderer_title_bg_alloc() &&
        renderer_title_bg_upload(buf + TITLE_PIC_PAL_BYTES, TITLE_PIC_WIDTH, TITLE_PIC_HEIGHT, buf)) {
        ok = true;
    }
    free(buf);
    if (ok) {
        menus.titled = true;
        menus.title_u = TITLE_PIC_WIDTH;
        menus.title_v = TITLE_PIC_HEIGHT;
        if (fade_in) {
            title_pic_fade_start(title_fade);
            menus.title_alpha = title_pic_fade_step(title_fade);
        } else {
            title_fade = {};
            menus.title_alpha = 0;
        }
        shown_pic = static_cast<int32_t>(index);
    } else {
        title_fade = {};
        menus.titled = false;
        renderer_title_bg_clear();
        shown_pic = -1;
    }
    return ok;
}

} // namespace

bool title_view_enter(Menus &menus, bool deterministic) {
    reset_hover_state(menus);
    shown_pic = -1;
    if (!file_header) file_header = static_cast<TitlePicHeader *>(memalign(64, sizeof(TitlePicHeader)));
    u32 sector = 0, size = 0;
    alignas(64) u8 sector0[TITLE_PIC_SECTOR];
    if (!file_header ||
        !disc_find("TITLES.DAT", &sector, &size) ||
        !disc_read_sectors(sector, 1, sector0) ||
        title_pic_check_header(sector0, TITLE_PIC_SECTOR, size, *file_header) != nullptr ||
        file_header->count == 0) {
        title_view_leave(menus);
        return false;
    }
    file_sector = sector;
    if (file_header->title_count == 0) {
        last_shown = -1;
        menus.titled = false;
        renderer_title_bg_clear();
        return false;
    }
    const u32 index = title_pic_pick(file_header->title_count, cycles(), last_shown, deterministic);
    if (!upload_entry(menus, index, false)) {
        last_shown = -1;
        return false;
    }
    last_shown = static_cast<int32_t>(index);
    return true;
}

bool title_view_tick(play::Game &game, play::Keeper &keeper, bool allow_card) {
    Menus &m = game.menus;
    if (m.page != Page::TITLE) {
        if (title_listing) {
            if (play::keeper_works(keeper)) {
                m.title_listing = true;
                return true; // ignore aborted hover prefetch while card finishes
            }
            keeper.news = play::CardNews::NOTHING;
            keeper.stands = play::CardNews::NOTHING;
            title_listing = false;
        }
        reset_hover_state(m);
        return false;
    }
    // Hand off an in-flight background list immediately if the player opens Load or queues Continue (#180.3, #184.2).
    if (title_listing && m.ask == ASK_LOAD) {
        title_listing = false;
        m.title_listing = false;
        return false;
    }
    if (title_listing && !play::keeper_works(keeper)) {
        title_listing = false;
        m.title_listing = false;
        int32_t best_idx = -1;
        if (keeper.news == play::CardNews::LISTED && keeper.view.count > 0) {
            title_view = keeper.view;
            title_cache = CACHE_LISTED;
            for (uint32_t i = 0; i < title_view.count; ++i) {
                if (title_view.found[i].what == play::Found::GOOD) {
                    best_idx = static_cast<int32_t>(i);
                    break;
                }
            }
            keeper.news = play::CardNews::NOTHING;
            // Keep keeper.stands == LISTED so pressing Continue calls keeper_load(k, best_idx) directly.
        } else {
            title_view = {};
            title_cache = CACHE_EMPTY;
            keeper.news = play::CardNews::NOTHING;
            keeper.stands = play::CardNews::NOTHING;
        }
        menus_title_saves(m, best_idx >= 0, best_idx >= 0 ? uint8_t(best_idx) : uint8_t(0));
    }
    const bool ask_load_listed = m.ask == ASK_LOAD && m.card == play::CardNews::LISTED;
    if (ask_load_listed) {
        title_view = m.cards;
        title_cache = m.cards.count > 0 ? CACHE_LISTED : CACHE_EMPTY;
    }
    if (title_fade.active && m.titled) {
        m.title_alpha = title_pic_fade_step(title_fade);
    }

    const bool has_list = title_cache == CACHE_LISTED && title_view.count > 0;
    const play::Found *newest = nullptr;
    if (has_list) {
        for (uint32_t i = 0; i < title_view.count; ++i) {
            if (title_view.found[i].what == play::Found::GOOD) {
                newest = &title_view.found[i];
                break;
            }
        }
    }
    const u32 cur = m.at[0];
    const play::Found *picked = has_list && cur < title_view.count && title_view.found[cur].what == play::Found::GOOD ? &title_view.found[cur] : nullptr;
    const bool has_waiting = m.can_go_on;
    const uint16_t waiting_place = has_waiting ? uint16_t(game.story.placed_now(play::player(game)).place) : uint16_t(0);
    const TitleSaveTarget wanted = title_pic_pick_save_place(
        true, ask_load_listed, cur,
        has_waiting, waiting_place,
        newest != nullptr, newest ? uint16_t(newest->title.place) : uint16_t(0),
        picked != nullptr, picked ? uint16_t(picked->title.place) : uint16_t(0));
    const int32_t save_pic = (wanted.has_place && file_header) ? title_pic_for_place(*file_header, wanted.place) : -1;
    // Unmapped place keeps the random title view (or room fallback when none).
    const int32_t target = save_pic >= 0 ? save_pic : last_shown;
    if (target != shown_pic) {
        if (target >= 0) {
            if (!upload_entry(m, static_cast<u32>(target), save_pic >= 0)) {
                shown_pic = target; // do not retry a corrupt entry every frame
            }
        } else {
            title_fade = {};
            m.titled = false;
            m.title_u = 0;
            m.title_v = 0;
            m.title_alpha = 0;
            renderer_title_bg_clear();
            shown_pic = -1;
        }
    }

    // Request the card listing once immediately when Title opens (#184.2).
    if (allow_card && !ask_load_listed && title_cache == CACHE_NONE &&
        !title_listing && !play::keeper_works(keeper)) {
        play::keeper_list(keeper);
        title_listing = true;
    }
    m.title_listing = title_listing;
    return title_listing;
}

void title_view_leave(Menus &menus) {
    reset_hover_state(menus);
    shown_pic = -1;
    if (file_header) free(file_header), file_header = nullptr;
    file_sector = 0;
    menus.titled = false;
    menus.title_u = 0;
    menus.title_v = 0;
    menus.title_alpha = 0;
    renderer_title_bg_clear();
}
