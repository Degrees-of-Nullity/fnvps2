//! Rust wrappers for the pure Caravan rules (`runtime/play/caravan.h`, laws 60.1 to 60.13).

pub const MIN_DECK: usize = 30;
pub const MAX_DECK: usize = 272;
pub const MAX_CURRENCIES: usize = 8;
pub const BET_BP_SCALE: u32 = 10_000;
pub const HAND_SIZE: usize = 8;
pub const TRACKS: usize = 3;
pub const MAX_MODS: usize = 3;
pub const MAX_TRACK_CARDS: usize = 24;

pub const SIDE_PLAYER: u8 = 0;
pub const SIDE_OPPONENT: u8 = 1;
pub const SIDE_NONE: u8 = 2;

pub const PHASE_OPENING: u8 = 0;
pub const PHASE_WAR: u8 = 1;
pub const PHASE_OVER: u8 = 2;

pub const DIR_NONE: u8 = 0;
pub const DIR_UP: u8 = 1;
pub const DIR_DOWN: u8 = 2;

pub const END_NONE: u8 = 0;
pub const END_SOLD: u8 = 1;
pub const END_EMPTY: u8 = 2;
pub const END_FORFEIT: u8 = 3;

pub const MOVE_PLAY_CARD: u8 = 0;
pub const MOVE_DISCARD_CARD: u8 = 1;
pub const MOVE_DISCARD_TRACK: u8 = 2;

pub const SUIT_HEARTS: u8 = 1;
pub const SUIT_SPADES: u8 = 2;
pub const SUIT_DIAMONDS: u8 = 3;
pub const SUIT_CLUBS: u8 = 4;
pub const SUIT_JOKER: u8 = 5;

pub const RANK_ACE: u8 = 1;
pub const RANK_JACK: u8 = 12;
pub const RANK_QUEEN: u8 = 13;
pub const RANK_KING: u8 = 14;
pub const RANK_JOKER: u8 = 15;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Card {
    pub form: u32,
    pub suit: u8,
    pub rank: u8,
    pub pad: [u8; 2],
}

