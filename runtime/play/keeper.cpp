#include "keeper.h"

#include <string.h>

namespace play {

namespace {

constexpr int TRIES = 3; // to read a file, and to find the card unchanged
constexpr uint32_t FOLDER_KIB = 4; // it has four files; one more in the list above it
constexpr uint32_t kib(uint32_t bytes) { return (bytes + 1023) / 1024; }

// The pages of a card of 8 MB that say whether anything is on it. A card that was being formatted when it was pulled out has the first ones already,
// but the last thing that is written of it is page 0: so it says still that it is not formatted.
constexpr uint16_t WHERE[] = {
    0, 16, 18, 19, 82, 83, 20, 81, 84, 85, 86, 87, 88, 89, 90, 91,
    // The driver takes the first free place for a new file, so what is on a card lies in front; and one in 400 of all behind it.
    92, 94, 96, 98, 100, 104, 108, 112, 120, 128, 144, 160, 176, 192, 224, 256,
    320, 384, 512, 768, 1025, 1426, 1827, 2228, 2629, 3030, 3431, 3832, 4233, 4634, 5035, 5436,
    5837, 6238, 6639, 7040, 7441, 7842, 8243, 8644, 9045, 9446, 9847, 10248, 10649, 11050, 11451, 11852,
    12253, 12654, 13055, 13456, 13857, 14258, 14659, 15060, 15461, 15862, 16100, 16200, 16220, 16240, 16255, 16268};
constexpr uint32_t WHERE_COUNT = sizeof WHERE / sizeof *WHERE;
static_assert(WHERE_COUNT % PAGES == 0);

bool blank(const uint8_t *page) { // as it is when it was erased; which of the two depends on the card
    for (uint32_t i = 1; i < PAGE_BYTES; ++i)
        if (page[i] != page[0]) return false;
    return page[0] == 0xff || page[0] == 0;
}
uint32_t word(const uint8_t *at) { return uint32_t(at[0]) | uint32_t(at[1]) << 8 | uint32_t(at[2]) << 16 | uint32_t(at[3]) << 24; }

// Whether page WHERE[i] is as on a card without a single file.
bool holds_nothing(int i, const uint8_t *page) {
    static const char MAGIC[] = "Sony PS2 Memory Card Format ";
    if (blank(page)) return true;
    const int which = WHERE[i];
    if (which == 0) return memcmp(page, MAGIC, sizeof MAGIC - 1) == 0;
    if (which < 82) { // free, or a cluster with nothing behind it; the lists of these lists are numbers of clusters
        for (uint32_t b = 0; b < PAGE_BYTES; b += 4)
            if (const uint32_t v = word(page + b); v != 0x7fffffff && v < 0xfffffff0 && (which >= 18 || v >= 82 / 2)) return false;
        return true;
    }
    if (which == 82) return page[64] == '.' && page[65] == 0 && word(page + 4) == 2; // the list of folders has itself and what is above it
    if (which == 83) return page[64] == '.' && page[65] == '.' && page[66] == 0;
    return false;
}

void ends(Keeper &k, CardNews news) {
    k.news = k.stands = news;
    k.step = Keeper::REST;
}

// Something went wrong in the middle: because the card is gone?
void fails(Keeper &k, CardNews why) {
    k.why = why;
    k.step = Keeper::AFTER;
}

void done(Keeper &k, CardNews news, uint32_t serial) {
    k.home = k.card, k.last = serial;
    ends(k, news);
}

void reads(Keeper &k, int slot, Keeper::Step step) {
    k.slot = uint8_t(slot);
    k.tries = 0;
    k.step = step;
}

void begins(Keeper &k) {
    k.why = CardNews::NOTHING;
    k.looked = k.raws = 0;
    k.view = {};
    k.best = {};
    k.card = k.home;
    k.step = Keeper::LOOKS;
}

void starts(Keeper &k, Keeper::Job job, CardNews news) {
    k.job = job;
    k.news = news, k.stands = CardNews::NOTHING;
    k.over = 0;
    begins(k);
}

void checks(Keeper &k, Keeper::Step then) {
    k.step = Keeper::STILL;
    k.then = then;
}

// A card that is not formatted, and which may have nothing on it. Only asked when no other one serves.
void next_raw(Keeper &k) {
    if (!k.raws) return ends(k, k.why);
    while (!(k.raws >> k.card & 1)) k.card = uint8_t((k.card + 1) % CARDS);
    k.part = k.tries = 0;
    k.step = Keeper::RAWS;
}

// The next card, or the end.
void next_card(Keeper &k, CardNews why) {
    if (why > k.why) k.why = why;
    if (++k.looked < CARDS) {
        k.card = uint8_t((k.card + 1) % CARDS);
        k.step = Keeper::LOOKS;
    } else if (k.job == Keeper::SAVE) {
        k.card = k.home;
        next_raw(k);
    } else if (k.job == Keeper::LIST) ends(k, k.view.count ? CardNews::LISTED : k.why);
    else if (k.best.any) {
        k.card = k.best.card;
        reads(k, k.best.slot, Keeper::AGAIN);
        checks(k, Keeper::AGAIN); // first whether it is still that card
    } else ends(k, k.why);
}

void shows(CardView &v, const Found &f) { // the newest first
    int at = v.count++;
    for (; at && (v.found[at - 1].what < f.what || (v.found[at - 1].what == f.what && v.found[at - 1].serial < f.serial)); --at) v.found[at] = v.found[at - 1];
    v.found[at] = f;
}

// Whether the player has seen what is written over now.
bool seen(Keeper &k) {
    const Found &f = k.slots[k.slot];
    const bool same = k.agrees && k.agreed.card == k.card && k.agreed.slot == k.slot && k.agreed.what == f.what && k.agreed.serial == f.serial;
    if (!k.shows || same) return true;
    k.agreed = {k.card, k.slot, f.what, f.serial};
    k.view = {};
    k.view.card = k.card, k.view.slot = k.slot;
    for (const Found &one : k.slots)
        if (one.what != Found::NOTHING) shows(k.view, one);
    ends(k, CardNews::READY);
    return false;
}

uint32_t serial_there(const Keeper &k) { return static_cast<const SaveHeader *>(k.files.room)->serial; }
bool good(const Keeper &k, int32_t bytes) { return bytes > 0 && save_good(k.files.room, uint32_t(bytes), k.files.story, k.files.state); }

// Both saves of a card are known.
void chooses(Keeper &k) {
    const Found &a = k.slots[0], &b = k.slots[1];
    const bool any = a.what == Found::GOOD || b.what == Found::GOOD;
    const int best = a.what == b.what && any ? b.serial > a.serial : b.what == Found::GOOD;
    if (k.job != Keeper::SAVE) {
        for (const Found &one : k.slots)
            if (k.job == Keeper::LIST && one.what == Found::GOOD) shows(k.view, one);
        if (any && (!k.best.any || k.slots[best].serial > k.best.serial)) k.best = {true, k.card, uint8_t(best), k.slots[best].serial};
        return next_card(k, any || (a.what == Found::NOTHING && b.what == Found::NOTHING) ? CardNews::NO_SAVE : a.what == Found::OTHER || b.what == Found::OTHER ? CardNews::OTHER_VERSION : CardNews::DAMAGED);
    }
    // Of two of another version the older one goes, as the page says.
    k.slot = uint8_t(any ? 1 - best : b.what < a.what || (b.what == a.what && b.serial < a.serial));
    k.number = (any && k.slots[best].serial > k.last ? k.slots[best].serial : k.last) + 1;
    save_number(*static_cast<SaveHeader *>(k.save), k.number);
    reads(k, k.slot, Keeper::KNOWS);
}

} // namespace

void keeper_start(Keeper &k, const KeeperFiles &files) {
    k = {};
    k.files = files;
}

void keeper_save(Keeper &k, void *save, uint32_t bytes, bool shows) {
    k.save = save, k.bytes = bytes;
    k.shows = shows, k.agrees = false;
    k.formats = Keeper::NO;
    starts(k, Keeper::SAVE, shows ? CardNews::LOOKING : CardNews::SAVING);
}

void keeper_agree(Keeper &k) {
    if (k.stands != CardNews::READY) return;
    k.agrees = true;
    starts(k, Keeper::SAVE, CardNews::SAVING);
}

void keeper_format(Keeper &k) {
    if (k.stands != CardNews::EMPTY) return;
    k.agrees = true, k.agreed = {k.card, 0, Found::NOTHING, 0};
    k.formats = Keeper::MAY;
    starts(k, Keeper::SAVE, CardNews::FORMATTING);
}

void keeper_list(Keeper &k) { starts(k, Keeper::LIST, CardNews::LOOKING); }

void keeper_load(Keeper &k) { starts(k, Keeper::LOAD, CardNews::LOADING); }

void keeper_load(Keeper &k, int which) {
    if (k.stands != CardNews::LISTED || which < 0 || which >= k.view.count) return;
    const Found f = k.view.found[which];
    k.job = Keeper::LIST; // if it has to begin again
    k.news = CardNews::LOADING, k.stands = CardNews::NOTHING;
    k.over = 0;
    k.best = {true, f.card, f.slot, f.serial};
    k.card = f.card;
    reads(k, f.slot, Keeper::AGAIN);
    checks(k, Keeper::AGAIN);
}

bool keeper_next(Keeper &k, CardDo &d) {
    if (k.asked || k.step == Keeper::REST) return false;
    k.asked = true;
    const KeeperFiles &f = k.files;
    const auto of = [&](CardDo::What what, CardFile file = {}, const void *at = nullptr, uint32_t bytes = 0) { d = {what, k.card, file, const_cast<void *>(at), bytes, nullptr}; };
    switch (k.step) {
    case Keeper::STILL: of(CardDo::STILL); break;
    case Keeper::FOLDER: of(CardDo::FOLDER); break;
    case Keeper::KNOWS: of(CardDo::READ, CardFile::ICON_SYS, f.room, f.most); break;
    case Keeper::ICON: of(CardDo::WRITE, CardFile::ICON, f.icon, f.icon_bytes); break;
    case Keeper::SYS: of(CardDo::WRITE, CardFile::ICON_SYS, f.icon_sys, f.icon_sys_bytes); break;
    case Keeper::WRITES: of(CardDo::WRITE, CardFile(k.slot), k.save, k.bytes); break;
    case Keeper::READS: case Keeper::AGAIN: case Keeper::PROVES: of(CardDo::READ, CardFile(k.slot), f.room, f.most); break;
    case Keeper::RAWS: of(CardDo::RAW, {}, f.room), d.pages = WHERE + k.part; break;
    case Keeper::FORMATS: of(CardDo::FORMAT); break;
    default: of(CardDo::LOOK); break;
    }
    return true;
}

void keeper_told(Keeper &k, int32_t r) {
    if (!k.asked) return;
    k.asked = false;
    const bool reading = k.step == Keeper::READS || k.step == Keeper::AGAIN || k.step == Keeper::PROVES || k.step == Keeper::KNOWS || k.step == Keeper::RAWS;
    if (reading && r == CARD_FAILED && ++k.tries < TRIES) return; // once more
    switch (k.step) {
    case Keeper::LOOKS:
        if (r == CARD_RAW) k.raws |= uint8_t(1u << k.card);
        if (r < 0) return next_card(k, r == CARD_NONE ? CardNews::NO_CARD : r == CARD_OTHER ? CardNews::OTHER_CARD : r == CARD_RAW ? CardNews::NOT_FORMATTED : CardNews::FAILED);
        k.free = r;
        return reads(k, 0, Keeper::READS);
    case Keeper::READS: {
        Found &s = k.slots[k.slot];
        s = {r == CARD_NOTHING ? Found::NOTHING : r < 0 ? Found::UNREAD : good(k, r) ? Found::GOOD : r > 0 && save_whole(k.files.room, uint32_t(r)) ? Found::OTHER : Found::BAD, k.card, k.slot, r < 0 ? 0 : uint32_t(r), 0, {}};
        if (s.what >= Found::OTHER) s.serial = serial_there(k);
        if (s.what == Found::GOOD) s.title = static_cast<const SaveHeader *>(k.files.room)->title;
        return k.slot + 1 < SAVES ? reads(k, k.slot + 1, Keeper::READS) : chooses(k);
    }
    case Keeper::AGAIN:
        if (good(k, r) && serial_there(k) == k.best.serial) return done(k, CardNews::LOADED, k.best.serial);
        return fails(k, CardNews::FAILED);
    case Keeper::KNOWS: { // whether anything but the save is to be written, and whether there is room
        const KeeperFiles &f = k.files;
        const bool whole = r == int32_t(f.icon_sys_bytes) && memcmp(f.room, f.icon_sys, f.icon_sys_bytes) == 0; // it is written last
        const uint32_t more = kib(k.bytes) - (kib(k.bytes) < kib(k.slots[k.slot].bytes) ? kib(k.bytes) : kib(k.slots[k.slot].bytes)) + (whole ? 0 : FOLDER_KIB + kib(f.icon_bytes) + kib(f.icon_sys_bytes));
        if (int32_t(more) > k.free) {
            if (!k.view.need || more < k.view.need) k.view.need = more;
            return next_card(k, CardNews::FULL);
        }
        if (!seen(k)) return;
        return checks(k, whole ? Keeper::WRITES : Keeper::FOLDER);
    }
    case Keeper::FOLDER: // if it could not be made, writing will say so
        k.step = Keeper::ICON;
        return;
    case Keeper::STILL:
        if (r == 0) k.step = k.then;
        else if (++k.over >= TRIES) fails(k, CardNews::FAILED);
        else if (k.job == Keeper::SAVE && k.then != Keeper::FORMATS) k.step = Keeper::LOOKS; // another card: what is known is of the last one
        else begins(k);
        return;
    case Keeper::ICON:
        if (r != int32_t(k.files.icon_bytes)) return fails(k, CardNews::FAILED);
        k.step = Keeper::SYS;
        return;
    case Keeper::SYS:
        if (r != int32_t(k.files.icon_sys_bytes)) return fails(k, CardNews::FAILED);
        return checks(k, Keeper::WRITES);
    case Keeper::WRITES:
        if (r != int32_t(k.bytes)) return fails(k, CardNews::FAILED);
        return reads(k, k.slot, Keeper::PROVES);
    case Keeper::PROVES:
        if (r >= int32_t(k.bytes) && memcmp(k.files.room, k.save, k.bytes) == 0) return done(k, CardNews::SAVED, k.number);
        return fails(k, CardNews::FAILED);
    case Keeper::RAWS: {
        bool nothing = r == 0;
        for (uint32_t i = 0; i < PAGES && nothing; ++i) nothing = holds_nothing(int(k.part + i), static_cast<const uint8_t *>(k.files.room) + i * PAGE_BYTES);
        if (!nothing) {
            k.raws &= uint8_t(~(1u << k.card));
            return next_raw(k);
        }
        if ((k.part = uint8_t(k.part + PAGES)) < WHERE_COUNT) return void(k.tries = 0);
        if (k.formats == Keeper::DONE) return ends(k, CardNews::NO_FORMAT); // it says that it is, and is not
        if (k.formats == Keeper::MAY && k.agreed.card == k.card) return checks(k, Keeper::FORMATS);
        k.view = {};
        k.view.card = k.card;
        return ends(k, CardNews::EMPTY);
    }
    case Keeper::FORMATS:
        k.formats = Keeper::DONE;
        if (r != 0) return fails(k, CardNews::NO_FORMAT);
        k.home = k.card;
        k.news = CardNews::SAVING;
        return begins(k);
    case Keeper::AFTER: return ends(k, r == CARD_NONE || r == CARD_OTHER ? CardNews::GONE : k.why);
    default: return;
    }
}

} // namespace play
