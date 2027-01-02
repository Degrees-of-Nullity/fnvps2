//! Tests for the pure Caravan rules and opponent (`runtime/play/caravan.h`, laws 60.1 to 60.13).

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

/// 60.1: Valid card suits/ranks, deck size bounds (30..=272), unique non-zero forms, and deterministic randomize.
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

/// 60.2: Betting bounds, currency payment order (lowest value up, caps change, merchant first), conservation, and record.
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

    // Overflow protection: huge funds do not wrap bid or pot across boundary and out-of-range basis points.
    let huge = purse_with(u32::MAX, &[(100, 100)]);
    assert_eq!(funds(&huge), u32::MAX);
    for (bp, expected_bid) in [
        (0u32, 0u32),
        (1, u32::MAX / 10_000),
        (9_999, ((u32::MAX as u64 * 9_999) / 10_000) as u32),
        (10_000, u32::MAX),
        (50_000, u32::MAX),
    ] {
        let hbet = bet_init(&huge, &huge, &huge, bp);
        assert_eq!(hbet.bid, expected_bid, "bp={bp}");
        assert!(hbet.bid <= hbet.opp_funds);
        assert!(hbet.max_ante <= u32::MAX / 2);
    }
    let hbet = bet_init(&huge, &huge, &huge, 10_000);
    assert_eq!(hbet.max_ante, u32::MAX / 2);
}

fn set_hand(g: &mut Game, side: usize, cards: &[Card]) {
    g.side[side].hand_count = cards.len() as u8;
    for (i, &c) in cards.iter().enumerate() {
        g.side[side].hand[i] = c;
    }
}

fn set_track(g: &mut Game, side: usize, track: usize, cards: &[Card]) {
    g.table.tracks[side][track].count = cards.len() as u8;
    for (i, &c) in cards.iter().enumerate() {
        g.table.tracks[side][track].slots[i] = Slot { base: c, mods: [Card::default(); MAX_MODS], mod_count: 0, pad: [0; 3] };
    }
}

fn blank_game(phase: u8, turn: u8) -> Game {
    let mut g = Game::default();
    g.phase = phase;
    g.turn = turn;
    g.side[0].opening_done = u8::from(phase == PHASE_WAR);
    g.side[1].opening_done = u8::from(phase == PHASE_WAR);
    g
}

/// 60.3: 8-card deal, opponent starts, opening refuses face cards and Discard Track, asymmetric opening, permanent transition to WAR.
#[test]
fn caravan_opening_rules_and_transition() {
    assert_eq!(std::mem::size_of::<Slot>(), 36);
    assert_eq!(std::mem::size_of::<Track>(), 868);
    assert_eq!(std::mem::size_of::<Table>(), 5208);
    assert_eq!(std::mem::size_of::<Side>(), 2248);
    assert_eq!(std::mem::size_of::<Move>(), 8);
    assert_eq!(std::mem::size_of::<Game>(), 9724);

    let deck = standard_deck(30, 1);
    assert!(start(&deck[..29], &deck, 1).is_none());
    let g = start(&deck, &deck, 42).expect("valid decks start a game");
    assert_eq!(g.phase, PHASE_OPENING);
    assert_eq!(g.turn, SIDE_OPPONENT);
    assert_eq!(g.side[0].hand_count, 8);
    assert_eq!(g.side[1].hand_count, 8);
    assert_eq!(g.side[0].deck_count, 22);
    assert_eq!(g.side[1].deck_count, 22);

    // Build an exact asymmetric opening scenario.
    let mut og = blank_game(PHASE_OPENING, SIDE_OPPONENT);
    set_hand(&mut og, 1, &[Card::new(1, SUIT_HEARTS, 5), Card::new(2, SUIT_HEARTS, 6), Card::new(3, SUIT_HEARTS, 7), Card::new(4, SUIT_HEARTS, 8), Card::new(5, SUIT_SPADES, RANK_KING)]);
    set_hand(&mut og, 0, &[Card::new(10, SUIT_CLUBS, 4), Card::new(11, SUIT_CLUBS, 5), Card::new(12, SUIT_CLUBS, 6), Card::new(13, SUIT_CLUBS, 9)]);
    og.side[1].deck[0] = Card::new(20, SUIT_DIAMONDS, 3);
    og.side[1].deck_count = 1;
    og.side[0].deck[0] = Card::new(21, SUIT_DIAMONDS, 4);
    og.side[0].deck_count = 1;

    // Face card and Discard Track refused in Opening.
    assert!(!can_move(&og, &Move::play(4, SIDE_OPPONENT, 0, 0)));
    assert!(!can_move(&og, &Move::discard_track(SIDE_OPPONENT, 0)));

    // Opponent places 5H on track 0 (no draw).
    assert!(apply(&mut og, &Move::play(0, SIDE_OPPONENT, 0, 0)));
    assert_eq!(og.side[1].hand_count, 4);
    assert_eq!(og.side[1].deck_count, 1);
    assert_eq!(og.turn, SIDE_PLAYER);

    // Player discards a card and draws 1 (still opening, track 0 empty).
    assert!(apply(&mut og, &Move::discard_card(0)));
    assert_eq!(og.side[0].hand_count, 4);
    assert_eq!(og.side[0].deck_count, 0);

    // Opponent fills track 1 (cannot stack on non-empty track 0 yet).
    assert!(!can_move(&og, &Move::play(0, SIDE_OPPONENT, 0, 0)));
    assert!(apply(&mut og, &Move::play(0, SIDE_OPPONENT, 1, 0)));
    // Player fills track 0.
    assert!(apply(&mut og, &Move::play(0, SIDE_PLAYER, 0, 0)));
    // Opponent fills track 2 -> opening_done[1] = 1, still PHASE_OPENING because player has empty tracks.
    assert!(apply(&mut og, &Move::play(0, SIDE_OPPONENT, 2, 0)));
    assert_eq!(og.side[1].opening_done, 1);
    assert_eq!(og.phase, PHASE_OPENING);
    // Player fills track 1.
    assert!(apply(&mut og, &Move::play(0, SIDE_PLAYER, 1, 0)));
    // Now opponent already has 3 filled tracks while still in OPENING: may stack on own track (and draws 1), NOT face card or Discard Track.
    assert!(!can_move(&og, &Move::play(1, SIDE_OPPONENT, 0, 0))); // King refused in opening
    assert!(!can_move(&og, &Move::discard_track(SIDE_OPPONENT, 0)));
    assert!(apply(&mut og, &Move::play(0, SIDE_OPPONENT, 0, 0))); // 8H stacks on 5H (same suit & up) and draws
    assert_eq!(og.side[1].deck_count, 0);
    assert_eq!(og.table.tracks[1][0].count, 2);
    assert_eq!(og.phase, PHASE_OPENING);

    // Player fills track 2 -> all 6 tracks non-empty -> permanent transition to PHASE_WAR.
    assert!(apply(&mut og, &Move::play(0, SIDE_PLAYER, 2, 0)));
    assert_eq!(og.phase, PHASE_WAR);
    assert_eq!(og.side[0].opening_done, 1);
    assert_eq!(og.side[1].opening_done, 1);
    // Discard Track now allowed in WAR, and discarding a track does not revert to OPENING.
    assert!(apply(&mut og, &Move::discard_track(SIDE_OPPONENT, 2)));
    assert_eq!(og.table.tracks[1][2].count, 0);
    assert_eq!(og.phase, PHASE_WAR);
}

