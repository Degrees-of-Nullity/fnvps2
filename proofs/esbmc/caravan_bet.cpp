// ESBMC bounded check for 32-bit Caravan betting per-purse transfers and double-settle refusal (law 60.2).
#include "play/caravan.cpp"

#include "any.h"

int main() {
    play::CaravanPurse pl = {};
    play::CaravanPurse oc = {};
    play::CaravanPurse om = {};
    pl.caps = nondet_uint();
    oc.caps = nondet_uint();
    om.caps = nondet_uint();
    const uint64_t total_before = uint64_t(pl.caps) + uint64_t(oc.caps) + uint64_t(om.caps);
    only(total_before <= UINT32_MAX);

    const uint32_t pl0 = pl.caps;
    const uint32_t oc0 = oc.caps;
    const uint32_t om0 = om.caps;
    const uint32_t pf = pl0;
    const uint32_t of = oc0 + om0;
    const uint32_t bid = nondet_uint();
    only(bid <= of);
    const uint32_t min_funds = pf < of ? pf : of;
    const uint32_t cap_limit = min_funds < (UINT32_MAX / 2u) ? min_funds : (UINT32_MAX / 2u);
    const uint64_t max64 = uint64_t(bid) + uint64_t(bid / 2u);
    const uint32_t max_ante = max64 < cap_limit ? uint32_t(max64) : cap_limit;

    play::CaravanBet bet = {};
    bet.bid = bid;
    bet.player_funds = pf;
    bet.opp_funds = of;
    bet.max_ante = max_ante;
    // Arbitrary legal ante (division-free) covers auto-match and every possible raise step.
    bet.ante = nondet_uint();
    only(bet.ante <= bet.max_ante);

    play::CaravanRecord rec = {};
    const bool won = below(2) != 0u;
    if (play::caravan_bet_accept(bet, pl)) {
        law(bet.pot == bet.ante * 2u, "pot equals twice ante");
        law(play::caravan_bet_settle(bet, pl, oc, om, rec, won), "accepted bet settles");
        const uint32_t pl_s = pl.caps;
        const uint32_t oc_s = oc.caps;
        const uint32_t om_s = om.caps;
        if (won) {
            const uint32_t from_m = om0 < bet.ante ? om0 : bet.ante;
            const uint32_t from_c = bet.ante - from_m;
            law(pl_s == pl0 + bet.ante, "winner gains exact ante");
            law(om_s == om0 - from_m, "merchant pays first");
            law(oc_s == oc0 - from_c, "carry pays remainder");
        } else {
            law(pl_s == pl0 - bet.ante, "loser pays exact ante");
            law(oc_s == oc0 + bet.ante && om_s == om0, "opponent carry gains exact ante");
        }
        law(!play::caravan_bet_settle(bet, pl, oc, om, rec, won), "bet never settles twice");
        law(pl.caps == pl_s && oc.caps == oc_s && om.caps == om_s, "refused second settle leaves purses unchanged");
        reached();
    }
    return 0;
}
