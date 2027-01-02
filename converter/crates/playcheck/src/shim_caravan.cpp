// FFI bridge for Caravan rules and opponent (runtime/play/caravan.h).
#include "caravan.h"

extern "C" {

uint32_t caravan_ffi_rng_seed(uint32_t seed) { return play::caravan_rng_seed(seed); }
uint32_t caravan_ffi_rng_next(uint32_t *rng) { return play::caravan_rng_next(*rng); }
uint32_t caravan_ffi_rng_below(uint32_t *rng, uint32_t limit) { return play::caravan_rng_below(*rng, limit); }

int caravan_ffi_card_valid(const play::CaravanCard *card) { return play::caravan_card_valid(*card) ? 1 : 0; }
int caravan_ffi_card_is_number(const play::CaravanCard *card) { return play::caravan_card_is_number(*card) ? 1 : 0; }
int caravan_ffi_card_is_face(const play::CaravanCard *card) { return play::caravan_card_is_face(*card) ? 1 : 0; }
int caravan_ffi_deck_valid(const play::CaravanCard *cards, uint32_t count) { return play::caravan_deck_valid(cards, count) ? 1 : 0; }
uint32_t caravan_ffi_randomize_deck(const play::CaravanCard *owned, uint32_t owned_count, play::CaravanCard *out, uint32_t out_cap, uint32_t *rng) {
    return play::caravan_randomize_deck(owned, owned_count, out, out_cap, *rng);
}

uint32_t caravan_ffi_funds(const play::CaravanPurse *purse) { return play::caravan_funds(*purse); }
int caravan_ffi_pay_ante(play::CaravanPurse *purse, uint32_t amount, uint32_t *change_out) {
    return play::caravan_pay_ante(*purse, amount, change_out) ? 1 : 0;
}
void caravan_ffi_bet_init(play::CaravanBet *bet, const play::CaravanPurse *player, const play::CaravanPurse *opp_carry, const play::CaravanPurse *opp_merchant, uint32_t max_bet_bp) {
    play::caravan_bet_init(*bet, *player, *opp_carry, *opp_merchant, max_bet_bp);
}
int caravan_ffi_bet_auto_match(play::CaravanBet *bet) { return play::caravan_bet_auto_match(*bet) ? 1 : 0; }
int caravan_ffi_bet_raise(play::CaravanBet *bet) { return play::caravan_bet_raise(*bet) ? 1 : 0; }
int caravan_ffi_bet_accept(play::CaravanBet *bet, play::CaravanPurse *player) { return play::caravan_bet_accept(*bet, *player) ? 1 : 0; }
int caravan_ffi_bet_settle(play::CaravanBet *bet, play::CaravanPurse *player, play::CaravanPurse *opp_carry, play::CaravanPurse *opp_merchant, play::CaravanRecord *rec, int player_won) {
    return play::caravan_bet_settle(*bet, *player, *opp_carry, *opp_merchant, *rec, player_won != 0) ? 1 : 0;
}

} // extern "C"