/// 60.4: Numbered/Ace placement rules (own track only, repeat rank forbidden, direction or suit, 24-card cap).
#[test]
fn caravan_numbered_suit_and_direction() {
    let mut g = blank_game(PHASE_WAR, SIDE_PLAYER);
    set_track(&mut g, 0, 0, &[Card::new(1, SUIT_HEARTS, 4), Card::new(2, SUIT_SPADES, 7)]);
    assert_eq!(track_dir(&g.table.tracks[0][0]), DIR_UP);
    assert_eq!(track_suit(&g.table.tracks[0][0]), SUIT_SPADES);

    set_hand(
        &mut g,
        0,
        &[
            Card::new(10, SUIT_CLUBS, 7),  // repeat rank -> forbidden even with different suit
            Card::new(11, SUIT_SPADES, 7), // repeat rank -> forbidden even with same suit
            Card::new(12, SUIT_CLUBS, 9),  // UP -> allowed
            Card::new(13, SUIT_CLUBS, 3),  // wrong suit & wrong dir -> forbidden
            Card::new(14, SUIT_SPADES, 3), // same suit reverses dir -> allowed
            Card::new(15, SUIT_SPADES, RANK_ACE),
        ],
    );
    // Cannot play numbered card onto opponent's track.
    assert!(!can_move(&g, &Move::play(2, SIDE_OPPONENT, 0, 0)));
    assert!(!can_move(&g, &Move::play(0, SIDE_PLAYER, 0, 0)));
    assert!(!can_move(&g, &Move::play(1, SIDE_PLAYER, 0, 0)));
    assert!(can_move(&g, &Move::play(2, SIDE_PLAYER, 0, 0)));
    assert!(!can_move(&g, &Move::play(3, SIDE_PLAYER, 0, 0)));
    assert!(can_move(&g, &Move::play(4, SIDE_PLAYER, 0, 0)));
    assert!(can_move(&g, &Move::play(5, SIDE_PLAYER, 0, 0)));

    // Equal adjacent base ranks leave direction NONE (either direction allowed, repeat rank still forbidden).
    let mut eq = blank_game(PHASE_WAR, SIDE_PLAYER);
    set_track(&mut eq, 0, 0, &[Card::new(1, SUIT_HEARTS, 5), Card::new(2, SUIT_SPADES, 5)]);
    assert_eq!(track_dir(&eq.table.tracks[0][0]), DIR_NONE);
    set_hand(&mut eq, 0, &[Card::new(3, SUIT_CLUBS, 2), Card::new(4, SUIT_CLUBS, 9), Card::new(5, SUIT_CLUBS, 5)]);
    assert!(can_move(&eq, &Move::play(0, SIDE_PLAYER, 0, 0)));
    assert!(can_move(&eq, &Move::play(1, SIDE_PLAYER, 0, 0)));
    assert!(!can_move(&eq, &Move::play(2, SIDE_PLAYER, 0, 0)));

    // Track capacity cap: 24 cards refuses a 25th numbered card.
    let mut full = blank_game(PHASE_WAR, SIDE_PLAYER);
    let mut alternating = Vec::new();
    for i in 0..MAX_TRACK_CARDS {
        alternating.push(Card::new(100 + i as u32, SUIT_HEARTS, if i % 2 == 0 { 1 } else { 2 }));
    }
    set_track(&mut full, 0, 0, &alternating);
    set_hand(&mut full, 0, &[Card::new(200, SUIT_HEARTS, 3)]);
    assert!(!can_move(&full, &Move::play(0, SIDE_PLAYER, 0, 0)));
}

