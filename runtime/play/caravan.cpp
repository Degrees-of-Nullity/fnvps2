// Pure rules for the card game Caravan (laws 60.1 to 60.13, docs/caravan.md).
// No console, no drawing, no files, no heap, no floating point.
#include "caravan.h"

namespace play {

namespace {

constexpr uint32_t u32_min(uint32_t a, uint32_t b) { return a < b ? a : b; }
constexpr uint32_t sat_add_u32(uint32_t a, uint32_t b) { return a > UINT32_MAX - b ? UINT32_MAX : a + b; }
constexpr uint32_t sat_add_u64_to_u32(uint64_t a, uint64_t b) {
    const uint64_t sum = a > UINT64_MAX - b ? UINT64_MAX : a + b;
    return sum > UINT32_MAX ? UINT32_MAX : uint32_t(sum);
}

bool has_form(const CaravanCard *cards, uint32_t count, uint32_t form) {
    for (uint32_t i = 0; i < count; ++i)
        if (cards[i].form == form) return true;
    return false;
}

bool purse_valid(const CaravanPurse &purse) {
    return purse.other_count <= CARAVAN_MAX_CURRENCIES;
}

uint32_t purse_pay_partial(CaravanPurse &purse, uint32_t amount, uint32_t *change_out) {
    uint32_t change = 0;
    const uint32_t from_caps = u32_min(purse.caps, amount);
    purse.caps -= from_caps;
    uint32_t rem = amount - from_caps;
    while (rem > 0u) {
        int best = -1;
        uint32_t best_val = UINT32_MAX;
        for (uint32_t i = 0; i < purse.other_count; ++i) {
            const CaravanCurrency &c = purse.other[i];
            if (c.count == 0u || c.value == 0u) continue;
            if (best < 0 || c.value < best_val) {
                best = int(i);
                best_val = c.value;
            }
        }
        if (best < 0) break;
        CaravanCurrency &c = purse.other[best];
        const uint32_t need = rem / c.value + (rem % c.value != 0u ? 1u : 0u);
        const uint32_t take = u32_min(need, c.count);
        c.count -= take;
        const uint64_t paid = uint64_t(take) * uint64_t(c.value);
        if (paid >= rem) {
            change = uint32_t(paid - rem);
            rem = 0u;
            purse.caps = sat_add_u32(purse.caps, change);
        } else {
            rem -= uint32_t(paid);
        }
    }
    if (change_out) *change_out = change;
    return rem;
}

} // namespace

uint32_t caravan_rng_seed(uint32_t seed) {
    return seed ? seed : 0x9e3779b9u;
}

uint32_t caravan_rng_next(uint32_t &rng) {
    uint32_t x = rng ? rng : 0x9e3779b9u;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    rng = x;
    return x;
}

uint32_t caravan_rng_below(uint32_t &rng, uint32_t limit) {
    if (limit <= 1u) return 0u;
    const uint32_t x = caravan_rng_next(rng);
    return uint32_t((uint64_t(x) * uint64_t(limit)) >> 32);
}

bool caravan_card_valid(const CaravanCard &card) {
    if (card.suit == CARAVAN_SUIT_JOKER) return card.rank == CARAVAN_RANK_JOKER;
    if (card.suit < CARAVAN_SUIT_HEARTS || card.suit > CARAVAN_SUIT_CLUBS) return false;
    return (card.rank >= CARAVAN_RANK_ACE && card.rank <= 10u) ||
           (card.rank >= CARAVAN_RANK_JACK && card.rank <= CARAVAN_RANK_KING);
}

bool caravan_card_is_number(const CaravanCard &card) {
    return card.suit >= CARAVAN_SUIT_HEARTS && card.suit <= CARAVAN_SUIT_CLUBS &&
           card.rank >= CARAVAN_RANK_ACE && card.rank <= 10u;
}

bool caravan_card_is_face(const CaravanCard &card) {
    if (card.suit == CARAVAN_SUIT_JOKER) return card.rank == CARAVAN_RANK_JOKER;
    if (card.suit < CARAVAN_SUIT_HEARTS || card.suit > CARAVAN_SUIT_CLUBS) return false;
    return card.rank >= CARAVAN_RANK_JACK && card.rank <= CARAVAN_RANK_KING;
}

bool caravan_deck_valid(const CaravanCard *cards, uint32_t count) {
    if (!cards || count < CARAVAN_MIN_DECK || count > CARAVAN_MAX_DECK) return false;
    for (uint32_t i = 0; i < count; ++i) {
        if (cards[i].form == 0u || !caravan_card_valid(cards[i])) return false;
        if (has_form(cards, i, cards[i].form)) return false;
    }
    return true;
}

uint32_t caravan_randomize_deck(const CaravanCard *owned, uint32_t owned_count, CaravanCard *out, uint32_t out_cap, uint32_t &rng) {
    if (!owned || !out || out_cap < CARAVAN_MIN_DECK) return 0u;
    CaravanCard pool[CARAVAN_MAX_DECK];
    uint32_t pool_count = 0u;
    for (uint32_t i = 0; i < owned_count && pool_count < CARAVAN_MAX_DECK; ++i) {
        const CaravanCard &c = owned[i];
        if (c.form == 0u || !caravan_card_valid(c)) continue;
        if (has_form(pool, pool_count, c.form)) continue;
        pool[pool_count++] = c;
    }
    if (pool_count < CARAVAN_MIN_DECK) return 0u;
    const uint32_t max_pick = u32_min(pool_count, u32_min(out_cap, CARAVAN_MAX_DECK));
    const uint32_t want = CARAVAN_MIN_DECK + caravan_rng_below(rng, max_pick - CARAVAN_MIN_DECK + 1u);
    for (uint32_t i = pool_count - 1u; i > 0u; --i) {
        const uint32_t j = caravan_rng_below(rng, i + 1u);
        const CaravanCard tmp = pool[i];
        pool[i] = pool[j];
        pool[j] = tmp;
    }
    for (uint32_t i = 0; i < want; ++i) out[i] = pool[i];
    return want;
}

uint32_t caravan_funds(const CaravanPurse &purse) {
    if (!purse_valid(purse)) return 0u;
    uint64_t total = purse.caps;
    for (uint32_t i = 0; i < purse.other_count; ++i) {
        const uint64_t v = purse.other[i].value;
        const uint64_t c = purse.other[i].count;
        if (v == 0u || c == 0u) continue;
        const uint64_t add = c > UINT64_MAX / v ? UINT64_MAX : v * c;
        total = total > UINT64_MAX - add ? UINT64_MAX : total + add;
    }
    return total > UINT32_MAX ? UINT32_MAX : uint32_t(total);
}

bool caravan_pay_ante(CaravanPurse &purse, uint32_t amount, uint32_t *change_out) {
    if (!purse_valid(purse) || caravan_funds(purse) < amount) return false;
    return purse_pay_partial(purse, amount, change_out) == 0u;
}

void caravan_bet_init(CaravanBet &bet, const CaravanPurse &player, const CaravanPurse &opp_carry, const CaravanPurse &opp_merchant, uint32_t max_bet_bp) {
    bet = {};
    const uint32_t pf = caravan_funds(player);
    const uint32_t of = sat_add_u32(caravan_funds(opp_carry), caravan_funds(opp_merchant));
    const uint32_t bp = u32_min(max_bet_bp, CARAVAN_BET_BP_SCALE);
    const uint64_t bid64 = (uint64_t(of) * uint64_t(bp)) / CARAVAN_BET_BP_SCALE;
    const uint32_t bid = bid64 > UINT32_MAX ? UINT32_MAX : uint32_t(bid64);
    const uint32_t cap_limit = u32_min(u32_min(pf, of), UINT32_MAX / 2u);
    const uint32_t max_ante = sat_add_u64_to_u32(bid, bid / 2u);
    bet.bid = bid;
    bet.player_funds = pf;
    bet.opp_funds = of;
    bet.max_ante = u32_min(max_ante, cap_limit);
}

bool caravan_bet_auto_match(CaravanBet &bet) {
    if (bet.accepted || bet.settled) return false;
    bet.ante = u32_min(bet.bid, bet.max_ante);
    bet.pot = bet.ante * 2u;
    return true;
}

bool caravan_bet_raise(CaravanBet &bet) {
    if (bet.accepted || bet.settled || bet.bid == 0u || bet.ante >= bet.max_ante) return false;
    const uint32_t step = bet.bid / 10u ? bet.bid / 10u : 1u;
    const uint32_t next = sat_add_u32(bet.ante, step);
    bet.ante = u32_min(next, bet.max_ante);
    bet.pot = bet.ante * 2u;
    return true;
}

bool caravan_bet_accept(CaravanBet &bet, CaravanPurse &player) {
    if (bet.accepted || bet.settled) return false;
    if (bet.ante == 0u && bet.bid != 0u) return false;
    if (bet.ante > bet.max_ante || bet.ante > UINT32_MAX / 2u) return false;
    if (!caravan_pay_ante(player, bet.ante, nullptr)) return false;
    bet.pot = bet.ante * 2u;
    bet.accepted = 1u;
    return true;
}

bool caravan_bet_settle(CaravanBet &bet, CaravanPurse &player, CaravanPurse &opp_carry, CaravanPurse &opp_merchant, CaravanRecord &rec, bool player_won) {
    if (!bet.accepted || bet.settled) return false;
    if (!purse_valid(player) || !purse_valid(opp_carry) || !purse_valid(opp_merchant)) return false;
    if (player_won) {
        const uint32_t merch_funds = caravan_funds(opp_merchant);
        const uint32_t carry_funds = caravan_funds(opp_carry);
        if (uint64_t(merch_funds) + uint64_t(carry_funds) < uint64_t(bet.ante)) return false;
        if (UINT32_MAX - player.caps < bet.pot) return false;
        const uint32_t from_merch = u32_min(merch_funds, bet.ante);
        const uint32_t from_carry = bet.ante - from_merch;
        if (from_merch > 0u) purse_pay_partial(opp_merchant, from_merch, nullptr);
        if (from_carry > 0u) purse_pay_partial(opp_carry, from_carry, nullptr);
        player.caps += bet.pot;
        rec.wins = sat_add_u32(rec.wins, 1u);
        rec.winnings = sat_add_u32(rec.winnings, bet.ante);
        if (bet.ante > rec.biggest_ante) rec.biggest_ante = bet.ante;
    } else {
        if (UINT32_MAX - opp_carry.caps < bet.ante) return false;
        opp_carry.caps += bet.ante;
        rec.games_lost = sat_add_u32(rec.games_lost, 1u);
        rec.losses = sat_add_u32(rec.losses, bet.ante);
    }
    bet.accepted = 0u;
    bet.settled = 1u;
    return true;
}

static void shuffle_cards(CaravanCard *cards, uint32_t count, uint32_t &rng) {
    if (count < 2u) return;
    for (uint32_t i = count - 1u; i > 0u; --i) {
        const uint32_t j = caravan_rng_below(rng, i + 1u);
        const CaravanCard tmp = cards[i];
        cards[i] = cards[j];
        cards[j] = tmp;
    }
}

static void draw_one(CaravanSide &s) {
    if (s.deck_count > 0u && s.hand_count < CARAVAN_HAND_SIZE) {
        s.hand[s.hand_count++] = s.deck[--s.deck_count];
    }
}

static void remove_hand_card(CaravanSide &s, uint8_t index) {
    for (uint8_t i = index; i + 1u < s.hand_count; ++i) s.hand[i] = s.hand[i + 1u];
    s.hand[--s.hand_count] = {};
}

static bool side_tracks_filled(const CaravanTable &table, uint8_t side) {
    for (uint32_t t = 0; t < CARAVAN_TRACKS; ++t)
        if (table.tracks[side][t].count == 0u) return false;
    return true;
}

static void hash_u8(uint64_t &h, uint8_t v) {
    h ^= v;
    h *= 1099511628211ull;
}

static void hash_u32(uint64_t &h, uint32_t v) {
    hash_u8(h, uint8_t(v));
    hash_u8(h, uint8_t(v >> 8));
    hash_u8(h, uint8_t(v >> 16));
    hash_u8(h, uint8_t(v >> 24));
}

static void hash_card(uint64_t &h, const CaravanCard &c) {
    hash_u32(h, c.form);
    hash_u8(h, c.suit);
    hash_u8(h, c.rank);
}

static void finish_turn(CaravanGame &g, uint8_t actor) {
    uint32_t p_sold = 0u;
    uint32_t o_sold = 0u;
    for (uint32_t t = 0; t < CARAVAN_TRACKS; ++t) {
        const uint8_t w = caravan_track_winner(g.table.tracks[CARAVAN_SIDE_PLAYER][t], g.table.tracks[CARAVAN_SIDE_OPPONENT][t]);
        g.sold[t] = w;
        if (w == CARAVAN_SIDE_PLAYER) ++p_sold;
        else if (w == CARAVAN_SIDE_OPPONENT) ++o_sold;
    }
    if (p_sold + o_sold == CARAVAN_TRACKS) {
        g.phase = CARAVAN_PHASE_OVER;
        g.end_reason = CARAVAN_END_SOLD;
        g.winner = p_sold > o_sold ? CARAVAN_SIDE_PLAYER : CARAVAN_SIDE_OPPONENT;
        return;
    }
    if (g.side[actor].hand_count == 0u && g.side[actor].deck_count == 0u) {
        g.phase = CARAVAN_PHASE_OVER;
        g.end_reason = CARAVAN_END_EMPTY;
        g.winner = uint8_t(1u - actor);
        return;
    }
    if (g.phase == CARAVAN_PHASE_OPENING && side_tracks_filled(g.table, CARAVAN_SIDE_PLAYER) && side_tracks_filled(g.table, CARAVAN_SIDE_OPPONENT)) {
        g.phase = CARAVAN_PHASE_WAR;
        g.side[CARAVAN_SIDE_PLAYER].opening_done = 1u;
        g.side[CARAVAN_SIDE_OPPONENT].opening_done = 1u;
    }
    g.turn = uint8_t(1u - actor);
}

bool caravan_start(CaravanGame &g, const CaravanCard *player_deck, uint32_t player_count, const CaravanCard *opp_deck, uint32_t opp_count, uint32_t seed) {
    if (!caravan_deck_valid(player_deck, player_count) || !caravan_deck_valid(opp_deck, opp_count)) return false;
    g = {};
    g.rng = caravan_rng_seed(seed);
    g.initial_cards = player_count + opp_count;
    g.phase = CARAVAN_PHASE_OPENING;
    g.turn = CARAVAN_SIDE_OPPONENT;
    g.winner = CARAVAN_SIDE_NONE;
    g.end_reason = CARAVAN_END_NONE;
    for (uint32_t t = 0; t < CARAVAN_TRACKS; ++t) g.sold[t] = CARAVAN_SIDE_NONE;

    const CaravanCard *decks[2] = {player_deck, opp_deck};
    const uint32_t counts[2] = {player_count, opp_count};
    for (uint32_t s = 0; s < 2u; ++s) {
        CaravanSide &side = g.side[s];
        uint16_t faces = 0u;
        for (uint32_t i = 0; i < counts[s]; ++i) {
            side.deck[i] = decks[s][i];
            if (caravan_card_is_face(decks[s][i])) ++faces;
        }
        side.deck_count = uint16_t(counts[s]);
        side.deck_total = uint16_t(counts[s]);
        side.deck_faces = faces;
        shuffle_cards(side.deck, side.deck_count, g.rng);
        for (uint32_t i = 0; i < CARAVAN_HAND_SIZE; ++i) draw_one(side);
    }
    return true;
}

uint32_t caravan_track_value(const CaravanTrack &track) {
    const uint32_t n = u32_min(track.count, CARAVAN_MAX_TRACK_CARDS);
    uint32_t total = 0u;
    for (uint32_t i = 0; i < n; ++i) {
        const CaravanSlot &slot = track.slots[i];
        const uint32_t m_count = u32_min(slot.mod_count, CARAVAN_MAX_MODS);
        uint32_t kings = 0u;
        for (uint32_t m = 0; m < m_count; ++m)
            if (slot.mods[m].rank == CARAVAN_RANK_KING) ++kings;
        total += uint32_t(slot.base.rank) << kings;
    }
    return total;
}

uint8_t caravan_track_suit(const CaravanTrack &track) {
    if (track.count == 0u) return 0u;
    const uint32_t last = u32_min(track.count, CARAVAN_MAX_TRACK_CARDS) - 1u;
    const CaravanSlot &slot = track.slots[last];
    uint8_t suit = slot.base.suit;
    const uint32_t m_count = u32_min(slot.mod_count, CARAVAN_MAX_MODS);
    for (uint32_t m = 0; m < m_count; ++m)
        if (slot.mods[m].rank == CARAVAN_RANK_QUEEN) suit = slot.mods[m].suit;
    return suit;
}

uint8_t caravan_track_dir(const CaravanTrack &track) {
    const uint32_t n = u32_min(track.count, CARAVAN_MAX_TRACK_CARDS);
    if (n < 2u) return CARAVAN_DIR_NONE;
    const uint8_t prev = track.slots[n - 2u].base.rank;
    const uint8_t last = track.slots[n - 1u].base.rank;
    uint8_t dir = CARAVAN_DIR_NONE;
    if (last > prev) dir = CARAVAN_DIR_UP;
    else if (last < prev) dir = CARAVAN_DIR_DOWN;
    else return CARAVAN_DIR_NONE;
    const CaravanSlot &slot = track.slots[n - 1u];
    const uint32_t m_count = u32_min(slot.mod_count, CARAVAN_MAX_MODS);
    for (uint32_t m = 0; m < m_count; ++m) {
        if (slot.mods[m].rank == CARAVAN_RANK_QUEEN) {
            dir = dir == CARAVAN_DIR_UP ? CARAVAN_DIR_DOWN : CARAVAN_DIR_UP;
        }
    }
    return dir;
}

uint8_t caravan_track_winner(const CaravanTrack &player_track, const CaravanTrack &opp_track) {
    const uint32_t vp = caravan_track_value(player_track);
    const uint32_t vo = caravan_track_value(opp_track);
    const bool p_in = vp >= 21u && vp <= 26u;
    const bool o_in = vo >= 21u && vo <= 26u;
    if (p_in && (!o_in || vp > vo)) return CARAVAN_SIDE_PLAYER;
    if (o_in && (!p_in || vo > vp)) return CARAVAN_SIDE_OPPONENT;
    return CARAVAN_SIDE_NONE;
}

static bool can_play_number(const CaravanGame &g, const CaravanCard &card, uint8_t side, uint8_t track_idx) {
    if (side != g.turn || track_idx >= CARAVAN_TRACKS) return false;
    const CaravanTrack &track = g.table.tracks[side][track_idx];
    if (track.count >= CARAVAN_MAX_TRACK_CARDS) return false;
    if (!g.side[side].opening_done) return track.count == 0u;
    if (track.count == 0u) return true;
    const uint8_t last_rank = track.slots[track.count - 1u].base.rank;
    if (card.rank == last_rank) return false;
    if (track.count == 1u) return true;
    if (card.suit == caravan_track_suit(track)) return true;
    const uint8_t dir = caravan_track_dir(track);
    if (dir == CARAVAN_DIR_NONE) return true;
    return dir == CARAVAN_DIR_UP ? card.rank > last_rank : card.rank < last_rank;
}

static bool can_play_face(const CaravanGame &g, const CaravanCard &card, uint8_t side, uint8_t track_idx, uint8_t slot_idx) {
    if (g.phase != CARAVAN_PHASE_WAR || side > 1u || track_idx >= CARAVAN_TRACKS) return false;
    const CaravanTrack &track = g.table.tracks[side][track_idx];
    if (track.count == 0u || slot_idx >= track.count) return false;
    if (card.rank == CARAVAN_RANK_JACK) return true;
    const CaravanSlot &slot = track.slots[slot_idx];
    if (slot.mod_count >= CARAVAN_MAX_MODS) return false;
    if (card.rank == CARAVAN_RANK_QUEEN) return slot_idx + 1u == track.count;
    return card.rank == CARAVAN_RANK_KING || card.rank == CARAVAN_RANK_JOKER;
}

static void remove_slot(CaravanTrack &track, uint8_t slot_idx) {
    for (uint8_t i = slot_idx; i + 1u < track.count; ++i) track.slots[i] = track.slots[i + 1u];
    track.slots[--track.count] = {};
}

static void apply_joker(CaravanTable &table, uint8_t target_side, uint8_t target_track, uint8_t target_slot, const CaravanCard &target_base) {
    const bool by_suit = target_base.rank == CARAVAN_RANK_ACE;
    for (uint8_t si = 0; si < 2u; ++si) {
        for (uint8_t ti = 0; ti < CARAVAN_TRACKS; ++ti) {
            CaravanTrack &tr = table.tracks[si][ti];
            const uint8_t old_count = tr.count;
            uint8_t w = 0u;
            for (uint8_t k = 0; k < old_count; ++k) {
                const bool is_target = si == target_side && ti == target_track && k == target_slot;
                const CaravanCard &b = tr.slots[k].base;
                const bool hit = by_suit ? (b.suit == target_base.suit) : (b.rank == target_base.rank);
                if (is_target || !hit) {
                    if (w != k) tr.slots[w] = tr.slots[k];
                    ++w;
                }
            }
            for (uint8_t k = w; k < old_count; ++k) tr.slots[k] = {};
            tr.count = w;
        }
    }
}

bool caravan_can_move(const CaravanGame &g, const CaravanMove &m) {
    if (g.phase == CARAVAN_PHASE_OVER || g.turn > 1u) return false;
    const uint8_t me = g.turn;
    const CaravanSide &s = g.side[me];
    if (s.hand_count > CARAVAN_HAND_SIZE) return false;
    if (m.kind == CARAVAN_MOVE_DISCARD_CARD) return m.hand_index < s.hand_count;
    if (m.kind == CARAVAN_MOVE_DISCARD_TRACK) {
        return g.phase == CARAVAN_PHASE_WAR && m.target_side == me && m.target_track < CARAVAN_TRACKS &&
               g.table.tracks[me][m.target_track].count > 0u;
    }
    if (m.kind != CARAVAN_MOVE_PLAY_CARD) return false;
    if (m.hand_index >= s.hand_count || m.target_side > 1u || m.target_track >= CARAVAN_TRACKS) return false;
    const CaravanCard &card = s.hand[m.hand_index];
    if (caravan_card_is_number(card)) return can_play_number(g, card, m.target_side, m.target_track);
    if (caravan_card_is_face(card)) return can_play_face(g, card, m.target_side, m.target_track, m.target_slot);
    return false;
}

bool caravan_apply(CaravanGame &g, const CaravanMove &m) {
    if (!caravan_can_move(g, m)) return false;
    const uint8_t me = g.turn;
    CaravanSide &s = g.side[me];
    if (m.kind == CARAVAN_MOVE_DISCARD_CARD) {
        remove_hand_card(s, m.hand_index);
        draw_one(s);
    } else if (m.kind == CARAVAN_MOVE_DISCARD_TRACK) {
        g.table.tracks[me][m.target_track] = {};
    } else {
        const CaravanCard card = s.hand[m.hand_index];
        remove_hand_card(s, m.hand_index);
        CaravanTrack &track = g.table.tracks[m.target_side][m.target_track];
        if (caravan_card_is_number(card)) {
            CaravanSlot &slot = track.slots[track.count++];
            slot = {};
            slot.base = card;
            if (!s.opening_done) {
                if (side_tracks_filled(g.table, me)) s.opening_done = 1u;
            } else {
                draw_one(s);
            }
        } else {
            if (card.rank == CARAVAN_RANK_JACK) {
                remove_slot(track, m.target_slot);
            } else {
                CaravanSlot &slot = track.slots[m.target_slot];
                slot.mods[slot.mod_count++] = card;
                if (card.rank == CARAVAN_RANK_JOKER) {
                    const CaravanCard target_base = slot.base;
                    apply_joker(g.table, m.target_side, m.target_track, m.target_slot, target_base);
                }
            }
            draw_one(s);
        }
    }
    ++g.moves;
    finish_turn(g, me);
    return true;
}

bool caravan_forfeit(CaravanGame &g) {
    if (g.phase == CARAVAN_PHASE_OVER || g.turn > 1u) return false;
    g.phase = CARAVAN_PHASE_OVER;
    g.end_reason = CARAVAN_END_FORFEIT;
    g.winner = uint8_t(1u - g.turn);
    return true;
}

uint64_t caravan_digest(const CaravanGame &g) {
    uint64_t h = 14695981039346656037ull;
    for (uint32_t s = 0; s < 2u; ++s) {
        for (uint32_t t = 0; t < CARAVAN_TRACKS; ++t) {
            const CaravanTrack &tr = g.table.tracks[s][t];
            const uint32_t n = u32_min(tr.count, CARAVAN_MAX_TRACK_CARDS);
            hash_u8(h, uint8_t(n));
            for (uint32_t i = 0; i < n; ++i) {
                const CaravanSlot &sl = tr.slots[i];
                hash_card(h, sl.base);
                const uint32_t mc = u32_min(sl.mod_count, CARAVAN_MAX_MODS);
                hash_u8(h, uint8_t(mc));
                for (uint32_t m = 0; m < mc; ++m) hash_card(h, sl.mods[m]);
            }
        }
        const CaravanSide &side = g.side[s];
        const uint32_t dc = u32_min(side.deck_count, CARAVAN_MAX_DECK);
        hash_u32(h, dc);
        for (uint32_t i = 0; i < dc; ++i) hash_card(h, side.deck[i]);
        const uint32_t hc = u32_min(side.hand_count, CARAVAN_HAND_SIZE);
        hash_u8(h, uint8_t(hc));
        for (uint32_t i = 0; i < hc; ++i) hash_card(h, side.hand[i]);
        hash_u32(h, side.deck_total);
        hash_u32(h, side.deck_faces);
        hash_u8(h, side.opening_done);
    }
    hash_u32(h, g.rng);
    hash_u32(h, g.initial_cards);
    hash_u32(h, g.moves);
    hash_u8(h, g.phase);
    hash_u8(h, g.turn);
    hash_u8(h, g.winner);
    hash_u8(h, g.end_reason);
    for (uint32_t t = 0; t < CARAVAN_TRACKS; ++t) hash_u8(h, g.sold[t]);
    return h;
}

static int32_t score_board_state(const CaravanGame &g, uint8_t me, uint8_t mod_side, uint8_t mod_track, const CaravanTrack *mod_ptr, uint32_t hand_after, bool is_attack, uint32_t skill, bool is_discard_card, uint32_t &rng) {
    const uint8_t opp = uint8_t(1u - me);
    uint32_t my_sold = 0u;
    uint32_t opp_sold = 0u;
    int32_t score = 0;

    for (uint32_t t = 0; t < CARAVAN_TRACKS; ++t) {
        const CaravanTrack &pt = (mod_ptr && mod_side == CARAVAN_SIDE_PLAYER && mod_track == t) ? *mod_ptr : g.table.tracks[CARAVAN_SIDE_PLAYER][t];
        const CaravanTrack &ot = (mod_ptr && mod_side == CARAVAN_SIDE_OPPONENT && mod_track == t) ? *mod_ptr : g.table.tracks[CARAVAN_SIDE_OPPONENT][t];
        const uint32_t vp = caravan_track_value(pt);
        const uint32_t vo = caravan_track_value(ot);
        const uint32_t mv = me == CARAVAN_SIDE_PLAYER ? vp : vo;
        const uint32_t ov = me == CARAVAN_SIDE_PLAYER ? vo : vp;
        const uint8_t my_cnt = me == CARAVAN_SIDE_PLAYER ? pt.count : ot.count;
        const uint8_t w = caravan_track_winner(pt, ot);
        if (w == me) {
            ++my_sold;
            score += 400 + int32_t(mv - 21u) * 15;
        } else if (w == opp) {
            ++opp_sold;
            score -= 400 + int32_t(ov - 21u) * 15;
        } else {
            if (mv >= 21u && mv <= 26u) score += 180;
            else if (mv > 26u) score -= 350 + int32_t(mv - 26u) * 10;
            else if (mv > 0u) score += int32_t(mv) * 12;

            if (ov > 26u) score += 180;
            else if (ov >= 21u && ov <= 26u) score -= 180;
            else if (ov > 0u) score -= int32_t(ov) * 8;
        }
        if (g.phase == CARAVAN_PHASE_OPENING && my_cnt > 0u) score += 120;
    }

    if (my_sold + opp_sold == CARAVAN_TRACKS) return my_sold > opp_sold ? 100000 : -100000;
    if (hand_after == 0u && g.side[me].deck_count == 0u) return -100000;

    if (my_sold == 2u) score += 220;
    if (opp_sold == 2u) score -= 260;
    if (is_discard_card) score -= 140;
    if (is_attack) score -= int32_t(((1000u - skill) * 500u) / 1000u);
    const uint32_t noise = ((1000u - skill) * 350u) / 1000u;
    if (noise > 0u) score += int32_t(caravan_rng_below(rng, noise * 2u + 1u)) - int32_t(noise);
    return score;
}

static int32_t score_table_after_joker(const CaravanGame &g, const CaravanTable &table, uint8_t me, uint32_t hand_after, bool is_attack, uint32_t skill, uint32_t &rng) {
    const uint8_t opp = uint8_t(1u - me);
    uint32_t my_sold = 0u;
    uint32_t opp_sold = 0u;
    int32_t score = 0;

    for (uint32_t t = 0; t < CARAVAN_TRACKS; ++t) {
        const CaravanTrack &pt = table.tracks[CARAVAN_SIDE_PLAYER][t];
        const CaravanTrack &ot = table.tracks[CARAVAN_SIDE_OPPONENT][t];
        const uint32_t vp = caravan_track_value(pt);
        const uint32_t vo = caravan_track_value(ot);
        const uint32_t mv = me == CARAVAN_SIDE_PLAYER ? vp : vo;
        const uint32_t ov = me == CARAVAN_SIDE_PLAYER ? vo : vp;
        const uint8_t w = caravan_track_winner(pt, ot);
        if (w == me) {
            ++my_sold;
            score += 400 + int32_t(mv - 21u) * 15;
        } else if (w == opp) {
            ++opp_sold;
            score -= 400 + int32_t(ov - 21u) * 15;
        } else {
            if (mv >= 21u && mv <= 26u) score += 180;
            else if (mv > 26u) score -= 350 + int32_t(mv - 26u) * 10;
            else if (mv > 0u) score += int32_t(mv) * 12;

            if (ov > 26u) score += 180;
            else if (ov >= 21u && ov <= 26u) score -= 180;
            else if (ov > 0u) score -= int32_t(ov) * 8;
        }
    }

    if (my_sold + opp_sold == CARAVAN_TRACKS) return my_sold > opp_sold ? 100000 : -100000;
    if (hand_after == 0u && g.side[me].deck_count == 0u) return -100000;

    if (my_sold == 2u) score += 220;
    if (opp_sold == 2u) score -= 260;
    if (is_attack) score -= int32_t(((1000u - skill) * 500u) / 1000u);
    const uint32_t noise = ((1000u - skill) * 350u) / 1000u;
    if (noise > 0u) score += int32_t(caravan_rng_below(rng, noise * 2u + 1u)) - int32_t(noise);
    return score;
}

uint32_t caravan_ai_skill(uint32_t total_cards, uint32_t face_cards) {
    if (total_cards == 0u) return 0u;
    const uint64_t t = total_cards;
    const uint64_t f = face_cards;
    if (f * 100u <= t * 10u) return 0u;
    if (f * 100u >= t * 35u) return 1000u;
    return uint32_t((f * 4000u - t * 400u) / t);
}

bool caravan_ai_choose(const CaravanGame &g, uint32_t &rng, CaravanMove &out) {
    if (g.phase == CARAVAN_PHASE_OVER || g.turn > 1u) return false;
    const uint8_t me = g.turn;
    const uint8_t opp = uint8_t(1u - me);
    const CaravanSide &s = g.side[me];
    if (s.hand_count == 0u || s.hand_count > CARAVAN_HAND_SIZE) return false;

    const uint32_t skill = caravan_ai_skill(s.deck_total, s.deck_faces);
    const uint32_t hand_with_draw = s.deck_count > 0u ? s.hand_count : uint32_t(s.hand_count - 1u);
    bool have_best = false;
    int32_t best_score = 0;
    CaravanMove best_move = {};

    auto consider = [&](const CaravanMove &mv, int32_t score) {
        if (!have_best || score > best_score) {
            have_best = true;
            best_score = score;
            best_move = mv;
        }
    };

    // Canonical order: PLAY_CARD across hand and targets, then DISCARD_TRACK, then DISCARD_CARD.
    for (uint8_t hi = 0; hi < s.hand_count; ++hi) {
        const CaravanCard &card = s.hand[hi];
        if (caravan_card_is_number(card)) {
            const uint32_t ha = s.opening_done ? hand_with_draw : uint32_t(s.hand_count - 1u);
            for (uint8_t tt = 0; tt < CARAVAN_TRACKS; ++tt) {
                const CaravanMove mv = {CARAVAN_MOVE_PLAY_CARD, hi, me, tt, 0u, {0, 0, 0}};
                if (!caravan_can_move(g, mv)) continue;
                CaravanTrack scratch = g.table.tracks[me][tt];
                CaravanSlot &slot = scratch.slots[scratch.count++];
                slot = {};
                slot.base = card;
                consider(mv, score_board_state(g, me, me, tt, &scratch, ha, false, skill, false, rng));
            }
        } else if (caravan_card_is_face(card)) {
            for (uint8_t ts = 0; ts < 2u; ++ts) {
                for (uint8_t tt = 0; tt < CARAVAN_TRACKS; ++tt) {
                    const uint8_t tc = uint8_t(u32_min(g.table.tracks[ts][tt].count, CARAVAN_MAX_TRACK_CARDS));
                    for (uint8_t sl = 0; sl < tc; ++sl) {
                        const CaravanMove mv = {CARAVAN_MOVE_PLAY_CARD, hi, ts, tt, sl, {0, 0, 0}};
                        if (!caravan_can_move(g, mv)) continue;
                        const bool is_attack = ts == opp;
                        if (card.rank == CARAVAN_RANK_JOKER) {
                            CaravanTable table_copy = g.table;
                            CaravanSlot &slot = table_copy.tracks[ts][tt].slots[sl];
                            slot.mods[slot.mod_count++] = card;
                            const CaravanCard target_base = slot.base;
                            apply_joker(table_copy, ts, tt, sl, target_base);
                            consider(mv, score_table_after_joker(g, table_copy, me, hand_with_draw, is_attack, skill, rng));
                        } else {
                            CaravanTrack scratch = g.table.tracks[ts][tt];
                            if (card.rank == CARAVAN_RANK_JACK) remove_slot(scratch, sl);
                            else scratch.slots[sl].mods[scratch.slots[sl].mod_count++] = card;
                            consider(mv, score_board_state(g, me, ts, tt, &scratch, hand_with_draw, is_attack, skill, false, rng));
                        }
                    }
                }
            }
        }
    }

    for (uint8_t tt = 0; tt < CARAVAN_TRACKS; ++tt) {
        const CaravanMove mv = {CARAVAN_MOVE_DISCARD_TRACK, 0u, me, tt, 0u, {0, 0, 0}};
        if (!caravan_can_move(g, mv)) continue;
        const CaravanTrack empty_track = {};
        consider(mv, score_board_state(g, me, me, tt, &empty_track, s.hand_count, false, skill, false, rng));
    }

    for (uint8_t hi = 0; hi < s.hand_count; ++hi) {
        const CaravanMove mv = {CARAVAN_MOVE_DISCARD_CARD, hi, 0u, 0u, 0u, {0, 0, 0}};
        if (!caravan_can_move(g, mv)) continue;
        consider(mv, score_board_state(g, me, CARAVAN_SIDE_NONE, 0u, nullptr, hand_with_draw, false, skill, true, rng));
    }

    if (!have_best) return false;
    out = best_move;
    return true;
}

uint32_t caravan_ai_think_ms(uint32_t &rng) {
    return 800u + caravan_rng_below(rng, 601u);
}

} // namespace play
