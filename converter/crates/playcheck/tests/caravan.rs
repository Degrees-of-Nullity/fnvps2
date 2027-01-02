//! Tests for the pure Caravan rules and opponent (`runtime/play/caravan.h`, laws 59.1 to 59.12).

use playcheck::caravan::*;
use std::collections::HashSet;

fn standard_deck(count: usize, base_form: u32) -> Vec<Card> {
    let ranks = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14];
    let mut cards = Vec::with_capacity(count);
    let mut idx = 0usize;
    while cards.len() < count {
        if idx % 54 == 52 || idx % 54 == 53 {
            cards.push(Card::new(base_form + idx as u32, SUIT_JOKER, RANK_JOKER));
        } else {
            let suit = ((idx % 54) / 13) as u8 + 1;
            let rank = ranks[(idx % 54) % 13];
            cards.push(Card::new(base_form + idx as u32, suit, rank));
        }
        idx += 1;
    }
    cards
}

fn purse_with(caps: u32, other: &[(u32, u32)]) -> Purse {
    let mut p = Purse { caps, other: [Currency::default(); MAX_CURRENCIES], other_count: other.len() as u32 };
    for (i, &(value, count)) in other.iter().enumerate() {
        p.other[i] = Currency { value, count };
    }
    p
}

/// 59.1: Valid card suits/ranks, deck size bounds (30..=272), unique non-zero forms, and deterministic randomize.
#[test]
fn caravan_deck_validity_and_randomize() {
    assert_eq!(std::mem::size_of::<Card>(), 8);
    assert_eq!(std::mem::size_of::<Currency>(), 8);
    assert_eq!(std::mem::size_of::<Purse>(), 72);
    assert_eq!(std::mem::size_of::<Bet>(), 28);
    assert_eq!(std::mem::size_of::<Record>(), 20);

    // Valid cards: suits 1..=4 with ranks 1..=10 or 12..=14; suit 5 with rank 15.
    for suit in 1..=4u8 {
        for rank in [1, 2, 5, 10] {
            let c = Card::new(100, suit, rank);
            assert!(card_valid(&c) && card_is_number(&c) && !card_is_face(&c));
        }
        for rank in [12, 13, 14] {
            let c = Card::new(100, suit, rank);
            assert!(card_valid(&c) && !card_is_number(&c) && card_is_face(&c));
        }
        assert!(!card_valid(&Card::new(100, suit, 0)));
        assert!(!card_valid(&Card::new(100, suit, 11)));
        assert!(!card_valid(&Card::new(100, suit, 15)));
    }
    let joker = Card::new(200, SUIT_JOKER, RANK_JOKER);
    assert!(card_valid(&joker) && !card_is_number(&joker) && card_is_face(&joker));
    assert!(!card_valid(&Card::new(200, SUIT_JOKER, 1)));
    assert!(!card_valid(&Card::new(200, 0, 1)));
    assert!(!card_valid(&Card::new(200, 6, 1)));

    // Deck bounds and uniqueness.
    assert!(!deck_valid(&standard_deck(29, 1)));
    assert!(deck_valid(&standard_deck(30, 1)));
    assert!(deck_valid(&standard_deck(272, 1)));
    assert!(!deck_valid(&standard_deck(273, 1)));

    let mut dup = standard_deck(30, 1);
    dup[17].form = dup[3].form;
    assert!(!deck_valid(&dup), "duplicate form must be refused");

    let mut zero_form = standard_deck(30, 1);
    zero_form[0].form = 0;
    assert!(!deck_valid(&zero_form), "zero form must be refused");

    let mut bad_card = standard_deck(30, 1);
    bad_card[10].rank = 11;
    assert!(!deck_valid(&bad_card), "rank 11 must be refused");

    // Randomize deduplicates valid cards, ignores invalid cards, picks 30..=min(unique, 272), deterministically.
    let mut owned = standard_deck(54, 1000);
    owned.push(owned[0]); // duplicate
    owned.push(Card::new(0, 1, 2)); // zero form
    owned.push(Card::new(9999, 1, 11)); // invalid rank
    let mut out_a = [Card::default(); MAX_DECK];
    let mut out_b = [Card::default(); MAX_DECK];
    let mut rng_a = rng_seed(0x1234_5678);
    let mut rng_b = rng_seed(0x1234_5678);
    let na = randomize_deck(&owned, &mut out_a, &mut rng_a);
    let nb = randomize_deck(&owned, &mut out_b, &mut rng_b);
    assert_eq!(na, nb);
    assert!((MIN_DECK..=54).contains(&na));
    assert_eq!(&out_a[..na], &out_b[..nb]);
    assert!(deck_valid(&out_a[..na]));
    let forms: HashSet<u32> = out_a[..na].iter().map(|c| c.form).collect();
    assert_eq!(forms.len(), na);

    // Fewer than 30 unique valid cards returns 0.
    let too_small = standard_deck(29, 500);
    assert_eq!(randomize_deck(&too_small, &mut out_a, &mut rng_a), 0);

    // Seed determinism and zero-seed safety.
    let mut z = rng_seed(0);
    assert_ne!(z, 0);
    let r1 = rng_next(&mut z);
    assert_ne!(r1, 0);
}