/// 60.9: Track values, 21..26 selling, tie blocking, bust handling, 3-track sale before out-of-cards, empty loss, and forfeit.
#[test]
fn caravan_value_sale_and_end_conditions() {
    let mk = |vals: &[u8]| -> Track {
        let mut t = Track::default();
        t.count = vals.len() as u8;
        for (i, &v) in vals.iter().enumerate() {
            t.slots[i].base = Card::new((i + 1) as u32, SUIT_HEARTS, v);
        }
        t
    };
    // 20 not sold; 21 sold; 26 sold; 27 bust.
    let mut p = mk(&[10, 10]);
    let mut o = mk(&[10, 9]);
    assert_eq!(track_value(&p), 20);
    assert_eq!(track_winner(&p, &o), SIDE_NONE);
    p = mk(&[10, 10, 1]);
    assert_eq!(track_value(&p), 21);
    assert_eq!(track_winner(&p, &o), SIDE_PLAYER);
    o = mk(&[10, 10, 1]);
    assert_eq!(track_winner(&p, &o), SIDE_NONE, "tie sells neither");
    p = mk(&[10, 10, 6]);
    o = mk(&[10, 10, 5]);
    assert_eq!(track_value(&p), 26);
    assert_eq!(track_winner(&p, &o), SIDE_PLAYER);
    p = mk(&[10, 10, 7]);
    assert_eq!(track_value(&p), 27);
    assert_eq!(track_winner(&p, &o), SIDE_OPPONENT, "bust loses track to in-range opponent");

    // Final-card 3-track sale wins even when the acting player has 0 cards left in hand and deck (open question 6).
    let mut g = blank_game(PHASE_WAR, SIDE_PLAYER);
    set_track(&mut g, 0, 0, &[Card::new(1, SUIT_HEARTS, 10), Card::new(2, SUIT_HEARTS, 9), Card::new(3, SUIT_HEARTS, 5)]); // 24
    set_track(&mut g, 1, 0, &[Card::new(4, SUIT_CLUBS, 10), Card::new(5, SUIT_CLUBS, 10), Card::new(6, SUIT_CLUBS, 1)]); // 21
    set_track(&mut g, 0, 1, &[Card::new(7, SUIT_SPADES, 10), Card::new(8, SUIT_SPADES, 10), Card::new(9, SUIT_SPADES, 2)]); // 22
    set_track(&mut g, 1, 1, &[Card::new(10, SUIT_DIAMONDS, 10), Card::new(11, SUIT_DIAMONDS, 10), Card::new(12, SUIT_DIAMONDS, 7)]); // 27 bust
    set_track(&mut g, 0, 2, &[Card::new(13, SUIT_CLUBS, 10), Card::new(14, SUIT_CLUBS, 6)]); // 16
    set_track(&mut g, 1, 2, &[Card::new(15, SUIT_HEARTS, 10), Card::new(16, SUIT_HEARTS, 9)]); // 19
    set_hand(&mut g, 0, &[Card::new(17, SUIT_CLUBS, 5)]); // brings track 2 to 21 -> 3-0 win
    assert!(apply(&mut g, &Move::play(0, SIDE_PLAYER, 2, 0)));
    assert_eq!(g.phase, PHASE_OVER);
    assert_eq!(g.end_reason, END_SOLD);
    assert_eq!(g.winner, SIDE_PLAYER);
    assert_eq!(g.sold, [SIDE_PLAYER, SIDE_PLAYER, SIDE_PLAYER]);

    // Running out of cards without all 3 tracks sold loses.
    let mut e = blank_game(PHASE_WAR, SIDE_PLAYER);
    set_track(&mut e, 0, 0, &[Card::new(1, SUIT_HEARTS, 10)]);
    set_track(&mut e, 1, 0, &[Card::new(2, SUIT_HEARTS, 10)]);
    set_hand(&mut e, 0, &[Card::new(3, SUIT_HEARTS, 2)]);
    assert!(apply(&mut e, &Move::discard_card(0)));
    assert_eq!(e.phase, PHASE_OVER);
    assert_eq!(e.end_reason, END_EMPTY);
    assert_eq!(e.winner, SIDE_OPPONENT);

    // Forfeit ends immediately for the other side, and cannot forfeit twice.
    let mut fg = blank_game(PHASE_WAR, SIDE_PLAYER);
    assert!(forfeit(&mut fg));
    assert_eq!(fg.phase, PHASE_OVER);
    assert_eq!(fg.end_reason, END_FORFEIT);
    assert_eq!(fg.winner, SIDE_OPPONENT);
    assert!(!forfeit(&mut fg));
}

/// 60.5: Jack removes target slot and all modifiers on any track, even at 3 modifiers, preserving order and re-deriving suit/dir.
#[test]
fn caravan_jack_removes_card_and_modifiers() {
    let mut g = blank_game(PHASE_WAR, SIDE_PLAYER);
    set_track(&mut g, 1, 0, &[Card::new(1, SUIT_HEARTS, 5), Card::new(2, SUIT_CLUBS, 7), Card::new(3, SUIT_SPADES, 5)]);
    // Attach 3 modifiers onto middle slot (7C) -> Jack must still be legal.
    g.table.tracks[1][0].slots[1].mods = [
        Card::new(4, SUIT_HEARTS, RANK_KING),
        Card::new(5, SUIT_SPADES, RANK_KING),
        Card::new(6, SUIT_DIAMONDS, RANK_KING),
    ];
    g.table.tracks[1][0].slots[1].mod_count = 3;
    // Attach Queen onto last slot of own track 0 to confirm removing it restores prior suit/dir.
    set_track(&mut g, 0, 0, &[Card::new(10, SUIT_HEARTS, 3), Card::new(11, SUIT_HEARTS, 8), Card::new(12, SUIT_SPADES, 9)]);
    g.table.tracks[0][0].slots[2].mods[0] = Card::new(13, SUIT_DIAMONDS, RANK_QUEEN);
    g.table.tracks[0][0].slots[2].mod_count = 1;
    assert_eq!(track_suit(&g.table.tracks[0][0]), SUIT_DIAMONDS);
    assert_eq!(track_dir(&g.table.tracks[0][0]), DIR_DOWN);

    set_hand(&mut g, 0, &[Card::new(20, SUIT_CLUBS, RANK_JACK), Card::new(21, SUIT_HEARTS, RANK_JACK)]);
    set_hand(&mut g, 1, &[Card::new(30, SUIT_CLUBS, 2)]);
    g.side[0].deck[0] = Card::new(40, SUIT_HEARTS, 2);
    g.side[0].deck_count = 1;
    g.side[1].deck[0] = Card::new(41, SUIT_HEARTS, 3);
    g.side[1].deck_count = 1;

    assert!(can_move(&g, &Move::play(0, SIDE_OPPONENT, 0, 1)));
    assert!(apply(&mut g, &Move::play(0, SIDE_OPPONENT, 0, 1)));
    // 5H, 5S remain -> equal adjacent ranks -> DIR_NONE, value 10.
    assert_eq!(g.table.tracks[1][0].count, 2);
    assert_eq!(g.table.tracks[1][0].slots[0].base.rank, 5);
    assert_eq!(g.table.tracks[1][0].slots[1].base.rank, 5);
    assert_eq!(track_value(&g.table.tracks[1][0]), 10);
    assert_eq!(track_dir(&g.table.tracks[1][0]), DIR_NONE);

    assert!(apply(&mut g, &Move::discard_card(0)));
    // Jack removes own last card (9S+QD), restoring 3H, 8H -> suit HEARTS, dir UP.
    assert!(apply(&mut g, &Move::play(0, SIDE_PLAYER, 0, 2)));
    assert_eq!(g.table.tracks[0][0].count, 2);
    assert_eq!(track_suit(&g.table.tracks[0][0]), SUIT_HEARTS);
    assert_eq!(track_dir(&g.table.tracks[0][0]), DIR_UP);
    // Out-of-range slot refused for Jack.
    g.turn = SIDE_PLAYER;
    g.side[0].hand[0] = Card::new(22, SUIT_SPADES, RANK_JACK);
    g.side[0].hand_count = 1;
    assert!(!can_move(&g, &Move::play(0, SIDE_OPPONENT, 0, 5)));
}