impl Card {
    #[must_use]
    pub const fn new(form: u32, suit: u8, rank: u8) -> Self {
        Self { form, suit, rank, pad: [0; 2] }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Slot {
    pub base: Card,
    pub mods: [Card; MAX_MODS],
    pub mod_count: u8,
    pub pad: [u8; 3],
}

impl Default for Slot {
    fn default() -> Self {
        Self { base: Card::default(), mods: [Card::default(); MAX_MODS], mod_count: 0, pad: [0; 3] }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Track {
    pub slots: [Slot; MAX_TRACK_CARDS],
    pub count: u8,
    pub pad: [u8; 3],
}

impl Default for Track {
    fn default() -> Self {
        Self { slots: [Slot::default(); MAX_TRACK_CARDS], count: 0, pad: [0; 3] }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Table {
    pub tracks: [[Track; TRACKS]; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Side {
    pub deck: [Card; MAX_DECK],
    pub hand: [Card; HAND_SIZE],
    pub deck_count: u16,
    pub deck_total: u16,
    pub deck_faces: u16,
    pub hand_count: u8,
    pub opening_done: u8,
}

impl Default for Side {
    fn default() -> Self {
        Self {
            deck: [Card::default(); MAX_DECK],
            hand: [Card::default(); HAND_SIZE],
            deck_count: 0,
            deck_total: 0,
            deck_faces: 0,
            hand_count: 0,
            opening_done: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Move {
    pub kind: u8,
    pub hand_index: u8,
    pub target_side: u8,
    pub target_track: u8,
    pub target_slot: u8,
    pub pad: [u8; 3],
}

impl Move {
    #[must_use]
    pub const fn play(hand_index: u8, target_side: u8, target_track: u8, target_slot: u8) -> Self {
        Self { kind: MOVE_PLAY_CARD, hand_index, target_side, target_track, target_slot, pad: [0; 3] }
    }
    #[must_use]
    pub const fn discard_card(hand_index: u8) -> Self {
        Self { kind: MOVE_DISCARD_CARD, hand_index, target_side: 0, target_track: 0, target_slot: 0, pad: [0; 3] }
    }
    #[must_use]
    pub const fn discard_track(side: u8, track: u8) -> Self {
        Self { kind: MOVE_DISCARD_TRACK, hand_index: 0, target_side: side, target_track: track, target_slot: 0, pad: [0; 3] }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Game {
    pub table: Table,
    pub side: [Side; 2],
    pub rng: u32,
    pub initial_cards: u32,
    pub moves: u32,
    pub phase: u8,
    pub turn: u8,
    pub winner: u8,
    pub end_reason: u8,
    pub sold: [u8; TRACKS],
    pub pad: [u8; 1],
}

impl Default for Game {
    fn default() -> Self {
        Self {
            table: Table::default(),
            side: [Side::default(); 2],
            rng: 0,
            initial_cards: 0,
            moves: 0,
            phase: PHASE_OPENING,
            turn: SIDE_OPPONENT,
            winner: SIDE_NONE,
            end_reason: END_NONE,
            sold: [SIDE_NONE; TRACKS],
            pad: [0; 1],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Currency {
    pub value: u32,
    pub count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Purse {
    pub caps: u32,
    pub other: [Currency; MAX_CURRENCIES],
    pub other_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Bet {
    pub bid: u32,
    pub ante: u32,
    pub max_ante: u32,
    pub player_funds: u32,
    pub opp_funds: u32,
    pub pot: u32,
    pub accepted: u8,
    pub settled: u8,
    pub pad: [u8; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Record {
    pub winnings: u32,
    pub losses: u32,
    pub wins: u32,
    pub games_lost: u32,
    pub biggest_ante: u32,
}

extern "C" {
    fn caravan_ffi_rng_seed(seed: u32) -> u32;
    fn caravan_ffi_rng_next(rng: *mut u32) -> u32;
    fn caravan_ffi_rng_below(rng: *mut u32, limit: u32) -> u32;
    fn caravan_ffi_card_valid(card: *const Card) -> i32;
    fn caravan_ffi_card_is_number(card: *const Card) -> i32;
    fn caravan_ffi_card_is_face(card: *const Card) -> i32;
    fn caravan_ffi_deck_valid(cards: *const Card, count: u32) -> i32;
    fn caravan_ffi_randomize_deck(owned: *const Card, owned_count: u32, out: *mut Card, out_cap: u32, rng: *mut u32) -> u32;
    fn caravan_ffi_funds(purse: *const Purse) -> u32;
    fn caravan_ffi_pay_ante(purse: *mut Purse, amount: u32, change_out: *mut u32) -> i32;
    fn caravan_ffi_bet_init(bet: *mut Bet, player: *const Purse, opp_carry: *const Purse, opp_merchant: *const Purse, max_bet_bp: u32);
    fn caravan_ffi_bet_auto_match(bet: *mut Bet) -> i32;
    fn caravan_ffi_bet_raise(bet: *mut Bet) -> i32;
    fn caravan_ffi_bet_accept(bet: *mut Bet, player: *mut Purse) -> i32;
    fn caravan_ffi_bet_settle(bet: *mut Bet, player: *mut Purse, opp_carry: *mut Purse, opp_merchant: *mut Purse, rec: *mut Record, player_won: i32) -> i32;
    fn caravan_ffi_start(g: *mut Game, player_deck: *const Card, player_count: u32, opp_deck: *const Card, opp_count: u32, seed: u32) -> i32;
    fn caravan_ffi_track_value(track: *const Track) -> u32;
    fn caravan_ffi_track_suit(track: *const Track) -> u8;
    fn caravan_ffi_track_dir(track: *const Track) -> u8;
    fn caravan_ffi_track_winner(p: *const Track, o: *const Track) -> u8;
    fn caravan_ffi_can_move(g: *const Game, m: *const Move) -> i32;
    fn caravan_ffi_apply(g: *mut Game, m: *const Move) -> i32;
    fn caravan_ffi_forfeit(g: *mut Game) -> i32;
    fn caravan_ffi_digest(g: *const Game) -> u64;
    fn caravan_ffi_ai_skill(total_cards: u32, face_cards: u32) -> u32;
    fn caravan_ffi_ai_choose(g: *const Game, rng: *mut u32, out: *mut Move) -> i32;
    fn caravan_ffi_ai_think_ms(rng: *mut u32) -> u32;
}

#[must_use]
pub fn rng_seed(seed: u32) -> u32 {
    unsafe { caravan_ffi_rng_seed(seed) }
}
pub fn rng_next(rng: &mut u32) -> u32 {
    unsafe { caravan_ffi_rng_next(rng) }
}
pub fn rng_below(rng: &mut u32, limit: u32) -> u32 {
    unsafe { caravan_ffi_rng_below(rng, limit) }
}
#[must_use]
pub fn card_valid(card: &Card) -> bool {
    unsafe { caravan_ffi_card_valid(card) != 0 }
}
#[must_use]
pub fn card_is_number(card: &Card) -> bool {
    unsafe { caravan_ffi_card_is_number(card) != 0 }
}
#[must_use]
pub fn card_is_face(card: &Card) -> bool {
    unsafe { caravan_ffi_card_is_face(card) != 0 }
}
#[must_use]
pub fn deck_valid(cards: &[Card]) -> bool {
    unsafe { caravan_ffi_deck_valid(cards.as_ptr(), cards.len() as u32) != 0 }
}
pub fn randomize_deck(owned: &[Card], out: &mut [Card], rng: &mut u32) -> usize {
    unsafe { caravan_ffi_randomize_deck(owned.as_ptr(), owned.len() as u32, out.as_mut_ptr(), out.len() as u32, rng) as usize }
}
#[must_use]
pub fn funds(purse: &Purse) -> u32 {
    unsafe { caravan_ffi_funds(purse) }
}
pub fn pay_ante(purse: &mut Purse, amount: u32) -> Option<u32> {
    let mut change = 0u32;
    (unsafe { caravan_ffi_pay_ante(purse, amount, &mut change) != 0 }).then_some(change)
}
#[must_use]
pub fn bet_init(player: &Purse, opp_carry: &Purse, opp_merchant: &Purse, max_bet_bp: u32) -> Bet {
    let mut bet = Bet::default();
    unsafe { caravan_ffi_bet_init(&mut bet, player, opp_carry, opp_merchant, max_bet_bp) };
    bet
}
pub fn bet_auto_match(bet: &mut Bet) -> bool {
    unsafe { caravan_ffi_bet_auto_match(bet) != 0 }
}
pub fn bet_raise(bet: &mut Bet) -> bool {
    unsafe { caravan_ffi_bet_raise(bet) != 0 }
}
pub fn bet_accept(bet: &mut Bet, player: &mut Purse) -> bool {
    unsafe { caravan_ffi_bet_accept(bet, player) != 0 }
}
pub fn bet_settle(bet: &mut Bet, player: &mut Purse, opp_carry: &mut Purse, opp_merchant: &mut Purse, rec: &mut Record, player_won: bool) -> bool {
    unsafe { caravan_ffi_bet_settle(bet, player, opp_carry, opp_merchant, rec, i32::from(player_won)) != 0 }
}
#[must_use]
pub fn start(player_deck: &[Card], opp_deck: &[Card], seed: u32) -> Option<Game> {
    let mut g = Game::default();
    (unsafe { caravan_ffi_start(&mut g, player_deck.as_ptr(), player_deck.len() as u32, opp_deck.as_ptr(), opp_deck.len() as u32, seed) != 0 }).then_some(g)
}
#[must_use]
pub fn track_value(track: &Track) -> u32 {
    unsafe { caravan_ffi_track_value(track) }
}
#[must_use]
pub fn track_suit(track: &Track) -> u8 {
    unsafe { caravan_ffi_track_suit(track) }
}
#[must_use]
pub fn track_dir(track: &Track) -> u8 {
    unsafe { caravan_ffi_track_dir(track) }
}
#[must_use]
pub fn track_winner(p: &Track, o: &Track) -> u8 {
    unsafe { caravan_ffi_track_winner(p, o) }
}
#[must_use]
pub fn can_move(g: &Game, m: &Move) -> bool {
    unsafe { caravan_ffi_can_move(g, m) != 0 }
}
pub fn apply(g: &mut Game, m: &Move) -> bool {
    unsafe { caravan_ffi_apply(g, m) != 0 }
}
pub fn forfeit(g: &mut Game) -> bool {
    unsafe { caravan_ffi_forfeit(g) != 0 }
}
#[must_use]
pub fn digest(g: &Game) -> u64 {
    unsafe { caravan_ffi_digest(g) }
}
#[must_use]
pub fn ai_skill(total_cards: u32, face_cards: u32) -> u32 {
    unsafe { caravan_ffi_ai_skill(total_cards, face_cards) }
}
#[must_use]
pub fn ai_choose(g: &Game, rng: &mut u32) -> Option<Move> {
    let mut out = Move::default();
    (unsafe { caravan_ffi_ai_choose(g, rng, &mut out) != 0 }).then_some(out)
}
pub fn ai_think_ms(rng: &mut u32) -> u32 {
    unsafe { caravan_ffi_ai_think_ms(rng) }
}
