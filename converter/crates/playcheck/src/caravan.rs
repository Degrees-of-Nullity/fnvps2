//! Rust wrappers for the pure Caravan rules (`runtime/play/caravan.h`, laws 59.1 to 59.12).

pub const MIN_DECK: usize = 30;
pub const MAX_DECK: usize = 272;
pub const MAX_CURRENCIES: usize = 8;
pub const BET_BP_SCALE: u32 = 10_000;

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