/// 60.6: Queen goes only on the last card (under 3 mods), flips UP/DOWN (NONE stays NONE), and updates active suit.
#[test]
fn caravan_queen_reverses_and_sets_suit() {
    let mut g = blank_game(PHASE_WAR, SIDE_PLAYER);
    set_track(&mut g, 0, 0, &[Card::new(1, SUIT_HEARTS, 4), Card::new(2, SUIT_SPADES, 8)]);
    set_track(&mut g, 0, 1, &[Card::new(3, SUIT_CLUBS, 6)]);
    set_hand(
        &mut g,
        0,
        &[
            Card::new(10, SUIT_DIAMONDS, RANK_QUEEN),
            Card::new(11, SUIT_CLUBS, RANK_QUEEN),
            Card::new(12, SUIT_HEARTS, RANK_QUEEN),
            Card::new(13, SUIT_SPADES, RANK_QUEEN),
        ],
    );
    set_hand(&mut g, 1, &[Card::new(20, SUIT_HEARTS, 2), Card::new(21, SUIT_HEARTS, 3), Card::new(22, SUIT_HEARTS, 4), Card::new(23, SUIT_HEARTS, 5)]);
    g.side[0].deck_count = 4;
    g.side[1].deck_count = 4;
    for i in 0..4 {
        g.side[0].deck[i] = Card::new(50 + i as u32, SUIT_HEARTS, 2 + i as u8);
        g.side[1].deck[i] = Card::new(60 + i as u32, SUIT_CLUBS, 2 + i as u8);
    }

    // Cannot play Queen on non-last slot 0.
    assert!(!can_move(&g, &Move::play(0, SIDE_PLAYER, 0, 0)));
    // First Queen on last slot (slot 1): UP -> DOWN, suit -> DIAMONDS.
    assert!(apply(&mut g, &Move::play(0, SIDE_PLAYER, 0, 1)));
    assert_eq!(track_dir(&g.table.tracks[0][0]), DIR_DOWN);
    assert_eq!(track_suit(&g.table.tracks[0][0]), SUIT_DIAMONDS);

    assert!(apply(&mut g, &Move::discard_card(0)));
    // Second Queen: DOWN -> UP, suit -> CLUBS.
    assert!(apply(&mut g, &Move::play(0, SIDE_PLAYER, 0, 1)));
    assert_eq!(track_dir(&g.table.tracks[0][0]), DIR_UP);
    assert_eq!(track_suit(&g.table.tracks[0][0]), SUIT_CLUBS);

    assert!(apply(&mut g, &Move::discard_card(0)));
    // Third Queen: UP -> DOWN, suit -> HEARTS (now at 3 modifiers).
    assert!(apply(&mut g, &Move::play(0, SIDE_PLAYER, 0, 1)));
    assert_eq!(track_dir(&g.table.tracks[0][0]), DIR_DOWN);
    assert_eq!(track_suit(&g.table.tracks[0][0]), SUIT_HEARTS);

    assert!(apply(&mut g, &Move::discard_card(0)));
    // Fourth Queen refused on track 0 (mod_count == 3), allowed on 1-card track 1 (keeps DIR_NONE, sets suit SPADES).
    assert!(!can_move(&g, &Move::play(0, SIDE_PLAYER, 0, 1)));
    assert!(apply(&mut g, &Move::play(0, SIDE_PLAYER, 1, 0)));
    assert_eq!(track_dir(&g.table.tracks[0][1]), DIR_NONE);
    assert_eq!(track_suit(&g.table.tracks[0][1]), SUIT_SPADES);
}

