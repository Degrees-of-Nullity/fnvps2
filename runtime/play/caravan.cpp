// Pure rules for the card game Caravan (laws 59.1 to 59.12, docs/caravan.md).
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
    const uint64_t bid64 = (uint64_t(of) / CARAVAN_BET_BP_SCALE) * uint64_t(bp) +
                           ((uint64_t(of) % CARAVAN_BET_BP_SCALE) * uint64_t(bp)) / CARAVAN_BET_BP_SCALE;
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

} // namespace play
