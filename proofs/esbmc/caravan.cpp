// ESBMC bounded check for Caravan track scoring, derived suit/direction, and track winner rules (laws 60.4, 60.9, 60.13).
#include "play/caravan.cpp"

#include "any.h"

namespace {

void init_slot(play::CaravanSlot &sl, uint32_t base_form) {
    sl.base = {base_form, uint8_t(below(4) + 1u), uint8_t(below(10) + 1u), {0, 0}};
    sl.mod_count = uint8_t(below(play::CARAVAN_MAX_MODS + 1u));
    for (uint8_t m = 0; m < play::CARAVAN_MAX_MODS; ++m) {
        sl.mods[m] = {base_form + 100u + m, uint8_t(below(4) + 1u), uint8_t(below(2) ? play::CARAVAN_RANK_KING : play::CARAVAN_RANK_QUEEN), {0, 0}};
    }
}

play::CaravanTrack any_track(uint32_t base_form) {
    play::CaravanTrack tr = {};
    tr.count = uint8_t(below(4));
    init_slot(tr.slots[0], base_form);
    init_slot(tr.slots[1], base_form + 1u);
    init_slot(tr.slots[2], base_form + 2u);
    return tr;
}

} // namespace

int main() {
    const play::CaravanTrack p = any_track(10u);
    const play::CaravanTrack o = any_track(40u);

    const uint32_t vp = play::caravan_track_value(p);
    const uint32_t vo = play::caravan_track_value(o);
    law(vp <= 240u && vo <= 240u, "three slots worth at most 3 * 80");

    const uint8_t suit_p = play::caravan_track_suit(p);
    law(suit_p <= 4u, "track suit stays in 0..4");
    law((p.count == 0u) == (suit_p == 0u), "empty track has no suit");

    const uint8_t dir_p = play::caravan_track_dir(p);
    law(dir_p <= 2u, "track direction stays in 0..2");
    if (p.count < 2u || p.slots[p.count - 1u].base.rank == p.slots[p.count - 2u].base.rank) {
        law(dir_p == play::CARAVAN_DIR_NONE, "short or equal-adjacent track has no direction");
    }

    const uint8_t w = play::caravan_track_winner(p, o);
    const bool p_wins = vp >= 21u && vp <= 26u && (vo < 21u || vo > 26u || vp > vo);
    const bool o_wins = vo >= 21u && vo <= 26u && (vp < 21u || vp > 26u || vo > vp);
    law((w == play::CARAVAN_SIDE_PLAYER) == p_wins, "player win condition matches rule");
    law((w == play::CARAVAN_SIDE_OPPONENT) == o_wins, "opponent win condition matches rule");
    if (vp == vo) law(w == play::CARAVAN_SIDE_NONE, "tie sells neither track");
    if (w != play::CARAVAN_SIDE_NONE) reached();
    return 0;
}