/// 60.7: King doubles slot value (10 -> 20 -> 40 -> 80) up to 3 mods without altering base rank for dir/repeat.
#[test]
fn caravan_king_doubles_stacking() {
    let mut g = blank_game(PHASE_WAR, SIDE_PLAYER);
    set_track(&mut g, 1, 0, &[Card::new(1, SUIT_HEARTS, 5), Card::new(2, SUIT_SPADES, 10)]);
    set_hand(
        &mut g,
        0,
        &[
            Card::new(10, SUIT_HEARTS, RANK_KING),
            Card::new(11, SUIT_CLUBS, RANK_KING),
            Card::new(12, SUIT_DIAMONDS, RANK_KING),
            Card::new(13, SUIT_SPADES, RANK_KING),
        ],
    );
    set_hand(&mut g, 1, &[Card::new(20, SUIT_CLUBS, 10), Card::new(21, SUIT_HEARTS, 2), Card::new(22, SUIT_HEARTS, 3), Card::new(23, SUIT_HEARTS, 4)]);
    for i in 0..4 {
        g.side[0].deck[i] = Card::new(50 + i as u32, SUIT_HEARTS, 2 + i as u8);
        g.side[1].deck[i] = Card::new(60 + i as u32, SUIT_CLUBS, 2 + i as u8);
    }
    g.side[0].deck_count = 4;
    g.side[1].deck_count = 4;

    for expected in [25u32, 45, 85] {
        assert!(apply(&mut g, &Move::play(0, SIDE_OPPONENT, 0, 1)));
        assert_eq!(track_value(&g.table.tracks[1][0]), expected);
        assert_eq!(track_dir(&g.table.tracks[1][0]), DIR_UP);
        // Opponent cannot repeat base rank 10 even though doubled value is 20/40/80.
        assert!(!can_move(&g, &Move::play(0, SIDE_OPPONENT, 0, 0)));
        if expected < 85 {
            assert!(apply(&mut g, &Move::discard_card(1)));
        }
    }
    assert!(apply(&mut g, &Move::discard_card(1)));
    // 4th King refused.
    assert!(!can_move(&g, &Move::play(0, SIDE_OPPONENT, 0, 1)));
}

/// 60.8: Joker on 2..10 wipes all other matching ranks; Joker on Ace wipes all other cards of the Ace's printed suit (ignoring Queen overrides).
#[test]
fn caravan_joker_wipes_suit_or_rank() {
    // Joker on 7 wipes every other 7 across all 6 tracks (with modifiers), keeping target 7 with Joker attached.
    let mut g = blank_game(PHASE_WAR, SIDE_PLAYER);
    set_track(&mut g, 0, 0, &[Card::new(1, SUIT_HEARTS, 7), Card::new(2, SUIT_SPADES, 4)]);
    set_track(&mut g, 0, 1, &[Card::new(3, SUIT_CLUBS, 7), Card::new(4, SUIT_DIAMONDS, 9)]);
    g.table.tracks[0][1].slots[0].mods[0] = Card::new(5, SUIT_HEARTS, RANK_KING);
    g.table.tracks[0][1].slots[0].mod_count = 1;
    set_track(&mut g, 1, 2, &[Card::new(6, SUIT_DIAMONDS, 7), Card::new(7, SUIT_CLUBS, 2)]);
    set_hand(&mut g, 0, &[Card::new(10, SUIT_JOKER, RANK_JOKER), Card::new(11, SUIT_JOKER, RANK_JOKER)]);
    set_hand(&mut g, 1, &[Card::new(20, SUIT_SPADES, 7)]);
    g.side[0].deck[0] = Card::new(30, SUIT_HEARTS, 3);
    g.side[0].deck_count = 1;
    g.side[1].deck[0] = Card::new(31, SUIT_HEARTS, 4);
    g.side[1].deck_count = 1;

    assert!(apply(&mut g, &Move::play(0, SIDE_PLAYER, 0, 0)));
    assert_eq!(g.table.tracks[0][0].count, 2);
    assert_eq!(g.table.tracks[0][0].slots[0].base.rank, 7);
    assert_eq!(g.table.tracks[0][0].slots[0].mod_count, 1);
    assert_eq!(g.table.tracks[0][1].count, 1);
    assert_eq!(g.table.tracks[0][1].slots[0].base.rank, 9);
    assert_eq!(g.table.tracks[1][2].count, 1);
    assert_eq!(g.table.tracks[1][2].slots[0].base.rank, 2);

    // Opponent plays another 7; second Joker attaches to the same target and wipes it too.
    assert!(apply(&mut g, &Move::play(0, SIDE_OPPONENT, 2, 0)));
    assert_eq!(g.table.tracks[1][2].count, 2);
    assert!(apply(&mut g, &Move::play(0, SIDE_PLAYER, 0, 0)));
    assert_eq!(g.table.tracks[0][0].slots[0].mod_count, 2);
    assert_eq!(g.table.tracks[1][2].count, 1);

    // Joker on Ace of HEARTS removes every other HEARTS card (including another Ace of HEARTS) by printed suit,
    // even when a Queen of SPADES sits on that card, and leaves a CLUBS card with a Queen of HEARTS untouched.
    let mut a = blank_game(PHASE_WAR, SIDE_PLAYER);
    set_track(&mut a, 0, 0, &[Card::new(100, SUIT_HEARTS, RANK_ACE), Card::new(101, SUIT_HEARTS, 9)]);
    a.table.tracks[0][0].slots[1].mods[0] = Card::new(102, SUIT_SPADES, RANK_QUEEN);
    a.table.tracks[0][0].slots[1].mod_count = 1;
    set_track(&mut a, 1, 1, &[Card::new(103, SUIT_HEARTS, RANK_ACE), Card::new(104, SUIT_CLUBS, 5)]);
    a.table.tracks[1][1].slots[1].mods[0] = Card::new(105, SUIT_HEARTS, RANK_QUEEN);
    a.table.tracks[1][1].slots[1].mod_count = 1;
    set_hand(&mut a, 0, &[Card::new(110, SUIT_JOKER, RANK_JOKER)]);
    a.side[0].deck[0] = Card::new(120, SUIT_DIAMONDS, 2);
    a.side[0].deck_count = 1;

    assert!(apply(&mut a, &Move::play(0, SIDE_PLAYER, 0, 0)));
    assert_eq!(a.table.tracks[0][0].count, 1);
    assert_eq!(a.table.tracks[0][0].slots[0].base.form, 100);
    assert_eq!(a.table.tracks[0][0].slots[0].mod_count, 1);
    assert_eq!(a.table.tracks[1][1].count, 1);
    assert_eq!(a.table.tracks[1][1].slots[0].base.form, 104);

    // 4th modifier refuses Joker too.
    a.table.tracks[0][0].slots[0].mod_count = 3;
    a.turn = SIDE_PLAYER;
    a.side[0].hand[0] = Card::new(130, SUIT_JOKER, RANK_JOKER);
    a.side[0].hand_count = 1;
    assert!(!can_move(&a, &Move::play(0, SIDE_PLAYER, 0, 0)));
}

