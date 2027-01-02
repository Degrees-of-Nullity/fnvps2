// Pure rules for the card game Caravan (laws 59.1 to 59.12, docs/caravan.md).
// Knows no console, draws nothing, reads no file, uses zero heap and zero floats.
#pragma once
#include <cstddef>
#include <cstdint>

namespace play {

constexpr uint32_t CARAVAN_MIN_DECK = 30;
constexpr uint32_t CARAVAN_MAX_DECK = 272;
constexpr uint32_t CARAVAN_MAX_CURRENCIES = 8;
constexpr uint32_t CARAVAN_BET_BP_SCALE = 10000;

enum : uint8_t {
    CARAVAN_SUIT_HEARTS = 1,
    CARAVAN_SUIT_SPADES = 2,
    CARAVAN_SUIT_DIAMONDS = 3,
    CARAVAN_SUIT_CLUBS = 4,
    CARAVAN_SUIT_JOKER = 5,
};

enum : uint8_t {
    CARAVAN_RANK_ACE = 1,
    CARAVAN_RANK_JACK = 12,
    CARAVAN_RANK_QUEEN = 13,
    CARAVAN_RANK_KING = 14,
    CARAVAN_RANK_JOKER = 15,
};

struct CaravanCard {
    uint32_t form;
    uint8_t suit;
    uint8_t rank;
    uint8_t pad[2];
};

struct CaravanCurrency {
    uint32_t value;
    uint32_t count;
};

struct CaravanPurse {
    uint32_t caps;
    CaravanCurrency other[CARAVAN_MAX_CURRENCIES];
    uint32_t other_count;
};

struct CaravanBet {
    uint32_t bid;
    uint32_t ante;
    uint32_t max_ante;
    uint32_t player_funds;
    uint32_t opp_funds;
    uint32_t pot;
    uint8_t accepted;
    uint8_t settled;
    uint8_t pad[2];
};

struct CaravanRecord {
    uint32_t winnings;
    uint32_t losses;
    uint32_t wins;
    uint32_t games_lost;
    uint32_t biggest_ante;
};

static_assert(sizeof(CaravanCard) == 8);
static_assert(sizeof(CaravanCurrency) == 8);
static_assert(sizeof(CaravanPurse) == 72);
static_assert(sizeof(CaravanBet) == 28);
static_assert(sizeof(CaravanRecord) == 20);

// Deterministic xorshift32 PRNG (identical on every PC and on the PS2 EE).
uint32_t caravan_rng_seed(uint32_t seed);
uint32_t caravan_rng_next(uint32_t &rng);
uint32_t caravan_rng_below(uint32_t &rng, uint32_t limit);

// Cards and decks (law 59.1).
bool caravan_card_valid(const CaravanCard &card);
bool caravan_card_is_number(const CaravanCard &card);
bool caravan_card_is_face(const CaravanCard &card);
bool caravan_deck_valid(const CaravanCard *cards, uint32_t count);
uint32_t caravan_randomize_deck(const CaravanCard *owned, uint32_t owned_count, CaravanCard *out, uint32_t out_cap, uint32_t &rng);

// Betting and currencies (law 59.2).
uint32_t caravan_funds(const CaravanPurse &purse);
bool caravan_pay_ante(CaravanPurse &purse, uint32_t amount, uint32_t *change_out);
void caravan_bet_init(CaravanBet &bet, const CaravanPurse &player, const CaravanPurse &opp_carry, const CaravanPurse &opp_merchant, uint32_t max_bet_bp);
bool caravan_bet_auto_match(CaravanBet &bet);
bool caravan_bet_raise(CaravanBet &bet);
bool caravan_bet_accept(CaravanBet &bet, CaravanPurse &player);
bool caravan_bet_settle(CaravanBet &bet, CaravanPurse &player, CaravanPurse &opp_carry, CaravanPurse &opp_merchant, CaravanRecord &rec, bool player_won);

} // namespace play