/// 59.2: Betting bounds, currency payment order (lowest value up, caps change, merchant first), conservation, and record.
#[test]
fn caravan_bet_currencies_and_payout() {
    // Ringo example from spec §3 and §7: opponent has 216 caps, max_bet = 25% (2500 bp) -> bid 54.
    // Player holds 18 caps -> Auto Match = 18, Raise cannot exceed 18, pot = 36, net record = 18.
    let mut player = purse_with(18, &[]);
    let mut opp_carry = purse_with(216, &[]);
    let mut opp_merch = purse_with(0, &[]);
    let mut rec = Record::default();
    let mut bet = bet_init(&player, &opp_carry, &opp_merch, 2500);
    assert_eq!(bet.bid, 54);
    assert_eq!(bet.max_ante, 18);
    assert_eq!(bet.ante, 0);
    // Cannot accept ante 0 when bid > 0 (open question 7).
    assert!(!bet_accept(&mut bet, &mut player));
    assert!(bet_auto_match(&mut bet));
    assert_eq!(bet.ante, 18);
    assert_eq!(bet.pot, 36);
    assert!(!bet_raise(&mut bet));
    assert!(bet_accept(&mut bet, &mut player));
    assert_eq!(player.caps, 0);
    // Cannot accept twice.
    assert!(!bet_accept(&mut bet, &mut player));
    assert!(bet_settle(&mut bet, &mut player, &mut opp_carry, &mut opp_merch, &mut rec, true));
    assert_eq!(player.caps, 36);
    assert_eq!(opp_carry.caps, 198);
    assert_eq!(rec, Record { winnings: 18, losses: 0, wins: 1, games_lost: 0, biggest_ante: 18 });
    // Cannot settle twice.
    assert!(!bet_settle(&mut bet, &mut player, &mut opp_carry, &mut opp_merch, &mut rec, true));

    // Raise adds max(1, bid / 10) up to bid + bid / 2.
    let mut rich = purse_with(1000, &[]);
    let mut opp = purse_with(400, &[]);
    let mut empty = purse_with(0, &[]);
    let mut rbet = bet_init(&rich, &opp, &empty, 2500);
    assert_eq!(rbet.bid, 100);
    assert_eq!(rbet.max_ante, 150);
    assert!(bet_auto_match(&mut rbet));
    for expected in [110, 120, 130, 140, 150] {
        assert!(bet_raise(&mut rbet));
        assert_eq!(rbet.ante, expected);
        assert_eq!(rbet.pot, expected * 2);
    }
    assert!(!bet_raise(&mut rbet));
    assert!(bet_accept(&mut rbet, &mut rich));
    let mut rrec = Record::default();
    assert!(bet_settle(&mut rbet, &mut rich, &mut opp, &mut empty, &mut rrec, false));
    assert_eq!(rich.caps, 850);
    assert_eq!(opp.caps, 550);
    assert_eq!(rrec, Record { winnings: 0, losses: 150, wins: 0, games_lost: 1, biggest_ante: 0 });

    // Broke opponent (bid == 0) allows free game (Accept at 0).
    let mut p0 = purse_with(50, &[]);
    let mut o0 = purse_with(0, &[]);
    let mut m0 = purse_with(0, &[]);
    let mut fbet = bet_init(&p0, &o0, &m0, 5000);
    assert_eq!(fbet.bid, 0);
    assert!(bet_accept(&mut fbet, &mut p0));
    let mut frec = Record::default();
    assert!(bet_settle(&mut fbet, &mut p0, &mut o0, &mut m0, &mut frec, true));
    assert_eq!(p0.caps, 50);
    assert_eq!(frec.wins, 1);

    // Other currencies: unsorted order still spends caps first, then lowest value up, returning overpay in caps.
    // 2 caps + 2x$20 + 1x$5 + 1x$1 = 48. Paying 10: 2 caps + 1x$1 + 2x$5? (only 1x$5) -> 2+1+5 = 8, then 1x$20 -> overpay 18 returned as caps.
    let mut multi = purse_with(2, &[(20, 2), (5, 1), (1, 1)]);
    assert_eq!(funds(&multi), 48);
    let change = pay_ante(&mut multi, 10).unwrap();
    assert_eq!(change, 18);
    assert_eq!(multi.caps, 18);
    assert_eq!(multi.other[0].count, 1); // $20 left
    assert_eq!(multi.other[1].count, 0); // $5 spent
    assert_eq!(multi.other[2].count, 0); // $1 spent
    assert_eq!(funds(&multi), 38);

    // Opponent pays merchant container first; total cap value is conserved.
    let mut pl = purse_with(100, &[]);
    let mut oc = purse_with(50, &[]);
    let mut om = purse_with(10, &[(25, 2)]); // 60 in merchant
    let total_before = funds(&pl) + funds(&oc) + funds(&om);
    let mut mbet = bet_init(&pl, &oc, &om, 5000);
    assert_eq!(mbet.bid, 55);
    assert!(bet_auto_match(&mut mbet));
    assert!(bet_accept(&mut mbet, &mut pl));
    let mut mrec = Record::default();
    assert!(bet_settle(&mut mbet, &mut pl, &mut oc, &mut om, &mut mrec, true));
    assert_eq!(funds(&om), 5, "merchant container (60) pays 55 first, leaving 5");
    assert_eq!(funds(&oc), 50, "carry untouched");
    assert_eq!(funds(&pl), 155);
    assert_eq!(funds(&pl) + funds(&oc) + funds(&om), total_before);

    // Overflow protection: huge funds do not wrap bid or pot.
    let huge = purse_with(u32::MAX, &[(100, 100)]);
    assert_eq!(funds(&huge), u32::MAX);
    let hbet = bet_init(&huge, &huge, &huge, 10_000);
    assert_eq!(hbet.bid, u32::MAX);
    assert_eq!(hbet.max_ante, u32::MAX / 2);
}