/// Independent plain Rust reference model of Caravan rules (laws 60.3 to 60.10), sharing zero code with C++.
#[derive(Clone, Debug)]
struct OracleSlot {
    base: Card,
    mods: Vec<Card>,
}

#[derive(Clone, Debug)]
struct Oracle {
    tracks: [[Vec<OracleSlot>; TRACKS]; 2],
    hands: [Vec<Card>; 2],
    decks: [Vec<Card>; 2],
    opening_done: [bool; 2],
    phase: u8,
    turn: u8,
    winner: u8,
    end_reason: u8,
    sold: [u8; TRACKS],
    moves: u32,
}

impl Oracle {
    fn from_game(g: &Game) -> Self {
        let copy_track = |t: &Track| -> Vec<OracleSlot> {
            (0..t.count as usize)
                .map(|i| {
                    let s = &t.slots[i];
                    OracleSlot { base: s.base, mods: s.mods[..s.mod_count as usize].to_vec() }
                })
                .collect()
        };
        let copy_side_hand = |s: &Side| s.hand[..s.hand_count as usize].to_vec();
        let copy_side_deck = |s: &Side| s.deck[..s.deck_count as usize].to_vec();
        Self {
            tracks: [
                [copy_track(&g.table.tracks[0][0]), copy_track(&g.table.tracks[0][1]), copy_track(&g.table.tracks[0][2])],
                [copy_track(&g.table.tracks[1][0]), copy_track(&g.table.tracks[1][1]), copy_track(&g.table.tracks[1][2])],
            ],
            hands: [copy_side_hand(&g.side[0]), copy_side_hand(&g.side[1])],
            decks: [copy_side_deck(&g.side[0]), copy_side_deck(&g.side[1])],
            opening_done: [g.side[0].opening_done != 0, g.side[1].opening_done != 0],
            phase: g.phase,
            turn: g.turn,
            winner: g.winner,
            end_reason: g.end_reason,
            sold: g.sold,
            moves: g.moves,
        }
    }

    fn is_num(c: Card) -> bool {
        (1..=4).contains(&c.suit) && (1..=10).contains(&c.rank)
    }

    fn is_face(c: Card) -> bool {
        ((1..=4).contains(&c.suit) && (12..=14).contains(&c.rank)) || (c.suit == SUIT_JOKER && c.rank == RANK_JOKER)
    }

    fn track_val(tr: &[OracleSlot]) -> u32 {
        tr.iter()
            .map(|s| {
                let kings = s.mods.iter().filter(|m| m.rank == RANK_KING).count() as u32;
                (s.base.rank as u32) << kings
            })
            .sum()
    }

    fn track_suit(tr: &[OracleSlot]) -> u8 {
        let Some(last) = tr.last() else { return 0 };
        let mut suit = last.base.suit;
        for m in &last.mods {
            if m.rank == RANK_QUEEN {
                suit = m.suit;
            }
        }
        suit
    }

    fn track_dir(tr: &[OracleSlot]) -> u8 {
        if tr.len() < 2 {
            return DIR_NONE;
        }
        let prev = tr[tr.len() - 2].base.rank;
        let last = tr[tr.len() - 1].base.rank;
        let mut dir = match last.cmp(&prev) {
            std::cmp::Ordering::Greater => DIR_UP,
            std::cmp::Ordering::Less => DIR_DOWN,
            std::cmp::Ordering::Equal => return DIR_NONE,
        };
        for m in &tr[tr.len() - 1].mods {
            if m.rank == RANK_QUEEN {
                dir = if dir == DIR_UP { DIR_DOWN } else { DIR_UP };
            }
        }
        dir
    }

    fn track_winner(p: &[OracleSlot], o: &[OracleSlot]) -> u8 {
        let vp = Self::track_val(p);
        let vo = Self::track_val(o);
        let pin = (21..=26).contains(&vp);
        let oin = (21..=26).contains(&vo);
        if pin && (!oin || vp > vo) {
            SIDE_PLAYER
        } else if oin && (!pin || vo > vp) {
            SIDE_OPPONENT
        } else {
            SIDE_NONE
        }
    }

    fn potential(&self) -> u32 {
        let cards = self.hands[0].len() + self.hands[1].len() + self.decks[0].len() + self.decks[1].len();
        let base_cards: usize = self.tracks.iter().flat_map(|s| s.iter()).map(Vec::len).sum();
        (2 * cards + base_cards) as u32
    }

