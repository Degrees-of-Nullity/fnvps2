// Pure rules for the card game Caravan (laws 60.1 to 60.13, docs/caravan.md).
// Knows no console, draws nothing, reads no file, uses zero heap and zero floats.
#pragma once
#include <cstddef>
#include <cstdint>

namespace play {

constexpr uint32_t CARAVAN_MIN_DECK = 30;
constexpr uint32_t CARAVAN_MAX_DECK = 272;
constexpr uint32_t CARAVAN_MAX_CURRENCIES = 8;
constexpr uint32_t CARAVAN_BET_BP_SCALE = 10000;
constexpr uint32_t CARAVAN_HAND_SIZE = 8;
constexpr uint32_t CARAVAN_TRACKS = 3;
constexpr uint32_t CARAVAN_MAX_MODS = 3;
constexpr uint32_t CARAVAN_MAX_TRACK_CARDS = 24;

enum : uint8_t {
    CARAVAN_SIDE_PLAYER = 0,
    CARAVAN_SIDE_OPPONENT = 1,
    CARAVAN_SIDE_NONE = 2,
};

enum : uint8_t {
    CARAVAN_PHASE_OPENING = 0,
    CARAVAN_PHASE_WAR = 1,
    CARAVAN_PHASE_OVER = 2,
};

enum : uint8_t {
    CARAVAN_DIR_NONE = 0,
    CARAVAN_DIR_UP = 1,
    CARAVAN_DIR_DOWN = 2,
};

enum : uint8_t {
    CARAVAN_END_NONE = 0,
    CARAVAN_END_SOLD = 1,
    CARAVAN_END_EMPTY = 2,
    CARAVAN_END_FORFEIT = 3,
};

enum : uint8_t {
    CARAVAN_MOVE_PLAY_CARD = 0,
    CARAVAN_MOVE_DISCARD_CARD = 1,
    CARAVAN_MOVE_DISCARD_TRACK = 2,
};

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

struct CaravanSlot {
    CaravanCard base;
    CaravanCard mods[CARAVAN_MAX_MODS];
    uint8_t mod_count;
    uint8_t pad[3];
};

struct CaravanTrack {
    CaravanSlot slots[CARAVAN_MAX_TRACK_CARDS];
    uint8_t count;
    uint8_t pad[3];
};

struct CaravanTable {
    CaravanTrack tracks[2][CARAVAN_TRACKS];
};

struct CaravanSide {
    CaravanCard deck[CARAVAN_MAX_DECK];
    CaravanCard hand[CARAVAN_HAND_SIZE];
    uint16_t deck_count;
    uint16_t deck_total;
    uint16_t deck_faces;
    uint8_t hand_count;
    uint8_t opening_done;
};

struct CaravanMove {
    uint8_t kind;
    uint8_t hand_index;
    uint8_t target_side;
    uint8_t target_track;
    uint8_t target_slot;
    uint8_t pad[3];
};

struct CaravanGame {
    CaravanTable table;
    CaravanSide side[2];
    uint32_t rng;
    uint32_t initial_cards;
    uint32_t moves;
    uint8_t phase;
    uint8_t turn;
    uint8_t winner;
    uint8_t end_reason;
    uint8_t sold[CARAVAN_TRACKS];
    uint8_t pad[1];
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
static_assert(sizeof(CaravanSlot) == 36);
static_assert(sizeof(CaravanTrack) == 868);
static_assert(sizeof(CaravanTable) == 5208);
static_assert(sizeof(CaravanSide) == 2248);
static_assert(sizeof(CaravanMove) == 8);
static_assert(sizeof(CaravanGame) == 9724);
static_assert(sizeof(CaravanCurrency) == 8);
static_assert(sizeof(CaravanPurse) == 72);
static_assert(sizeof(CaravanBet) == 28);
static_assert(sizeof(CaravanRecord) == 20);

// Deterministic xorshift32 PRNG (identical on every PC and on the PS2 EE).
uint32_t caravan_rng_seed(uint32_t seed);
uint32_t caravan_rng_next(uint32_t &rng);
uint32_t caravan_rng_below(uint32_t &rng, uint32_t limit);

// Cards and decks (law 60.1).
bool caravan_card_valid(const CaravanCard &card);
bool caravan_card_is_number(const CaravanCard &card);
bool caravan_card_is_face(const CaravanCard &card);
bool caravan_deck_valid(const CaravanCard *cards, uint32_t count);
uint32_t caravan_randomize_deck(const CaravanCard *owned, uint32_t owned_count, CaravanCard *out, uint32_t out_cap, uint32_t &rng);

// Betting and currencies (law 60.2).
uint32_t caravan_funds(const CaravanPurse &purse);
bool caravan_pay_ante(CaravanPurse &purse, uint32_t amount, uint32_t *change_out);
void caravan_bet_init(CaravanBet &bet, const CaravanPurse &player, const CaravanPurse &opp_carry, const CaravanPurse &opp_merchant, uint32_t max_bet_bp);
bool caravan_bet_auto_match(CaravanBet &bet);
bool caravan_bet_raise(CaravanBet &bet);
bool caravan_bet_accept(CaravanBet &bet, CaravanPurse &player);
bool caravan_bet_settle(CaravanBet &bet, CaravanPurse &player, CaravanPurse &opp_carry, CaravanPurse &opp_merchant, CaravanRecord &rec, bool player_won);

// Match rules (laws 60.3 to 60.11, 60.13).
bool caravan_start(CaravanGame &g, const CaravanCard *player_deck, uint32_t player_count, const CaravanCard *opp_deck, uint32_t opp_count, uint32_t seed);
uint32_t caravan_track_value(const CaravanTrack &track);
uint8_t caravan_track_suit(const CaravanTrack &track);
uint8_t caravan_track_dir(const CaravanTrack &track);
uint8_t caravan_track_winner(const CaravanTrack &player_track, const CaravanTrack &opp_track);
bool caravan_can_move(const CaravanGame &g, const CaravanMove &m);
bool caravan_apply(CaravanGame &g, const CaravanMove &m);
bool caravan_forfeit(CaravanGame &g);
uint64_t caravan_digest(const CaravanGame &g);

// Opponent skill and move selection (laws 60.12, 60.13).
uint32_t caravan_ai_skill(uint32_t total_cards, uint32_t face_cards);
bool caravan_ai_choose(const CaravanGame &g, uint32_t &rng, CaravanMove &out);
uint32_t caravan_ai_think_ms(uint32_t &rng);

} // namespace play