    fn can_move(&self, m: &Move) -> bool {
        if self.phase == PHASE_OVER {
            return false;
        }
        let me = self.turn as usize;
        match m.kind {
            MOVE_DISCARD_CARD => (m.hand_index as usize) < self.hands[me].len(),
            MOVE_DISCARD_TRACK => {
                self.phase == PHASE_WAR
                    && m.target_side == self.turn
                    && (m.target_track as usize) < TRACKS
                    && !self.tracks[me][m.target_track as usize].is_empty()
            }
            MOVE_PLAY_CARD => {
                let hi = m.hand_index as usize;
                let ts = m.target_side as usize;
                let tt = m.target_track as usize;
                if hi >= self.hands[me].len() || ts > 1 || tt >= TRACKS {
                    return false;
                }
                let card = self.hands[me][hi];
                let tr = &self.tracks[ts][tt];
                if Self::is_num(card) {
                    if ts != me || tr.len() >= MAX_TRACK_CARDS {
                        return false;
                    }
                    if !self.opening_done[me] {
                        return tr.is_empty();
                    }
                    if tr.is_empty() {
                        return true;
                    }
                    let last_rank = tr.last().unwrap().base.rank;
                    if card.rank == last_rank {
                        return false;
                    }
                    if tr.len() == 1 || card.suit == Self::track_suit(tr) {
                        return true;
                    }
                    match Self::track_dir(tr) {
                        DIR_NONE => true,
                        DIR_UP => card.rank > last_rank,
                        _ => card.rank < last_rank,
                    }
                } else if Self::is_face(card) {
                    if self.phase != PHASE_WAR {
                        return false;
                    }
                    let sl = m.target_slot as usize;
                    if sl >= tr.len() {
                        return false;
                    }
                    if card.rank == RANK_JACK {
                        return true;
                    }
                    if tr[sl].mods.len() >= MAX_MODS {
                        return false;
                    }
                    if card.rank == RANK_QUEEN {
                        return sl + 1 == tr.len();
                    }
                    card.rank == RANK_KING || card.rank == RANK_JOKER
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    fn legal_moves(&self) -> Vec<Move> {
        let mut out = Vec::new();
        if self.phase == PHASE_OVER {
            return out;
        }
        let me = self.turn as usize;
        for hi in 0..self.hands[me].len() {
            let c = self.hands[me][hi];
            if Self::is_num(c) {
                for tt in 0..TRACKS {
                    let mv = Move::play(hi as u8, self.turn, tt as u8, 0);
                    if self.can_move(&mv) {
                        out.push(mv);
                    }
                }
            } else {
                for ts in 0..2 {
                    for tt in 0..TRACKS {
                        for sl in 0..self.tracks[ts][tt].len() {
                            let mv = Move::play(hi as u8, ts as u8, tt as u8, sl as u8);
                            if self.can_move(&mv) {
                                out.push(mv);
                            }
                        }
                    }
                }
            }
            out.push(Move::discard_card(hi as u8));
        }
        for tt in 0..TRACKS {
            let mv = Move::discard_track(self.turn, tt as u8);
            if self.can_move(&mv) {
                out.push(mv);
            }
        }
        out
    }

    fn apply(&mut self, m: &Move) {
        assert!(self.can_move(m));
        let me = self.turn as usize;
        match m.kind {
            MOVE_DISCARD_CARD => {
                self.hands[me].remove(m.hand_index as usize);
                if let Some(c) = self.decks[me].pop() {
                    self.hands[me].push(c);
                }
            }
            MOVE_DISCARD_TRACK => {
                self.tracks[me][m.target_track as usize].clear();
            }
            MOVE_PLAY_CARD => {
                let card = self.hands[me].remove(m.hand_index as usize);
                let ts = m.target_side as usize;
                let tt = m.target_track as usize;
                if Self::is_num(card) {
                    self.tracks[ts][tt].push(OracleSlot { base: card, mods: Vec::new() });
                    if !self.opening_done[me] {
                        if self.tracks[me].iter().all(|t| !t.is_empty()) {
                            self.opening_done[me] = true;
                        }
                    } else if let Some(c) = self.decks[me].pop() {
                        self.hands[me].push(c);
                    }
                } else {
                    let sl = m.target_slot as usize;
                    if card.rank == RANK_JACK {
                        self.tracks[ts][tt].remove(sl);
                    } else {
                        self.tracks[ts][tt][sl].mods.push(card);
                        if card.rank == RANK_JOKER {
                            let target_base = self.tracks[ts][tt][sl].base;
                            let by_suit = target_base.rank == RANK_ACE;
                            for si in 0..2 {
                                for ti in 0..TRACKS {
                                    let mut kept = Vec::new();
                                    for (k, slot) in self.tracks[si][ti].drain(..).enumerate() {
                                        let is_target = si == ts && ti == tt && k == sl;
                                        let hit = if by_suit { slot.base.suit == target_base.suit } else { slot.base.rank == target_base.rank };
                                        if is_target || !hit {
                                            kept.push(slot);
                                        }
                                    }
                                    self.tracks[si][ti] = kept;
                                }
                            }
                        }
                    }
                    if let Some(c) = self.decks[me].pop() {
                        self.hands[me].push(c);
                    }
                }
            }
            _ => unreachable!(),
        }
        self.moves += 1;
        let mut p_sold = 0;
        let mut o_sold = 0;
        for t in 0..TRACKS {
            let w = Self::track_winner(&self.tracks[0][t], &self.tracks[1][t]);
            self.sold[t] = w;
            if w == SIDE_PLAYER {
                p_sold += 1;
            } else if w == SIDE_OPPONENT {
                o_sold += 1;
            }
        }
        if p_sold + o_sold == TRACKS {
            self.phase = PHASE_OVER;
            self.end_reason = END_SOLD;
            self.winner = if p_sold > o_sold { SIDE_PLAYER } else { SIDE_OPPONENT };
        } else if self.hands[me].is_empty() && self.decks[me].is_empty() {
            self.phase = PHASE_OVER;
            self.end_reason = END_EMPTY;
            self.winner = 1 - self.turn;
        } else {
            if self.phase == PHASE_OPENING && self.tracks.iter().flat_map(|s| s.iter()).all(|t| !t.is_empty()) {
                self.phase = PHASE_WAR;
                self.opening_done = [true, true];
            }
            self.turn = 1 - self.turn;
        }
    }

    fn assert_matches(&self, g: &Game, seed: u32) {
        assert_eq!(g.phase, self.phase, "seed {seed} move {}", self.moves);
        assert_eq!(g.turn, self.turn, "seed {seed} move {}", self.moves);
        assert_eq!(g.winner, self.winner, "seed {seed} move {}", self.moves);
        assert_eq!(g.end_reason, self.end_reason, "seed {seed} move {}", self.moves);
        assert_eq!(g.sold, self.sold, "seed {seed} move {}", self.moves);
        assert_eq!(g.moves, self.moves, "seed {seed} move {}", self.moves);
        for s in 0..2 {
            assert_eq!(g.side[s].opening_done != 0, self.opening_done[s], "seed {seed}");
            assert_eq!(g.side[s].hand_count as usize, self.hands[s].len(), "seed {seed}");
            assert_eq!(g.side[s].deck_count as usize, self.decks[s].len(), "seed {seed}");
            assert_eq!(&g.side[s].hand[..g.side[s].hand_count as usize], self.hands[s].as_slice());
            for t in 0..TRACKS {
                let ct = &g.table.tracks[s][t];
                let ot = &self.tracks[s][t];
                assert_eq!(ct.count as usize, ot.len(), "seed {seed} move {} s={s} t={t}", self.moves);
                assert_eq!(track_value(ct), Self::track_val(ot), "seed {seed} value s={s} t={t}");
                assert_eq!(track_suit(ct), Self::track_suit(ot), "seed {seed} suit s={s} t={t}");
                assert_eq!(track_dir(ct), Self::track_dir(ot), "seed {seed} dir s={s} t={t}");
                for i in 0..ot.len() {
                    assert_eq!(ct.slots[i].base, ot[i].base);
                    assert_eq!(ct.slots[i].mod_count as usize, ot[i].mods.len());
                    assert_eq!(&ct.slots[i].mods[..ct.slots[i].mod_count as usize], ot[i].mods.as_slice());
                }
            }
        }
        for t in 0..TRACKS {
            assert_eq!(track_winner(&g.table.tracks[0][t], &g.table.tracks[1][t]), self.sold[t]);
        }
    }
}

struct TestRng(u64);
impl TestRng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n
    }
}

fn random_deck(rng: &mut TestRng, count: usize, face_pct: usize, base_form: u32) -> Vec<Card> {
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let form = base_form + i as u32;
        if rng.below(100) < face_pct {
            let k = rng.below(14);
            if k >= 12 {
                out.push(Card::new(form, SUIT_JOKER, RANK_JOKER));
            } else {
                let suit = (rng.below(4) + 1) as u8;
                let rank = [RANK_JACK, RANK_QUEEN, RANK_KING][k % 3];
                out.push(Card::new(form, suit, rank));
            }
        } else {
            let suit = (rng.below(4) + 1) as u8;
            let rank = (rng.below(10) + 1) as u8;
            out.push(Card::new(form, suit, rank));
        }
    }
    out
}

/// 60.10, 60.11: 10,000 random games match an independent plain Rust oracle move by move, strictly decrease Phi, and terminate within bounds.
#[test]
fn caravan_oracle_ten_thousand_games() {
    assert_eq!(std::mem::size_of::<Game>(), 9724);
    assert_eq!(std::mem::size_of::<Table>(), 5208);

    let mut trng = TestRng(0xCAFE_BABE_1234_5678);
    let mut total_moves = 0u64;
    for game_idx in 0..10_000u32 {
        let n0 = 30 + trng.below(51); // 30..=80
        let n1 = 30 + trng.below(51);
        let fp0 = if game_idx % 20 == 0 { 60 } else { trng.below(61) };
        let fp1 = trng.below(61);
        let d0 = random_deck(&mut trng, n0, fp0, 1);
        let d1 = random_deck(&mut trng, n1, fp1, 1000);
        let seed = (trng.next() as u32) | 1;
        let mut g = start(&d0, &d1, seed).expect("random valid deck starts");
        let mut oracle = Oracle::from_game(&g);
        oracle.assert_matches(&g, seed);

        while oracle.phase != PHASE_OVER {
            let legal = oracle.legal_moves();
            assert!(!legal.is_empty(), "non-terminal state must have a legal move");
            assert!(g.side[g.turn as usize].hand_count >= 1);
            for mv in &legal {
                assert!(can_move(&g, mv), "seed {seed} move {} legal mismatch: {mv:?}", oracle.moves);
            }
            // Probe 3 random possibly-illegal moves and verify parity and no state mutation on rejection.
            for _ in 0..3 {
                let probe = Move {
                    kind: trng.below(4) as u8,
                    hand_index: trng.below(HAND_SIZE + 2) as u8,
                    target_side: trng.below(3) as u8,
                    target_track: trng.below(TRACKS + 1) as u8,
                    target_slot: trng.below(MAX_TRACK_CARDS + 1) as u8,
                    pad: [0; 3],
                };
                let ok_o = oracle.can_move(&probe);
                assert_eq!(can_move(&g, &probe), ok_o, "seed {seed} probe {probe:?}");
                if !ok_o {
                    let before = digest(&g);
                    assert!(!apply(&mut g, &probe));
                    assert_eq!(digest(&g), before);
                }
            }
            let phi_before = oracle.potential();
            let chosen = legal[trng.below(legal.len())];
            assert!(apply(&mut g, &chosen));
            oracle.apply(&chosen);
            assert!(oracle.potential() < phi_before, "Phi must strictly decrease");
            oracle.assert_matches(&g, seed);
            assert!(g.moves <= 2 * g.initial_cards);
            total_moves += 1;
        }
    }
    assert!(total_moves > 100_000, "unexpectedly few moves: {total_moves}");
}

/// 60.11: Identical seeds and move sequences produce bit-for-bit identical state and pinned cross-platform digests.
#[test]
fn caravan_same_seed_same_game() {
    let run_fixed = |seed: u32| -> (Game, u64) {
        let d0 = standard_deck(36, 1);
        let d1 = standard_deck(42, 100);
        let mut g = start(&d0, &d1, seed).unwrap();
        let mut trng = TestRng(u64::from(seed) ^ 0xA5A5_5A5A);
        for _ in 0..40 {
            if g.phase == PHASE_OVER {
                break;
            }
            let oracle = Oracle::from_game(&g);
            let legal = oracle.legal_moves();
            let mv = legal[trng.below(legal.len())];
            assert!(apply(&mut g, &mv));
        }
        let d = digest(&g);
        (g, d)
    };
    let (g1, d1) = run_fixed(0x1357_2468);
    let (g2, d2) = run_fixed(0x1357_2468);
    assert_eq!(g1, g2);
    assert_eq!(d1, d2);
    let (_, d3) = run_fixed(0x2468_1357);
    assert_ne!(d1, d3);
    assert_eq!(d1, 0x7179_0de8_dba3_73d4);
    assert_eq!(d3, 0x9164_dadd_66ee_13b1);
}
