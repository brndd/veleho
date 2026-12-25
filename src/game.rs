//! Core rules engine for VELEHO 3.0 (single-player, three CPU rivals).
//!
//! Every wizard holds a hand of cards and 10 HP. On your turn you draw one
//! card and play one card (or a pair ritual). Number cards cover four strategic
//! axes: pressure (Fireball, Ninth Wave), defence (Octet Ward, Protection
//! Magic), information and card advantage (Reclaim, Stoke); duels are hidden
//! wager subgames. Every Jack, Queen and King is a unique court card with its
//! own effect, and only Cursed Queen is unplayable. Two to four players take
//! simultaneous hidden choices (duels, King's Gift) and Queen's Command pauses
//! for a human target's yield-or-burn answer. See `rules.rs` for the
//! player-facing summary.
#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};

pub const HUMAN: usize = 0;
pub const MAX_HP: i32 = 10;
pub const START_HAND: usize = 4;

pub const FIREBALL_DAMAGE: i32 = 2;
pub const DUEL_DAMAGE: i32 = 2;
pub const JACK_HIT_DAMAGE: i32 = 2;
pub const SHAKEDOWN_DAMAGE: i32 = 1;
pub const COMMAND_DAMAGE: i32 = 2;
pub const HEX_BONUS: i32 = 1;
pub const VOW_HEAL: i32 = 2;
pub const VOW_WARD: i32 = 2;
pub const MERCY_HEAL: i32 = 5;
pub const MERCY_RIVAL_HEAL: i32 = 1;
pub const WINDFALL_DRAW: usize = 2;
pub const STANDARD_DAMAGE: i32 = 1;
pub const STANDARD_WARD: i32 = 1;
pub const WAVE_DAMAGE: i32 = 1;
pub const WAVE_LAST_DAMAGE: i32 = 2;
pub const CURSED_FIREBALL_MIN_DAMAGE: i32 = 2;
pub const CURSED_FIREBALL_SELF_DAMAGE: i32 = 1;
pub const LESSER_EVIL_DAMAGE: i32 = 2;
pub const WARD_GAIN: i32 = 3;
pub const MENDING_MIN_HEAL: i32 = 3;
pub const COURT_WARD_MIN_WARD: i32 = 0;

/// Pair-magic pip tier for a chosen pair. A pair always includes a literal
/// 3–7 magic card plus a same-colour non-face partner (A through 10) or a
/// Joker (3 pips):
///   pip sum  4–8  → tier 1 (low)
///   pip sum  9–12 → tier 2 (mid)
///   pip sum 13–17 → tier 3 (high)
pub fn pip_tier(pip_sum: i32) -> i32 {
    if pip_sum <= 8 {
        1
    } else if pip_sum <= 12 {
        2
    } else {
        3
    }
}

pub fn pip_tier_label(pip_sum: i32) -> &'static str {
    match pip_tier(pip_sum) {
        1 => "LOW",
        2 => "MID",
        _ => "HIGH",
    }
}

/// Self-damage for the black magic spells that scale with pip tier (Lesser
/// Evil and Rogue's Heist): 1 HP for low pips, 2 for mid, 3 for high.
pub fn pip_sum_damage(pip_sum: i32) -> i32 {
    pip_tier(pip_sum)
}

/// Cursed Fireball's damage to each target (up to two): 2 / 3 / 4 by tier.
pub fn cursed_fireball_damage(pip_sum: i32) -> i32 {
    CURSED_FIREBALL_MIN_DAMAGE + pip_tier(pip_sum) - 1
}

/// Extra damage added to a Fire Shield reflection: +0 / +1 / +2 by tier.
pub fn fire_shield_reflect_bonus(pip_sum: i32) -> i32 {
    pip_tier(pip_sum) - 1
}

/// Mending Bubble's healing: 3 / 4 / 5 HP by tier.
pub fn mending_bubble_heal(pip_sum: i32) -> i32 {
    MENDING_MIN_HEAL + pip_tier(pip_sum) - 1
}

/// Ward granted in addition to Court Ward's untargetability: 0 / 1 / 2.
pub fn court_ward_bonus_ward(pip_sum: i32) -> i32 {
    COURT_WARD_MIN_WARD + pip_tier(pip_sum) - 1
}

/// Second-person verb agreement for the human ("You ..."), third-person for
/// rivals ("Morvan ...").
pub(crate) fn verb(pid: usize, third: &'static str, second: &'static str) -> &'static str {
    if pid == HUMAN {
        second
    } else {
        third
    }
}

// ---------------------------------------------------------------------------
// Cards
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Suit {
    Spades,
    Hearts,
    Diamonds,
    Clubs,
}

impl Suit {
    pub fn is_red(self) -> bool {
        matches!(self, Suit::Hearts | Suit::Diamonds)
    }
    pub fn is_black(self) -> bool {
        !self.is_red()
    }
    pub fn name(self) -> &'static str {
        match self {
            Suit::Spades => "Spades",
            Suit::Hearts => "Hearts",
            Suit::Diamonds => "Diamonds",
            Suit::Clubs => "Clubs",
        }
    }
    pub fn plural(self) -> &'static str {
        match self {
            Suit::Spades => "Spades",
            Suit::Hearts => "Hearts",
            Suit::Diamonds => "Diamonds",
            Suit::Clubs => "Clubs",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rank {
    Ace,
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Jack,
    Queen,
    King,
    Joker,
}

impl Rank {
    pub fn label(self) -> &'static str {
        match self {
            Rank::Ace => "A",
            Rank::Two => "2",
            Rank::Three => "3",
            Rank::Four => "4",
            Rank::Five => "5",
            Rank::Six => "6",
            Rank::Seven => "7",
            Rank::Eight => "8",
            Rank::Nine => "9",
            Rank::Ten => "10",
            Rank::Jack => "J",
            Rank::Queen => "Q",
            Rank::King => "K",
            Rank::Joker => "Joker",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Rank::Ace => "Ace",
            Rank::Two => "Two",
            Rank::Three => "Three",
            Rank::Four => "Four",
            Rank::Five => "Five",
            Rank::Six => "Six",
            Rank::Seven => "Seven",
            Rank::Eight => "Eight",
            Rank::Nine => "Nine",
            Rank::Ten => "Ten",
            Rank::Jack => "Jack",
            Rank::Queen => "Queen",
            Rank::King => "King",
            Rank::Joker => "Joker",
        }
    }

    pub fn is_low_magic(self) -> bool {
        matches!(
            self,
            Rank::Three | Rank::Four | Rank::Five | Rank::Six | Rank::Seven
        )
    }

    /// Pip value for pair magic (Joker substitutes as a 3).
    pub fn pip_value(self) -> i32 {
        match self {
            Rank::Ace => 1,
            Rank::Two => 2,
            Rank::Three => 3,
            Rank::Four => 4,
            Rank::Five => 5,
            Rank::Six => 6,
            Rank::Seven => 7,
            Rank::Eight => 8,
            Rank::Nine => 9,
            Rank::Ten => 10,
            Rank::Jack => 11,
            Rank::Queen => 12,
            Rank::King => 13,
            Rank::Joker => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Card {
    pub id: u8,
    pub suit: Option<Suit>,
    pub rank: Rank,
}

impl Card {
    pub fn from_id(id: u8) -> Self {
        if id >= 52 {
            return Card {
                id,
                suit: None,
                rank: Rank::Joker,
            };
        }
        let suit = match id / 13 {
            0 => Suit::Spades,
            1 => Suit::Hearts,
            2 => Suit::Diamonds,
            _ => Suit::Clubs,
        };
        let rank = match id % 13 {
            0 => Rank::Ace,
            1 => Rank::Two,
            2 => Rank::Three,
            3 => Rank::Four,
            4 => Rank::Five,
            5 => Rank::Six,
            6 => Rank::Seven,
            7 => Rank::Eight,
            8 => Rank::Nine,
            9 => Rank::Ten,
            10 => Rank::Jack,
            11 => Rank::Queen,
            _ => Rank::King,
        };
        Card {
            id,
            suit: Some(suit),
            rank,
        }
    }

    pub fn full_deck() -> Vec<Card> {
        (0..54u8).map(Card::from_id).collect()
    }

    pub fn is_joker(self) -> bool {
        self.rank == Rank::Joker
    }

    pub fn is_red(self) -> bool {
        self.suit.map(|s| s.is_red()).unwrap_or(false)
    }

    pub fn is_black(self) -> bool {
        self.suit.map(|s| s.is_black()).unwrap_or(false)
    }

    /// Cursed Queen: the Queen of Spades, the cursed highest card in the game.
    pub fn is_cursed_queen(self) -> bool {
        self.rank == Rank::Queen && self.suit == Some(Suit::Spades)
    }

    /// The unique court card identity for every Jack, Queen and King.
    pub fn court(self) -> Option<CourtCard> {
        let suit = self.suit?;
        match self.rank {
            Rank::Jack => Some(match suit {
                Suit::Spades => CourtCard::JackOfSpades,
                Suit::Hearts => CourtCard::JackOfHearts,
                Suit::Diamonds => CourtCard::JackOfDiamonds,
                Suit::Clubs => CourtCard::JackOfClubs,
            }),
            Rank::Queen => Some(match suit {
                Suit::Spades => CourtCard::QueenOfSpades,
                Suit::Hearts => CourtCard::QueenOfHearts,
                Suit::Diamonds => CourtCard::QueenOfDiamonds,
                Suit::Clubs => CourtCard::QueenOfClubs,
            }),
            Rank::King => Some(match suit {
                Suit::Spades => CourtCard::KingOfSpades,
                Suit::Hearts => CourtCard::KingOfHearts,
                Suit::Diamonds => CourtCard::KingOfDiamonds,
                Suit::Clubs => CourtCard::KingOfClubs,
            }),
            _ => None,
        }
    }

    /// Strength for duels and ordering.
    /// Ace = 1, ..., King = 13, Joker = 14, Cursed Queen = 15.
    pub fn strength(self) -> i32 {
        if self.is_cursed_queen() {
            15
        } else {
            match self.rank {
                Rank::Ace => 1,
                Rank::Two => 2,
                Rank::Three => 3,
                Rank::Four => 4,
                Rank::Five => 5,
                Rank::Six => 6,
                Rank::Seven => 7,
                Rank::Eight => 8,
                Rank::Nine => 9,
                Rank::Ten => 10,
                Rank::Jack => 11,
                Rank::Queen => 12,
                Rank::King => 13,
                Rank::Joker => 14,
            }
        }
    }

    pub fn name(self) -> String {
        if let Some(court) = self.court() {
            return format!(
                "{} ({} of {})",
                court.name(),
                self.rank.name(),
                self.suit.map(|s| s.name()).unwrap_or("")
            );
        }
        match (self.rank, self.suit) {
            (Rank::Joker, _) => "Joker".to_string(),
            (rank, Some(suit)) => format!("{} of {}", rank.name(), suit.name()),
            (rank, None) => rank.name().to_string(),
        }
    }

    pub fn name_lower(self) -> String {
        let s = self.name();
        let mut chars = s.chars();
        match chars.next() {
            Some(c) => c.to_lowercase().collect::<String>() + chars.as_str(),
            None => s,
        }
    }

    /// Low magic card: a literal 3–7. Jokers are handled separately.
    pub fn is_low_magic(self) -> bool {
        self.rank.is_low_magic() && self.suit.is_some()
    }

    /// Black or red school for literal 3–7 magic cards. Joker = None.
    pub fn magic_color(self) -> Option<PairColor> {
        if self.is_low_magic() {
            if self.is_black() {
                Some(PairColor::Black)
            } else {
                Some(PairColor::Red)
            }
        } else {
            None
        }
    }

    /// Colour of a non-face partner card (Ace–10): any non-face card of the
    /// same colour may partner a 3–7 for pair magic. Face cards and Jokers
    /// return None (a Joker is handled separately as a wild fallback).
    pub fn partner_color(self) -> Option<PairColor> {
        if self.suit.is_some() && self.court().is_none() && !self.is_joker() {
            if self.is_black() {
                Some(PairColor::Black)
            } else {
                Some(PairColor::Red)
            }
        } else {
            None
        }
    }

    pub fn asset_name(self) -> String {
        format!("generated/cards/card_{:02}.png", self.id)
    }
}

/// The twelve unique court cards. Every Jack, Queen and King has its own
/// effect, named for what it does; only Cursed Queen is unplayable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CourtCard {
    JackOfSpades,
    QueenOfSpades,
    KingOfSpades,
    JackOfHearts,
    QueenOfHearts,
    KingOfHearts,
    JackOfDiamonds,
    QueenOfDiamonds,
    KingOfDiamonds,
    JackOfClubs,
    QueenOfClubs,
    KingOfClubs,
}

impl CourtCard {
    pub const ALL: [CourtCard; 12] = [
        CourtCard::JackOfSpades,
        CourtCard::QueenOfSpades,
        CourtCard::KingOfSpades,
        CourtCard::JackOfHearts,
        CourtCard::QueenOfHearts,
        CourtCard::KingOfHearts,
        CourtCard::JackOfDiamonds,
        CourtCard::QueenOfDiamonds,
        CourtCard::KingOfDiamonds,
        CourtCard::JackOfClubs,
        CourtCard::QueenOfClubs,
        CourtCard::KingOfClubs,
    ];

    pub fn suit(self) -> Suit {
        match self {
            CourtCard::JackOfSpades
            | CourtCard::QueenOfSpades
            | CourtCard::KingOfSpades => Suit::Spades,
            CourtCard::JackOfHearts | CourtCard::QueenOfHearts | CourtCard::KingOfHearts => {
                Suit::Hearts
            }
            CourtCard::JackOfDiamonds
            | CourtCard::QueenOfDiamonds
            | CourtCard::KingOfDiamonds => Suit::Diamonds,
            CourtCard::JackOfClubs | CourtCard::QueenOfClubs | CourtCard::KingOfClubs => {
                Suit::Clubs
            }
        }
    }

    pub fn rank(self) -> Rank {
        match self {
            CourtCard::JackOfSpades
            | CourtCard::JackOfHearts
            | CourtCard::JackOfDiamonds
            | CourtCard::JackOfClubs => Rank::Jack,
            CourtCard::QueenOfSpades
            | CourtCard::QueenOfHearts
            | CourtCard::QueenOfDiamonds
            | CourtCard::QueenOfClubs => Rank::Queen,
            CourtCard::KingOfSpades
            | CourtCard::KingOfHearts
            | CourtCard::KingOfDiamonds
            | CourtCard::KingOfClubs => Rank::King,
        }
    }

    /// The real card in the 54-card deck for this court identity.
    pub fn card(self) -> Card {
        let suit_idx = match self.suit() {
            Suit::Spades => 0u8,
            Suit::Hearts => 13,
            Suit::Diamonds => 26,
            Suit::Clubs => 39,
        };
        let rank_idx = match self.rank() {
            Rank::Jack => 10,
            Rank::Queen => 11,
            _ => 12,
        };
        Card::from_id(suit_idx + rank_idx)
    }

    /// Proper card name, e.g. "King's Hex".
    pub fn name(self) -> &'static str {
        match self {
            CourtCard::JackOfSpades => "Jack's Guess",
            CourtCard::QueenOfSpades => "Cursed Queen",
            CourtCard::KingOfSpades => "King's Hex",
            CourtCard::JackOfHearts => "Jack's Vow",
            CourtCard::QueenOfHearts => "Queen's Mercy",
            CourtCard::KingOfHearts => "King's Gift",
            CourtCard::JackOfDiamonds => "Jack's Windfall",
            CourtCard::QueenOfDiamonds => "Queen's Gaze",
            CourtCard::KingOfDiamonds => "King's Ransom",
            CourtCard::JackOfClubs => "Jack's Shakedown",
            CourtCard::QueenOfClubs => "Queen's Command",
            CourtCard::KingOfClubs => "King's Standard",
        }
    }

    /// One-line tagline without the strength prefix.
    pub fn tagline(self) -> &'static str {
        match self {
            CourtCard::JackOfSpades => "Priced guess",
            CourtCard::QueenOfSpades => "Cursed trump",
            CourtCard::KingOfSpades => "Damage curse",
            CourtCard::JackOfHearts => "Heal 2 + 2 Ward",
            CourtCard::QueenOfHearts => "Heal 5 + 1 each",
            CourtCard::KingOfHearts => "Secret swap",
            CourtCard::JackOfDiamonds => "Draw 2 cards",
            CourtCard::QueenOfDiamonds => "Full hand peek",
            CourtCard::KingOfDiamonds => "Steal + replacement",
            CourtCard::JackOfClubs => "Strip low + 1 dmg",
            CourtCard::QueenOfClubs => "Discard high or burn",
            CourtCard::KingOfClubs => "Rally: 1 dmg + Ward",
        }
    }

    /// Complete rules text shown on the selected-card panel and in prompts.
    pub fn description(self) -> &'static str {
        match self {
            CourtCard::JackOfSpades => {
                "Name a rank against a rival. Hit: they discard it and take 2 fire damage. Miss: nothing happens."
            }
            CourtCard::QueenOfSpades => {
                "Cannot be played. Wins every duel, but if discarded from your hand you are eliminated."
            }
            CourtCard::KingOfSpades => {
                "Hex a rival until the end of your next turn. Every time the hexed rival takes damage, they take 1 extra — from any source, including their own cards."
            }
            CourtCard::JackOfHearts => {
                "Restore 2 HP and gain 2 Ward. Ward absorbs damage, 1 for 1, until spent."
            }
            CourtCard::QueenOfHearts => {
                "Restore 5 HP to yourself. Every living rival also restores 1 HP."
            }
            CourtCard::KingOfHearts => {
                "You and the target each secretly give one card, then swap."
            }
            CourtCard::JackOfDiamonds => {
                "Draw 2 cards from the deck. Drawing through an empty deck reshuffles the discard pile and raises the stakes."
            }
            CourtCard::QueenOfDiamonds => {
                "Secretly view the target's whole hand. Every card is marked SEEN on their panel until it leaves their hand."
            }
            CourtCard::KingOfDiamonds => {
                "Look at a rival's hand and take one card of your choice. That rival draws a replacement from the deck."
            }
            CourtCard::JackOfClubs => {
                "Choose a rival. They discard their lowest-strength card and take 1 fire damage. If Cursed Queen is their only card, it is forced out and claims them."
            }
            CourtCard::QueenOfClubs => {
                "Choose a rival. They either discard their highest-strength card or take 2 fire damage. Discarding Cursed Queen this way eliminates its holder."
            }
            CourtCard::KingOfClubs => {
                "Deal 1 fire damage to every rival and gain 1 Ward for each rival struck. Fire Shield turns a hit back and denies its Ward."
            }
        }
    }

    /// Target filter for court cards that need a rival; None for self-cast or
    /// global effects.
    pub fn target_kind(self) -> Option<TargetKind> {
        match self {
            CourtCard::JackOfSpades => Some(TargetKind::Guess),
            CourtCard::QueenOfSpades => None,
            CourtCard::KingOfSpades => Some(TargetKind::Hex),
            CourtCard::JackOfHearts => None,
            CourtCard::QueenOfHearts => None,
            CourtCard::KingOfHearts => Some(TargetKind::Gift),
            CourtCard::JackOfDiamonds => None,
            CourtCard::QueenOfDiamonds => Some(TargetKind::Gaze),
            CourtCard::KingOfDiamonds => Some(TargetKind::Ransom),
            CourtCard::JackOfClubs => Some(TargetKind::Shakedown),
            CourtCard::QueenOfClubs => Some(TargetKind::Command),
            CourtCard::KingOfClubs => None,
        }
    }

    /// Cards that also need another card in the caster's own hand.
    pub fn needs_own_partner(self) -> bool {
        matches!(self, CourtCard::KingOfHearts)
    }
}

// ---------------------------------------------------------------------------
// Spells, guesses and pair magic
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PairColor {
    Black,
    Red,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlackSpell {
    CursedFireball,
    LesserEvil,
    RoguesHeist,
}

impl BlackSpell {
    pub const ALL: [BlackSpell; 3] = [
        BlackSpell::CursedFireball,
        BlackSpell::LesserEvil,
        BlackSpell::RoguesHeist,
    ];
    pub fn name(self) -> &'static str {
        match self {
            BlackSpell::CursedFireball => "Cursed Fireball",
            BlackSpell::LesserEvil => "Lesser Evil",
            BlackSpell::RoguesHeist => "Rogue's Heist",
        }
    }
    pub fn subtitle(self) -> &'static str {
        match self {
            BlackSpell::CursedFireball => "Pip-Scaled Blast",
            BlackSpell::LesserEvil => "Low Pips, Low Cost",
            BlackSpell::RoguesHeist => "Low Pips, Low Cost",
        }
    }
    /// Effect text with the numbers for the pair actually chosen.
    pub fn description_for(self, pip_sum: i32) -> String {
        match self {
            BlackSpell::CursedFireball => format!(
                "Take 1 damage, then deal {} fire damage to each of two different rivals — or to the sole remaining rival if only one is left.",
                cursed_fireball_damage(pip_sum)
            ),
            BlackSpell::LesserEvil => format!(
                "Take {} damage, then one rival discards their highest card and takes 2 fire damage.",
                pip_sum_damage(pip_sum)
            ),
            BlackSpell::RoguesHeist => format!(
                "Take {} damage. Look at a rival's hand and steal one card of your choice into yours. You remember the rest of their hand.",
                pip_sum_damage(pip_sum)
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RedSpell {
    FireShield,
    MendingBubble,
    CourtWard,
}

impl RedSpell {
    pub const ALL: [RedSpell; 3] = [RedSpell::FireShield, RedSpell::MendingBubble, RedSpell::CourtWard];
    pub fn name(self) -> &'static str {
        match self {
            RedSpell::FireShield => "Fire Shield",
            RedSpell::MendingBubble => "Mending Bubble",
            RedSpell::CourtWard => "Court Ward",
        }
    }
    pub fn subtitle(self) -> &'static str {
        match self {
            RedSpell::FireShield => "Turn It Back",
            RedSpell::MendingBubble => "Healing Bubble",
            RedSpell::CourtWard => "Untouchable",
        }
    }
    /// Effect text with the numbers for the pair actually chosen.
    pub fn description_for(self, pip_sum: i32) -> String {
        match self {
            RedSpell::FireShield => format!(
                "The next time a rival's card would damage you, prevent it and reflect that damage + {} back at them. Ends when triggered or at your next turn.",
                fire_shield_reflect_bonus(pip_sum)
            ),
            RedSpell::MendingBubble => format!(
                "Restore {} HP (up to 10).",
                mending_bubble_heal(pip_sum)
            ),
            RedSpell::CourtWard => format!(
                "Until your next turn, rivals cannot target you with any card, and you gain {} Ward. The Ninth Wave still hits everyone.",
                court_ward_bonus_ward(pip_sum)
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CopySpell {
    Stoke,
    Two,
    Eight,
    Nine,
    Ten,
    Ace,
}

impl CopySpell {
    /// The Joker copies only the basic (non-court) spells. Court cards are
    /// unique and cannot be borrowed.
    pub const ALL: [CopySpell; 6] = [
        CopySpell::Ace,
        CopySpell::Two,
        CopySpell::Eight,
        CopySpell::Nine,
        CopySpell::Ten,
        CopySpell::Stoke,
    ];
    pub fn name(self) -> &'static str {
        match self {
            CopySpell::Stoke => "3–7 · Stoke",
            CopySpell::Two => "2 · Duel",
            CopySpell::Eight => "8 · Octet Ward",
            CopySpell::Nine => "9 · Ninth Wave",
            CopySpell::Ten => "10 · Reclaim",
            CopySpell::Ace => "A · Fireball",
        }
    }
    pub fn target_kind(self) -> Option<TargetKind> {
        match self {
            CopySpell::Ace => Some(TargetKind::Fireball),
            CopySpell::Two => Some(TargetKind::Duel),
            CopySpell::Eight | CopySpell::Nine | CopySpell::Ten | CopySpell::Stoke => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Guess {
    Ace,
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Jack,
    Queen,
    King,
    CursedQueen,
    Joker,
}

impl Guess {
    /// All legal guesses. Jack catches any Jack; Cursed Queen and Joker are
    /// separate, specific guesses.
    pub const ALL: [Guess; 15] = [
        Guess::Ace,
        Guess::Two,
        Guess::Three,
        Guess::Four,
        Guess::Five,
        Guess::Six,
        Guess::Seven,
        Guess::Eight,
        Guess::Nine,
        Guess::Ten,
        Guess::Jack,
        Guess::Queen,
        Guess::King,
        Guess::CursedQueen,
        Guess::Joker,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Guess::Ace => "Ace",
            Guess::Two => "2",
            Guess::Three => "3",
            Guess::Four => "4",
            Guess::Five => "5",
            Guess::Six => "6",
            Guess::Seven => "7",
            Guess::Eight => "8",
            Guess::Nine => "9",
            Guess::Ten => "10",
            Guess::Jack => "Jack",
            Guess::Queen => "Queen",
            Guess::King => "King",
            Guess::CursedQueen => "Cursed Queen",
            Guess::Joker => "Joker",
        }
    }
    pub fn from_rank(rank: Rank) -> Option<Guess> {
        Some(match rank {
            Rank::Ace => Guess::Ace,
            Rank::Two => Guess::Two,
            Rank::Three => Guess::Three,
            Rank::Four => Guess::Four,
            Rank::Five => Guess::Five,
            Rank::Six => Guess::Six,
            Rank::Seven => Guess::Seven,
            Rank::Eight => Guess::Eight,
            Rank::Nine => Guess::Nine,
            Rank::Ten => Guess::Ten,
            Rank::Jack => Guess::Jack,
            Rank::Queen => Guess::Queen,
            Rank::King => Guess::King,
            Rank::Joker => Guess::Joker,
        })
    }
    pub fn matches(self, card: Card) -> bool {
        if card.is_joker() {
            return self == Guess::Joker;
        }
        if card.is_cursed_queen() {
            return self == Guess::CursedQueen;
        }
        match card.rank {
            Rank::Ace => self == Guess::Ace,
            Rank::Two => self == Guess::Two,
            Rank::Three => self == Guess::Three,
            Rank::Four => self == Guess::Four,
            Rank::Five => self == Guess::Five,
            Rank::Six => self == Guess::Six,
            Rank::Seven => self == Guess::Seven,
            Rank::Eight => self == Guess::Eight,
            Rank::Nine => self == Guess::Nine,
            Rank::Ten => self == Guess::Ten,
            Rank::Jack => self == Guess::Jack,
            Rank::Queen => self == Guess::Queen,
            Rank::King => self == Guess::King,
            Rank::Joker => self == Guess::Joker,
        }
    }
    /// Convert a known card into the guess that catches it.
    pub fn countering(card: Card) -> Option<Guess> {
        if card.is_joker() {
            Some(Guess::Joker)
        } else if card.is_cursed_queen() {
            Some(Guess::CursedQueen)
        } else {
            Guess::from_rank(card.rank)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetKind {
    Duel,
    Guess,
    Gaze,
    Gift,
    Shakedown,
    Command,
    Hex,
    Ransom,
    Fireball,
    BlackMagic,
}

// ---------------------------------------------------------------------------
// Players, log, phases
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Player {
    pub id: usize,
    pub name: String,
    pub title: String,
    pub is_human: bool,
    pub alive: bool,
    pub hp: i32,
    pub max_hp: i32,
    pub hand: Vec<Card>,
    /// Absorbs damage from any source, 1-for-1, until spent.
    pub ward: i32,
    /// Fire Shield: reflects the next rival card damage, then ends (or at next turn).
    pub fire_shield: bool,
    /// Extra damage added to the Fire Shield reflection (0 / 1 / 2 by pip tier).
    pub fire_shield_bonus: i32,
    /// Court Ward: cannot be targeted by rival cards until your next turn.
    pub court_ward: bool,
    /// Stoke is a free action usable at most once per turn.
    pub stoked_this_turn: bool,
    pub eliminated_reason: Option<String>,
    pub final_card: Option<Card>,
    pub final_hp: i32,
    /// AI personality seed; unused for the human.
    pub persona: AiPersona,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiPersona {
    Human,
    Ember, // Morvan: bold, loves fire
    Moon,  // Selene: patient, values knowledge and shields
    Veil,  // Azrael: unpredictable
}

impl AiPersona {
    pub fn for_id(id: usize) -> Self {
        match id {
            0 => AiPersona::Human,
            1 => AiPersona::Ember,
            2 => AiPersona::Moon,
            _ => AiPersona::Veil,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogKind {
    Info,
    Spell,
    Damage,
    Elimination,
    Good,
    System,
}

/// Visual family of a card's projectile, so the board can colour-code effects
/// at a glance (fire = damage, wave = Ninth Wave, shadow = black magic, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProjectileKind {
    Fire,
    Wave,
    Shadow,
    Duel,
    Ward,
    Heal,
    Draw,
    Arcane,
}

/// One projectile thrown from `from` to a player affected by a card, attached
/// to the log entry that announces the effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CardProjectile {
    pub from: usize,
    pub to: usize,
    pub kind: ProjectileKind,
}

impl CardProjectile {
    pub const fn new(from: usize, to: usize, kind: ProjectileKind) -> Self {
        Self { from, to, kind }
    }

    /// A spell aimed at the caster themself (ward, heal, draw, self-cost...).
    pub const fn self_cast(pid: usize, kind: ProjectileKind) -> Self {
        Self { from: pid, to: pid, kind }
    }
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub turn: u32,
    pub text: String,
    pub kind: LogKind,
    /// Presentation hint: projectiles thrown at players affected by this entry.
    pub projectiles: Vec<CardProjectile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    HumanTurn,
    AiTurn,
    Resolving,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    SoleSurvivor,
    EveryoneFell,
}

impl EndReason {
    pub fn headline(self) -> &'static str {
        match self {
            EndReason::SoleSurvivor => "Last Wizard Standing",
            EndReason::EveryoneFell => "The Darkness Takes All",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            EndReason::SoleSurvivor => "Every other wizard has fallen. The survivor wins the round.",
            EndReason::EveryoneFell => "No wizard remains standing. There is no winner.",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Await {
    /// Human played Reclaim: choose `count` cards to put on the bottom.
    Bottom { count: usize },
    /// Human is in a duel and must choose a card to wager. The other
    /// participant's wager is already committed (hidden) in `cpu_wager`.
    Wager {
        opponent: usize,
        cpu_wager: Card,
        human_is_caster: bool,
    },
    /// Human cast Rogue's Heist or King's Ransom: choose a card from `cards`.
    /// With `replacement`, the victim draws a card after the theft (Ransom).
    Steal {
        target: usize,
        cards: Vec<Card>,
        replacement: bool,
    },
    /// Human is the target of an AI's Queen's Command and must choose whether
    /// to discard their highest card (`highest`) or take `damage` fire damage.
    Command {
        caster: usize,
        highest: Card,
        damage: i32,
    },
    /// Human is in a King's Gift and must choose a card to give. The other
    /// participant's gift is already committed (hidden) in `cpu_gift`.
    KingGift {
        opponent: usize,
        cpu_gift: Card,
        human_is_caster: bool,
    },
    /// Human gets to see a hand.
    Reveal {
        title: String,
        subtitle: String,
        cards: Vec<Card>,
        footer: String,
    },
}

/// An active King's Hex. It amplifies every damage event the target takes
/// until the end of the caster's next turn (or until either leaves play).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HexMark {
    pub target: usize,
    pub caster: usize,
    /// Turn number on which the Hex was cast. It expires when the caster
    /// finishes a later turn.
    pub cast_turn: u32,
}

/// Highest-strength card in a hand (first on a tie, e.g. two Jokers).
pub fn highest_card_in(hand: &[Card]) -> Option<Card> {
    let mut best: Option<(i32, Card)> = None;
    for &c in hand {
        let s = c.strength();
        if best.map(|(bs, _)| s > bs).unwrap_or(true) {
            best = Some((s, c));
        }
    }
    best.map(|(_, c)| c)
}

/// Lowest-strength card in a hand (first on a tie).
pub fn lowest_card_in(hand: &[Card]) -> Option<Card> {
    let mut best: Option<(i32, Card)> = None;
    for &c in hand {
        let s = c.strength();
        if best.map(|(bs, _)| s < bs).unwrap_or(true) {
            best = Some((s, c));
        }
    }
    best.map(|(_, c)| c)
}

#[derive(Clone, Debug)]
pub enum Step {
    Fireball { caster: usize, target: usize },
    CursedFireballBlast { caster: usize, target: usize, base: i32 },
    LesserEvil { caster: usize, target: usize },
    Duel { caster: usize, target: usize },
    JackHit { caster: usize, target: usize, guess: Guess },
    Peek { viewer: usize, target: usize },
    KingGift { caster: usize, target: usize },
    Plunder { caster: usize, target: usize },
    Shakedown { caster: usize, target: usize },
    Command { caster: usize, target: usize },
    Ransom { caster: usize, target: usize },
    Standard { caster: usize },
    BottomDraw { caster: usize },
    BottomChoice { caster: usize, count: usize },
    WaveHit { caster: usize, target: usize },
    SelfDamage { caster: usize, amount: i32, label: String },
}

#[derive(Clone, Debug, Default)]
pub struct AiMemory {
    /// Cards this AI knows are currently in an opponent's hand. Maintained
    /// only from genuine reveals (peeks, duel wagers, gifts, thefts).
    pub known: HashMap<usize, Vec<Card>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PairInfo {
    pub color: PairColor,
    pub indices: [usize; 2],
    pub pip_sum: i32,
}

// ---------------------------------------------------------------------------
// RNG
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng {
            state: seed ^ 0xA0761D6478BD642F,
        };
        for _ in 0..4 {
            rng.next_u64();
        }
        rng
    }
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    pub fn gen_range(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next_u64() % n as u64) as usize
    }
    pub fn chance(&mut self, p: f32) -> bool {
        let v = (self.next_u64() >> 40) as f32 / (1u32 << 24) as f32;
        v < p
    }
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.gen_range(i + 1);
            items.swap(i, j);
        }
    }
    pub fn jitter(&mut self, amount: f32) -> f32 {
        let a = (self.next_u64() >> 40) as f32 / (1u32 << 24) as f32; // 0..1
        (a * 2.0 - 1.0) * amount
    }
}

// ---------------------------------------------------------------------------
// Game
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Game {
    pub players: Vec<Player>,
    pub deck: VecDeque<Card>,
    /// Public discard pile, oldest first. Played and discarded cards only.
    pub discard: Vec<Card>,
    pub current: usize,
    pub turn_number: u32,
    pub phase: Phase,
    pub queue: VecDeque<Step>,
    pub awaiting: Option<Await>,
    pub log: Vec<LogEntry>,
    pub rng: Rng,
    /// Rising Stakes: every time the deck is reborn from the discard pile this
    /// rises by one and all card damage dealt to rivals rises with it.
    pub heat: u32,
    /// Active King's Hex (at most one — there is one King of Spades).
    pub hex: Option<HexMark>,
    pub winners: Vec<usize>,
    pub end_reason: Option<EndReason>,
    pub ai_memory: Vec<AiMemory>,
    /// Cards the human knows are in a rival's hand. Maintained only from
    /// genuine reveals. Purely a memory aid.
    pub human_notes: HashMap<usize, Vec<Card>>,
    /// Incremented whenever a new turn begins. Used by the UI to restart the AI timer.
    pub turn_serial: u32,
    pub seed: u64,
    /// Optional presentation capture: when enabled, every log entry also stores
    /// a full snapshot of the game immediately after that entry.
    pub log_snapshots: Option<Vec<Game>>,
}

pub const PLAYER_SETUP: [(&str, &str); 4] = [
    ("You", "The Circle's Elder"),
    ("Morvan", "The Ember-Handed"),
    ("Selene", "The Moon-Eyed"),
    ("Azrael", "The Veiled"),
];

impl Game {
    pub fn new_game(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut shuffled: Vec<Card> = Card::full_deck();
        rng.shuffle(&mut shuffled);
        let deck: VecDeque<Card> = shuffled.into();

        let mut players = Vec::new();
        for id in 0..4 {
            let (name, title) = PLAYER_SETUP[id];
            players.push(Player {
                id,
                name: name.to_string(),
                title: title.to_string(),
                is_human: id == HUMAN,
                alive: true,
                hp: MAX_HP,
                max_hp: MAX_HP,
                hand: Vec::new(),
                ward: 0,
                fire_shield: false,
                fire_shield_bonus: 0,
                court_ward: false,
                stoked_this_turn: false,
                eliminated_reason: None,
                final_card: None,
                final_hp: MAX_HP,
                persona: AiPersona::for_id(id),
            });
        }

        let mut game = Game {
            players,
            deck,
            discard: Vec::new(),
            current: HUMAN,
            turn_number: 0,
            phase: Phase::HumanTurn,
            queue: VecDeque::new(),
            awaiting: None,
            log: Vec::new(),
            rng,
            heat: 0,
            hex: None,
            winners: Vec::new(),
            end_reason: None,
            ai_memory: vec![AiMemory::default(); 4],
            human_notes: HashMap::new(),
            turn_serial: 0,
            seed,
            log_snapshots: None,
        };

        // Everyone takes four starting hand cards, face down to the others.
        for pid in 0..4 {
            for _ in 0..START_HAND {
                if let Some(card) = game.deck.pop_front() {
                    game.players[pid].hand.push(card);
                }
            }
        }
        game.push_log(
            "The cards are dealt. Each wizard holds four secret cards and 10 HP.",
            LogKind::System,
        );
        game.push_log(
            "You are the oldest and wisest, so you take the first turn.",
            LogKind::System,
        );
        game.push_log(
            "At the start of your turn draw a card, then play one card. Drop to 0 HP and you are out.",
            LogKind::Info,
        );
        game.begin_turn(HUMAN);
        game
    }

    // ---- inspection helpers -------------------------------------------------

    pub fn player(&self, pid: usize) -> &Player {
        &self.players[pid]
    }

    pub fn alive_count(&self) -> usize {
        self.players.iter().filter(|p| p.alive).count()
    }

    pub fn other_alive(&self, pid: usize) -> Vec<usize> {
        (0..self.players.len())
            .filter(|&p| p != pid && self.players[p].alive)
            .collect()
    }

    /// Public information only: whether Cursed Queen has been discarded. If not,
    /// it is somewhere in the deck or in a hidden hand — never leaked.
    pub fn cursed_queen_location(&self) -> &'static str {
        let qs = Card::from_id(11); // Queen of Spades
        if self.discard.contains(&qs) {
            "Discard"
        } else {
            "Hidden"
        }
    }

    pub fn card_is_known(&self, ai: usize, target: usize) -> Option<Card> {
        self.ai_memory
            .get(ai)
            .and_then(|m| m.known.get(&target))
            .and_then(|v| v.first().copied())
    }

    pub fn cards_known_by(&self, ai: usize, target: usize) -> Vec<Card> {
        self.ai_memory
            .get(ai)
            .and_then(|m| m.known.get(&target))
            .cloned()
            .unwrap_or_default()
    }

    pub fn last_log(&self) -> Option<&LogEntry> {
        self.log.last()
    }

    pub fn recent_log(&self, n: usize) -> Vec<&LogEntry> {
        let start = self.log.len().saturating_sub(n);
        self.log[start..].iter().collect()
    }

    /// Full availability check for a single hand index (selection legality).
    pub fn card_action_available(&self, pid: usize, idx: usize) -> bool {
        let p = &self.players[pid];
        let Some(card) = p.hand.get(idx).copied() else {
            return false;
        };
        if !p.alive || card.is_cursed_queen() {
            return false;
        }
        if card.is_joker() {
            return true;
        }
        if let Some(court) = card.court() {
            if court.needs_own_partner() && p.hand.len() < 2 {
                return false;
            }
            return match court.target_kind() {
                Some(kind) => !self.valid_targets(pid, kind).is_empty(),
                None => true,
            };
        }
        match card.rank {
            Rank::Ace => !self.valid_targets(pid, TargetKind::Fireball).is_empty(),
            Rank::Two => p.hand.len() >= 2 && !self.valid_targets(pid, TargetKind::Duel).is_empty(),
            Rank::Three
            | Rank::Four
            | Rank::Five
            | Rank::Six
            | Rank::Seven => {
                // Before the free Stoke is used, any 3–7 is playable. After
                // it, the card is only useful if it can join an executable
                // pair ritual.
                !p.stoked_this_turn
                    || self
                        .pair_colors_with_card(pid, idx)
                        .iter()
                        .any(|&color| self.pair_color_has_spell(pid, color))
            }
            Rank::Eight | Rank::Nine | Rank::Ten => true,
            _ => false,
        }
    }

    /// True if `color` has at least one spell with a legal target/state for
    /// this wizard (the pair itself still has to be assembled separately).
    pub fn pair_color_has_spell(&self, pid: usize, color: PairColor) -> bool {
        match color {
            PairColor::Black => BlackSpell::ALL.iter().any(|&spell| {
                self.black_spell_targets(pid, spell).len()
                    >= self.black_spell_target_count(pid, spell)
            }),
            PairColor::Red => RedSpell::ALL
                .iter()
                .any(|&spell| self.red_spell_available(pid, spell)),
        }
    }

    pub fn has_any_play(&self, pid: usize) -> bool {
        let n = self.players[pid].hand.len();
        (0..n).any(|i| self.card_action_available(pid, i))
    }

    /// True when the wizard has no legal play and must pass.
    pub fn can_pass(&self, pid: usize) -> bool {
        !self.has_any_play(pid)
    }

    pub fn valid_targets(&self, actor: usize, kind: TargetKind) -> Vec<usize> {
        (0..self.players.len())
            .filter(|&t| self.target_allowed(actor, t, kind))
            .collect()
    }

    pub fn target_allowed(&self, actor: usize, target: usize, kind: TargetKind) -> bool {
        if target == actor || target >= self.players.len() {
            return false;
        }
        let t = &self.players[target];
        if !t.alive || t.court_ward {
            return false;
        }
        match kind {
            TargetKind::Fireball | TargetKind::BlackMagic | TargetKind::Command | TargetKind::Hex => {
                true
            }
            TargetKind::Duel
            | TargetKind::Guess
            | TargetKind::Gaze
            | TargetKind::Gift
            | TargetKind::Shakedown
            | TargetKind::Ransom => !t.hand.is_empty(),
        }
    }

    pub fn hex_target(&self) -> Option<usize> {
        self.hex.map(|h| h.target)
    }

    /// Number of distinct rivals a black spell must target. Cursed Fireball
    /// needs two while at least two rivals are alive, but can still target
    /// the sole remaining rival when only one enemy is left.
    pub fn black_spell_target_count(&self, pid: usize, spell: BlackSpell) -> usize {
        match spell {
            BlackSpell::CursedFireball => self
                .players
                .iter()
                .filter(|p| p.alive && p.id != pid)
                .count()
                .clamp(1, 2),
            BlackSpell::LesserEvil | BlackSpell::RoguesHeist => 1,
        }
    }

    /// Targets valid for a specific black-magic spell (ignoring the pair).
    pub fn black_spell_targets(&self, pid: usize, spell: BlackSpell) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.players.len())
            .filter(|&t| {
                t != pid && self.players[t].alive && !self.players[t].court_ward
            })
            .collect();
        match spell {
            BlackSpell::LesserEvil | BlackSpell::RoguesHeist => {
                v.retain(|&t| !self.players[t].hand.is_empty())
            }
            BlackSpell::CursedFireball => {}
        }
        v
    }

    pub fn black_spell_available(&self, pid: usize, spell: BlackSpell) -> bool {
        self.pair_info_for(pid, PairColor::Black).is_some()
            && self.black_spell_targets(pid, spell).len()
                >= self.black_spell_target_count(pid, spell)
    }

    fn pair_pip_for(hand: &[Card], color: PairColor, a: usize, b: usize) -> Option<i32> {
        let ca = *hand.get(a)?;
        let cb = *hand.get(b)?;
        if a == b {
            return None;
        }
        let a_magic = ca.magic_color() == Some(color);
        let b_magic = cb.magic_color() == Some(color);
        let a_partner = ca.partner_color() == Some(color) || ca.is_joker();
        let b_partner = cb.partner_color() == Some(color) || cb.is_joker();
        if (a_magic && b_partner) || (b_magic && a_partner) {
            Some(ca.rank.pip_value() + cb.rank.pip_value())
        } else {
            None
        }
    }

    /// Every legal pair of `color` currently in the wizard's hand: one
    /// literal 3–7 magic card plus any same-colour non-face card (A through
    /// 10) or a Joker (worth 3 pips). Face cards and two Jokers cannot pair.
    /// Results are sorted by pip sum, then hand index, so the first entry is
    /// also the lowest-pip choice.
    pub fn pair_infos_for(&self, pid: usize, color: PairColor) -> Vec<PairInfo> {
        let hand = &self.players[pid].hand;
        let mut out = Vec::new();
        for a in 0..hand.len() {
            for b in (a + 1)..hand.len() {
                if let Some(pip_sum) = Self::pair_pip_for(hand, color, a, b) {
                    out.push(PairInfo {
                        color,
                        indices: [a, b],
                        pip_sum,
                    });
                }
            }
        }
        out.sort_by_key(|p| (p.pip_sum, p.indices));
        out
    }

    /// Validate a specific two-card pair chosen by the player.
    pub fn pair_info_for_indices(
        &self,
        pid: usize,
        color: PairColor,
        indices: [usize; 2],
    ) -> Option<PairInfo> {
        if indices[0] == indices[1] {
            return None;
        }
        let (a, b) = if indices[0] < indices[1] {
            (indices[0], indices[1])
        } else {
            (indices[1], indices[0])
        };
        let hand = &self.players[pid].hand;
        let pip_sum = Self::pair_pip_for(hand, color, a, b)?;
        Some(PairInfo {
            color,
            indices: [a, b],
            pip_sum,
        })
    }

    /// Lowest-pip legal pair of `color` (used for availability checks and the
    /// UI's default preview; actual play always names its chosen pair).
    pub fn pair_info_for(&self, pid: usize, color: PairColor) -> Option<PairInfo> {
        self.pair_infos_for(pid, color).into_iter().next()
    }

    /// Colours in which this exact hand card can be spent as one of the two
    /// pair cards (magic card, same-colour partner, or Joker partner).
    pub fn pair_colors_with_card(&self, pid: usize, idx: usize) -> Vec<PairColor> {
        let mut out = Vec::new();
        for color in [PairColor::Black, PairColor::Red] {
            if self
                .pair_infos_for(pid, color)
                .iter()
                .any(|info| info.indices.contains(&idx))
            {
                out.push(color);
            }
        }
        out
    }

    pub fn pair_colors(&self, pid: usize) -> Vec<PairColor> {
        let mut out = Vec::new();
        for color in [PairColor::Black, PairColor::Red] {
            if self.pair_info_for(pid, color).is_some() {
                out.push(color);
            }
        }
        out
    }

    pub fn red_spell_available(&self, pid: usize, spell: RedSpell) -> bool {
        let p = &self.players[pid];
        match spell {
            RedSpell::FireShield => !p.fire_shield,
            RedSpell::MendingBubble => true,
            RedSpell::CourtWard => !p.court_ward,
        }
    }

    /// Availability for the specific pair the player has chosen.
    pub fn black_spell_available_for_pair(
        &self,
        pid: usize,
        spell: BlackSpell,
        pair: [usize; 2],
    ) -> bool {
        self.pair_info_for_indices(pid, PairColor::Black, pair).is_some()
            && self.black_spell_targets(pid, spell).len()
                >= self.black_spell_target_count(pid, spell)
    }

    pub fn red_spell_available_for_pair(
        &self,
        pid: usize,
        spell: RedSpell,
        pair: [usize; 2],
    ) -> bool {
        self.pair_info_for_indices(pid, PairColor::Red, pair).is_some()
            && self.red_spell_available(pid, spell)
    }

    pub fn joker_can_play(&self, _pid: usize, idx: usize) -> bool {
        self.players[_pid]
            .hand
            .get(idx)
            .map(|c| c.is_joker())
            .unwrap_or(false)
    }

    // ---- logging & low-level card movement --------------------------------

    fn push_log(&mut self, text: impl Into<String>, kind: LogKind) {
        self.push_log_fx(text, kind, Vec::new());
    }

    fn push_log_fx(
        &mut self,
        text: impl Into<String>,
        kind: LogKind,
        projectiles: Vec<CardProjectile>,
    ) {
        self.log.push(LogEntry {
            turn: self.turn_number,
            text: text.into(),
            kind,
            projectiles,
        });
        if self.log_snapshots.is_some() {
            // Move the capture buffer aside while cloning so the snapshot does
            // not contain the capture buffer (nor recursively clone it).
            let store = self.log_snapshots.take();
            let snap = self.clone();
            self.log_snapshots = store;
            if let Some(list) = self.log_snapshots.as_mut() {
                list.push(snap);
            }
        }
    }

    /// Start recording a presentation snapshot after each log entry.
    pub fn begin_log_capture(&mut self) {
        self.log_snapshots = Some(Vec::new());
    }

    /// Stop recording and return the snapshots (one per log entry since
    /// `begin_log_capture`). Snapshots never carry the capture buffer.
    pub fn take_log_capture(&mut self) -> Vec<Game> {
        self.log_snapshots.take().unwrap_or_default()
    }

    fn log(&mut self, text: impl Into<String>, kind: LogKind) {
        self.push_log(text, kind);
    }

    /// Log an entry that also fires projectile visuals at affected players.
    fn log_fx(
        &mut self,
        text: impl Into<String>,
        kind: LogKind,
        projectiles: Vec<CardProjectile>,
    ) {
        self.push_log_fx(text, kind, projectiles);
    }

    fn name_of(&self, pid: usize) -> String {
        self.players[pid].name.clone()
    }

    // ---- memory bookkeeping ------------------------------------------------

    fn mem_remove_card(&mut self, holder: usize, card: Card) {
        for mem in &mut self.ai_memory {
            if let Some(v) = mem.known.get_mut(&holder) {
                v.retain(|c| *c != card);
                if v.is_empty() {
                    mem.known.remove(&holder);
                }
            }
        }
        if holder != HUMAN {
            if let Some(v) = self.human_notes.get_mut(&holder) {
                v.retain(|c| *c != card);
                if v.is_empty() {
                    self.human_notes.remove(&holder);
                }
            }
        }
    }

    /// A card changed hands (or was revealed as held) publicly: every wizard
    /// now knows `holder` has it.
    fn mem_remember_held(&mut self, holder: usize, card: Card) {
        for (ai, mem) in self.ai_memory.iter_mut().enumerate() {
            if ai == holder {
                continue;
            }
            let v = mem.known.entry(holder).or_default();
            if !v.contains(&card) {
                v.push(card);
            }
        }
        if holder != HUMAN {
            let v = self.human_notes.entry(holder).or_default();
            if !v.contains(&card) {
                v.push(card);
            }
        }
    }

    /// Observers (everyone except `holder`) can no longer be certain which
    /// cards remain in `holder`'s hand.
    fn mem_forget_observers(&mut self, holder: usize) {
        for (ai, mem) in self.ai_memory.iter_mut().enumerate() {
            if ai != holder {
                mem.known.remove(&holder);
            }
        }
        if holder != HUMAN {
            self.human_notes.remove(&holder);
        }
    }

    /// Wizards other than `exempt` lose track of `holder`'s hand.
    fn mem_forget_except(&mut self, holder: usize, exempt: &[usize]) {
        for (ai, mem) in self.ai_memory.iter_mut().enumerate() {
            if ai != holder && !exempt.contains(&ai) {
                mem.known.remove(&holder);
            }
        }
        if holder != HUMAN && !exempt.contains(&HUMAN) {
            self.human_notes.remove(&holder);
        }
    }

    /// `knower` now knows exactly which cards `target` holds.
    fn mem_set_hand(&mut self, knower: usize, target: usize, cards: &[Card]) {
        if knower == target {
            return;
        }
        if knower == HUMAN {
            if target != HUMAN {
                if cards.is_empty() {
                    self.human_notes.remove(&target);
                } else {
                    self.human_notes.insert(target, cards.to_vec());
                }
            }
        } else if cards.is_empty() {
            self.ai_memory[knower].known.remove(&target);
        } else {
            self.ai_memory[knower].known.insert(target, cards.to_vec());
        }
    }

    /// `knower` learns that `target` holds `card`.
    fn mem_add_card(&mut self, knower: usize, target: usize, card: Card) {
        if knower == target {
            return;
        }
        if knower == HUMAN {
            if target != HUMAN {
                let v = self.human_notes.entry(target).or_default();
                if !v.contains(&card) {
                    v.push(card);
                }
            }
        } else {
            let v = self.ai_memory[knower].known.entry(target).or_default();
            if !v.contains(&card) {
                v.push(card);
            }
        }
    }

    /// `knower` learns `card` is no longer in `target`'s hand.
    fn mem_drop_card(&mut self, knower: usize, target: usize, card: Card) {
        if knower == HUMAN {
            if let Some(v) = self.human_notes.get_mut(&target) {
                v.retain(|c| *c != card);
                if v.is_empty() {
                    self.human_notes.remove(&target);
                }
            }
        } else if let Some(v) = self.ai_memory[knower].known.get_mut(&target) {
            v.retain(|c| *c != card);
            if v.is_empty() {
                self.ai_memory[knower].known.remove(&target);
            }
        }
    }

    // ---- deck, draws and Rising Stakes ---------------------------------------

    fn draw_from_deck(&mut self) -> Option<Card> {
        if self.deck.is_empty() {
            if self.discard.is_empty() {
                return None;
            }
            let mut v: Vec<Card> = self.discard.drain(..).collect();
            self.rng.shuffle(&mut v);
            self.deck = v.into();
            self.heat += 1;
            self.log(
                format!(
                    "The deck is reborn from the discard pile! RISING STAKES {} — all card damage is +{}.",
                    self.heat, self.heat
                ),
                LogKind::System,
            );
        }
        self.deck.pop_front()
    }

    /// Draw one card without logging the draw itself (heat is still logged).
    fn draw_silent(&mut self, pid: usize) -> Option<Card> {
        let card = self.draw_from_deck()?;
        self.players[pid].hand.push(card);
        Some(card)
    }

    fn draw_and_log(&mut self, pid: usize) -> Option<Card> {
        let card = self.draw_silent(pid)?;
        let name = self.name_of(pid);
        let n = self.deck.len();
        self.log(
            format!(
                "{} {} a card. ({} left in the deck.)",
                name,
                verb(pid, "draws", "draw"),
                n
            ),
            LogKind::Info,
        );
        Some(card)
    }

    /// Card damage dealt to rivals is raised by the Rising Stakes.
    pub fn card_damage(&self, base: i32) -> i32 {
        base + self.heat as i32
    }

    // ---- damage & elimination ----------------------------------------------

    /// Deal `amount` fire damage to `target`. Ward absorbs first. When the
    /// damage comes from a rival's card (`from = Some(rival)`), Fire Shield
    /// prevents it and turns the same amount on that rival. Reaching 0 HP
    /// eliminates the target. Returns the HP actually lost.
    fn apply_damage(&mut self, target: usize, amount: i32, source: &str, from: Option<usize>) -> i32 {
        if amount <= 0 || !self.players[target].alive {
            return 0;
        }
        let mut amount = amount;
        // Fire Shield checks the incoming damage before any Hex amplification:
        // a prevented hit is turned back for its printed amount and the hexed
        // defender never takes it.
        if let Some(rival) = from {
            if rival != target && self.players[target].fire_shield {
                self.players[target].fire_shield = false;
                let bonus = self.players[target].fire_shield_bonus;
                self.players[target].fire_shield_bonus = 0;
                let reflected = amount + bonus;
                let tname = self.name_of(target);
                let rname = self.name_of(rival);
                self.log_fx(
                    format!(
                        "Fire Shield flares around {}! {} is turned back on {}.",
                        tname, source, rname
                    ),
                    LogKind::Spell,
                    vec![CardProjectile::new(target, rival, ProjectileKind::Fire)],
                );
                if self.players[rival].alive {
                    self.apply_damage(rival, reflected, "Fire Shield", None);
                }
                return 0;
            }
        }
        // King's Hex: every damage event against the hexed wizard is +1,
        // whether from a rival's card, their own card or a reflection.
        if self.hex.map(|h| h.target == target).unwrap_or(false) {
            amount += HEX_BONUS;
        }
        let name = self.name_of(target);
        let (absorbed, through, hp, max_hp, ward) = {
            let p = &mut self.players[target];
            let absorbed = p.ward.min(amount);
            p.ward -= absorbed;
            let through = amount - absorbed;
            p.hp = (p.hp - through).max(0);
            (absorbed, through, p.hp, p.max_hp, p.ward)
        };
        let ward_word = if target == HUMAN { "Your" } else { "Ward" };
        let _ = ward_word;
        if through <= 0 {
            if target == HUMAN {
                self.log(
                    format!(
                        "Your Ward absorbs {} damage from {}. ({} Ward left)",
                        absorbed, source, ward
                    ),
                    LogKind::Info,
                );
            } else {
                self.log(
                    format!(
                        "{}'s Ward absorbs {} damage from {}. ({} Ward left)",
                        name, absorbed, source, ward
                    ),
                    LogKind::Info,
                );
            }
        } else if absorbed > 0 {
            if target == HUMAN {
                self.log(
                    format!(
                        "Your Ward absorbs {}; you take {} fire damage from {}. ({}/{} HP, {} Ward left)",
                        absorbed, through, source, hp, max_hp, ward
                    ),
                    LogKind::Damage,
                );
            } else {
                self.log(
                    format!(
                        "{}'s Ward absorbs {}; {} takes {} fire damage from {}. ({}/{} HP, {} Ward left)",
                        name, absorbed, name, through, source, hp, max_hp, ward
                    ),
                    LogKind::Damage,
                );
            }
        } else {
            self.log(
                format!(
                    "{} {} {} fire damage from {}. ({}/{} HP)",
                    name,
                    verb(target, "takes", "take"),
                    through,
                    source,
                    hp,
                    max_hp
                ),
                LogKind::Damage,
            );
        }
        if hp == 0 {
            self.eliminate(
                target,
                format!("{} reduced them to 0 HP", source),
                None,
            );
        }
        through
    }

    fn apply_card_damage(&mut self, target: usize, base: i32, source: &str, from: usize) {
        let amount = self.card_damage(base);
        self.apply_damage(target, amount, source, Some(from));
    }

    /// Core elimination routine. Any cards left in hand go to the discard pile.
    fn eliminate(&mut self, pid: usize, reason: impl Into<String>, final_override: Option<Card>) {
        if !self.players[pid].alive {
            return;
        }
        let name = self.name_of(pid);
        let reason = reason.into();
        {
            let p = &mut self.players[pid];
            p.alive = false;
            p.ward = 0;
            p.fire_shield = false;
            p.fire_shield_bonus = 0;
            p.court_ward = false;
            p.stoked_this_turn = false;
            p.eliminated_reason = Some(reason.clone());
            if p.final_card.is_none() {
                p.final_card = final_override.or_else(|| p.hand.first().copied());
            }
            p.final_hp = p.hp.max(0);
        }
        if self
            .hex
            .map(|h| h.caster == pid || h.target == pid)
            .unwrap_or(false)
        {
            self.hex = None;
        }
        let cards: Vec<Card> = self.players[pid].hand.drain(..).collect();
        for card in &cards {
            self.mem_remove_card(pid, *card);
        }
        self.discard.extend(cards);
        self.mem_forget_observers(pid);
        self.log(
            format!(
                "{} {} out of the ritual: {}.",
                name,
                verb(pid, "is", "are"),
                reason
            ),
            LogKind::Elimination,
        );
    }

    // ---- turn flow ---------------------------------------------------------

    fn begin_turn(&mut self, pid: usize) {
        self.current = pid;
        self.turn_number += 1;
        self.turn_serial += 1;
        self.queue.clear();
        self.awaiting = None;
        if self.phase == Phase::GameOver {
            return;
        }
        self.phase = if pid == HUMAN {
            Phase::HumanTurn
        } else {
            Phase::AiTurn
        };
        // Stoke is once per turn, and the free Stoke refreshes when the
        // wizard's turn begins.
        self.players[pid].stoked_this_turn = false;
        // Statuses keyed to "until your next turn" expire now.
        if self.players[pid].court_ward {
            self.players[pid].court_ward = false;
            let name = self.name_of(pid);
            if pid == HUMAN {
                self.log("Your Court Ward fades.", LogKind::Info);
            } else {
                self.log(format!("{}'s Court Ward fades.", name), LogKind::Info);
            }
        }
        if self.players[pid].fire_shield {
            self.players[pid].fire_shield = false;
            self.players[pid].fire_shield_bonus = 0;
            let name = self.name_of(pid);
            if pid == HUMAN {
                self.log("Your Fire Shield fades.", LogKind::Info);
            } else {
                self.log(format!("{}'s Fire Shield fades.", name), LogKind::Info);
            }
        }
        self.draw_and_log(pid);
    }

    fn finish_action(&mut self) {
        if self.phase == Phase::GameOver {
            return;
        }
        if self.alive_count() == 0 {
            self.end_game(EndReason::EveryoneFell);
            return;
        }
        if self.alive_count() == 1 {
            self.end_game(EndReason::SoleSurvivor);
            return;
        }
        // King's Hex lasts through the caster's next turn, then fades when
        // that turn finishes (not on the turn it was cast).
        let actor = self.current;
        if let Some(h) = self.hex {
            if h.caster == actor && self.turn_number > h.cast_turn {
                self.hex = None;
                if actor == HUMAN {
                    self.log("Your King's Hex fades.", LogKind::Info);
                } else {
                    let name = self.name_of(actor);
                    self.log(format!("{}'s King's Hex fades.", name), LogKind::Info);
                }
            }
        }
        // Empty-hand safety net: a wizard who spent their last card draws one.
        if self.players[actor].alive && self.players[actor].hand.is_empty() {
            if self.draw_silent(actor).is_some() {
                let name = self.name_of(actor);
                self.log(
                    format!(
                        "{} {} an empty hand and {} a fresh card.",
                        name,
                        verb(actor, "has", "have"),
                        verb(actor, "draws", "draw")
                    ),
                    LogKind::Info,
                );
            }
        }
        let n = self.players.len();
        let mut next = (self.current + 1) % n;
        while !self.players[next].alive {
            next = (next + 1) % n;
        }
        self.begin_turn(next);
    }

    fn end_game(&mut self, reason: EndReason) {
        self.queue.clear();
        self.awaiting = None;
        self.hex = None;
        self.end_reason = Some(reason);
        self.phase = Phase::GameOver;

        let alive: Vec<usize> = (0..self.players.len())
            .filter(|&i| self.players[i].alive)
            .collect();
        let winners: Vec<usize> = match reason {
            EndReason::EveryoneFell => Vec::new(),
            EndReason::SoleSurvivor => alive.clone(),
        };
        self.winners = winners.clone();

        for i in 0..self.players.len() {
            if alive.contains(&i) {
                self.players[i].final_card = self.players[i].hand.first().copied();
                self.players[i].final_hp = self.players[i].hp.max(0);
            }
        }

        self.log(
            format!("The ritual ends: {}.", reason.headline()),
            LogKind::System,
        );

        if self.winners.is_empty() {
            self.log(
                "The darkness takes everyone. No wizard wins this ritual.",
                LogKind::System,
            );
        } else {
            let names: Vec<String> = self
                .winners
                .iter()
                .map(|&i| {
                    format!(
                        "{} ({}/{} HP)",
                        self.players[i].name,
                        self.players[i].hp.max(0),
                        self.players[i].max_hp
                    )
                })
                .collect();
            if self.winners.len() == 1 {
                let w = self.winners[0];
                self.log(
                    format!(
                        "{} {} the ritual!",
                        names[0],
                        verb(w, "wins", "win")
                    ),
                    LogKind::Good,
                );
            } else {
                self.log(
                    format!(
                        "A tie at the top — {} share the win. Ties count as victories.",
                        names.join(" and ")
                    ),
                    LogKind::Good,
                );
            }
        }
    }

    // ---- action queue -------------------------------------------------------

    fn drive(&mut self) {
        if self.phase == Phase::GameOver {
            return;
        }
        loop {
            if self.awaiting.is_some() {
                self.phase = Phase::Resolving;
                return;
            }
            let Some(step) = self.queue.pop_front() else {
                self.finish_action();
                return;
            };
            self.exec_step(step);
            if self.phase == Phase::GameOver {
                return;
            }
            if self.awaiting.is_some() {
                self.phase = Phase::Resolving;
                return;
            }
        }
    }

    fn exec_step(&mut self, step: Step) {
        match step {
            Step::Fireball { caster, target } => {
                if !self.players[target].alive {
                    return;
                }
                self.apply_card_damage(target, FIREBALL_DAMAGE, "the Fireball", caster);
            }
            Step::CursedFireballBlast { caster, target, base } => {
                if !self.players[target].alive {
                    return;
                }
                self.apply_card_damage(target, base, "Cursed Fireball", caster);
            }
            Step::WaveHit { caster, target } => {
                if !self.players[target].alive {
                    return;
                }
                let rivals_left = self.other_alive(caster).len();
                let base = if rivals_left == 1 {
                    WAVE_LAST_DAMAGE
                } else {
                    WAVE_DAMAGE
                };
                self.apply_card_damage(target, base, "the Ninth Wave", caster);
            }
            Step::LesserEvil { caster, target } => self.resolve_lesser_evil(caster, target),
            Step::Duel { caster, target } => self.resolve_duel_step(caster, target),
            Step::JackHit {
                caster,
                target,
                guess,
            } => self.resolve_jack(caster, target, guess),
            Step::Peek { viewer, target } => self.resolve_peek(viewer, target),
            Step::KingGift { caster, target } => self.resolve_king_step(caster, target),
            Step::Plunder { caster, target } => self.resolve_plunder_step(caster, target),
            Step::Shakedown { caster, target } => self.resolve_shakedown(caster, target),
            Step::Command { caster, target } => self.resolve_command(caster, target),
            Step::Ransom { caster, target } => self.resolve_ransom_step(caster, target),
            Step::Standard { caster } => self.resolve_standard(caster),
            Step::BottomDraw { caster } => {
                if !self.players[caster].alive {
                    return;
                }
                let mut drawn = 0;
                for _ in 0..2 {
                    if self.draw_silent(caster).is_some() {
                        drawn += 1;
                    }
                }
                let name = self.name_of(caster);
                self.log_fx(
                    format!(
                        "{} {} {} card{} from the deck with Reclaim.",
                        name,
                        verb(caster, "reclaims", "reclaim"),
                        drawn,
                        if drawn == 1 { "" } else { "s" }
                    ),
                    LogKind::Spell,
                    vec![CardProjectile::self_cast(caster, ProjectileKind::Draw)],
                );
                if !self.players[caster].hand.is_empty() {
                    self.queue.push_front(Step::BottomChoice { caster, count: 1 });
                }
            }
            Step::BottomChoice { caster, count } => {
                if !self.players[caster].alive {
                    return;
                }
                let count = count.min(self.players[caster].hand.len());
                if count == 0 {
                    return;
                }
                if caster == HUMAN {
                    self.awaiting = Some(Await::Bottom { count });
                } else {
                    let picks = self.ai_choose_bottom(caster, count);
                    self.apply_bottom(caster, &picks);
                }
            }
            Step::SelfDamage {
                caster,
                amount,
                label,
            } => {
                self.apply_damage(caster, amount, &label, None);
            }
        }
    }

    // ---- individual effect resolutions -------------------------------------

    fn resolve_lesser_evil(&mut self, caster: usize, target: usize) {
        if !self.players[target].alive || self.players[target].hand.is_empty() {
            return;
        }
        // Highest strength card in the target's hand (first on a Joker tie).
        let mut best_idx = 0;
        let mut best_strength = -1;
        for (i, c) in self.players[target].hand.iter().enumerate() {
            let s = c.strength();
            if s > best_strength {
                best_strength = s;
                best_idx = i;
            }
        }
        let card = self.players[target].hand.remove(best_idx);
        self.discard.push(card);
        self.mem_remove_card(target, card);
        let tname = self.name_of(target);
        self.log(
            format!(
                "{} {} up {} to Lesser Evil!",
                tname,
                verb(target, "gives", "give"),
                card.name()
            ),
            LogKind::Spell,
        );
        if card.is_cursed_queen() {
            self.players[target].final_card = Some(card);
            self.eliminate(
                target,
                "Cursed Queen was forced out by Lesser Evil",
                Some(card),
            );
            return;
        }
        self.apply_card_damage(target, LESSER_EVIL_DAMAGE, "Lesser Evil", caster);
    }

    fn resolve_duel_step(&mut self, caster: usize, target: usize) {
        if !self.players[caster].alive || !self.players[target].alive {
            return;
        }
        if self.players[caster].hand.is_empty() || self.players[target].hand.is_empty() {
            return;
        }
        if caster == HUMAN || target == HUMAN {
            let human_is_caster = caster == HUMAN;
            let opponent = if human_is_caster { target } else { caster };
            let wi = self.ai_choose_wager(opponent, HUMAN);
            let Some(&cpu_wager) = self.players[opponent].hand.get(wi) else {
                return;
            };
            self.awaiting = Some(Await::Wager {
                opponent,
                cpu_wager,
                human_is_caster,
            });
        } else {
            let ci = self.ai_choose_wager(caster, target);
            let ti = self.ai_choose_wager(target, caster);
            let (Some(&cw), Some(&tw)) = (
                self.players[caster].hand.get(ci),
                self.players[target].hand.get(ti),
            ) else {
                return;
            };
            self.resolve_duel(caster, target, cw, tw);
        }
    }

    pub fn resolve_duel(&mut self, caster: usize, target: usize, caster_wager: Card, target_wager: Card) {
        if !self.players[caster].alive || !self.players[target].alive {
            return;
        }
        if !self.players[caster].hand.contains(&caster_wager)
            || !self.players[target].hand.contains(&target_wager)
        {
            return;
        }
        let (nc, nt) = (self.name_of(caster), self.name_of(target));
        self.log(
            format!(
                "{} {} {}; {} {} {}.",
                nc,
                verb(caster, "wagers", "wager"),
                caster_wager.name(),
                nt,
                verb(target, "wagers", "wager"),
                target_wager.name()
            ),
            LogKind::Spell,
        );
        // Both wagers are revealed publicly.
        self.mem_remember_held(caster, caster_wager);
        self.mem_remember_held(target, target_wager);

        let sc = caster_wager.strength();
        let st = target_wager.strength();
        if sc == st {
            self.log(
                format!(
                    "{} and {} tie the duel — both keep their wagers.",
                    nc, nt
                ),
                LogKind::Info,
            );
            return;
        }
        let (winner, winner_card, loser, loser_card, wname, lname) = if sc > st {
            (caster, caster_wager, target, target_wager, nc, nt)
        } else {
            (target, target_wager, caster, caster_wager, nt, nc)
        };
        // The loser's wager leaves their hand face-up.
        if let Some(pos) = self.players[loser].hand.iter().position(|c| *c == loser_card) {
            self.players[loser].hand.remove(pos);
        }
        self.discard.push(loser_card);
        self.mem_remove_card(loser, loser_card);
        // The winner keeps their wager; make sure nobody thinks it left.
        self.mem_remember_held(winner, winner_card);
        self.log_fx(
            format!(
                "{} {} the duel! {} {} {}.",
                wname,
                verb(winner, "wins", "win"),
                lname,
                verb(loser, "discards", "discard"),
                loser_card.name()
            ),
            LogKind::Spell,
            vec![CardProjectile::new(winner, loser, ProjectileKind::Duel)],
        );
        self.apply_card_damage(loser, DUEL_DAMAGE, "the duel", winner);
    }

    fn resolve_jack(&mut self, caster: usize, target: usize, guess: Guess) {
        if !self.players[caster].alive || !self.players[target].alive {
            return;
        }
        let (nc, nt) = (self.name_of(caster), self.name_of(target));
        let hit = self.players[target]
            .hand
            .iter()
            .position(|c| guess.matches(*c));
        match hit {
            Some(idx) => {
                let card = self.players[target].hand.remove(idx);
                self.discard.push(card);
                self.mem_remove_card(target, card);
                if card.is_cursed_queen() {
                    self.log_fx(
                        format!(
                            "{} {} right! {} {} Cursed Queen — the Queen's curse claims them!",
                            nc,
                            verb(caster, "guessed", "guessed"),
                            nt,
                            verb(target, "discards", "discard")
                        ),
                        LogKind::Elimination,
                        vec![CardProjectile::new(caster, target, ProjectileKind::Shadow)],
                    );
                    self.players[target].final_card = Some(card);
                    self.eliminate(
                        target,
                        "Cursed Queen was forced out by Jack's Guess",
                        Some(card),
                    );
                } else {
                    self.log_fx(
                        format!(
                            "{} {} right! {} {} {}.",
                            nc,
                            verb(caster, "guessed", "guessed"),
                            nt,
                            verb(target, "discards", "discard"),
                            card.name()
                        ),
                        LogKind::Spell,
                        vec![CardProjectile::new(caster, target, ProjectileKind::Fire)],
                    );
                    self.apply_card_damage(target, JACK_HIT_DAMAGE, "Jack's Guess", caster);
                }
            }
            None => {
                self.log(
                    format!(
                        "{} {} wrong! {} {} no {}.",
                        nc,
                        verb(caster, "guessed", "guessed"),
                        nt,
                        verb(target, "holds", "hold"),
                        guess.label()
                    ),
                    LogKind::Spell,
                );
            }
        }
    }

    fn resolve_peek(&mut self, viewer: usize, target: usize) {
        if !self.players[viewer].alive || !self.players[target].alive {
            return;
        }
        let cards = self.players[target].hand.clone();
        if cards.is_empty() {
            return;
        }
        let vname = self.name_of(viewer);
        let tname = self.name_of(target);
        if viewer == HUMAN {
            self.mem_set_hand(HUMAN, target, &cards);
            let list: Vec<String> = cards.iter().map(|c| c.name()).collect();
            self.log(
                format!(
                    "You study {}'s hand: {}.",
                    tname,
                    list.join(", ")
                ),
                LogKind::Info,
            );
            self.awaiting = Some(Await::Reveal {
                title: "QUEEN'S GAZE".to_string(),
                subtitle: format!(
                    "You peer into {}'s hand — every card is revealed to you alone.",
                    tname
                ),
                cards,
                footer: "Memorised as SEEN on their panel. Only you see these cards."
                    .to_string(),
            });
        } else {
            self.mem_set_hand(viewer, target, &cards);
            let line = if target == HUMAN {
                format!("{} secretly studies your hand.", vname)
            } else {
                format!("{} secretly studies {}'s hand.", vname, tname)
            };
            self.log(line, LogKind::Info);
        }
    }

    fn resolve_king_step(&mut self, caster: usize, target: usize) {
        if !self.players[caster].alive || !self.players[target].alive {
            return;
        }
        if self.players[caster].hand.is_empty() || self.players[target].hand.is_empty() {
            return;
        }
        if caster == HUMAN || target == HUMAN {
            let human_is_caster = caster == HUMAN;
            let opponent = if human_is_caster { target } else { caster };
            let gi = self.ai_choose_gift(opponent, HUMAN);
            let Some(&cpu_gift) = self.players[opponent].hand.get(gi) else {
                return;
            };
            self.awaiting = Some(Await::KingGift {
                opponent,
                cpu_gift,
                human_is_caster,
            });
        } else {
            let ci = self.ai_choose_gift(caster, target);
            let ti = self.ai_choose_gift(target, caster);
            let (Some(&cg), Some(&tg)) = (
                self.players[caster].hand.get(ci),
                self.players[target].hand.get(ti),
            ) else {
                return;
            };
            self.resolve_king_gift(caster, target, cg, tg);
        }
    }

    pub fn resolve_king_gift(&mut self, caster: usize, target: usize, caster_gift: Card, target_gift: Card) {
        if !self.players[caster].alive || !self.players[target].alive {
            return;
        }
        let Some(ci) = self.players[caster].hand.iter().position(|c| *c == caster_gift) else {
            return;
        };
        let Some(ti) = self.players[target].hand.iter().position(|c| *c == target_gift) else {
            return;
        };
        self.players[caster].hand.remove(ci);
        self.players[target].hand.remove(ti);
        self.players[caster].hand.push(target_gift);
        self.players[target].hand.push(caster_gift);

        let (nc, nt) = (self.name_of(caster), self.name_of(target));
        let swap = vec![
            CardProjectile::new(caster, target, ProjectileKind::Arcane),
            CardProjectile::new(target, caster, ProjectileKind::Arcane),
        ];
        if caster == HUMAN {
            self.log_fx(
                format!(
                    "You give {} to {}; {} gives you {} in the King's Gift.",
                    caster_gift.name(),
                    nt,
                    nt,
                    target_gift.name()
                ),
                LogKind::Spell,
                swap,
            );
        } else if target == HUMAN {
            self.log_fx(
                format!(
                    "{} gives you {}; you give {} in the King's Gift.",
                    nc,
                    target_gift.name(),
                    caster_gift.name()
                ),
                LogKind::Spell,
                swap,
            );
        } else {
            self.log_fx(
                format!(
                    "{} and {} exchange cards in secret under a King's Gift.",
                    nc, nt
                ),
                LogKind::Spell,
                swap,
            );
        }

        // Participants know exactly what moved; observers lose track of both.
        // Caster now holds target_gift; target now holds caster_gift.
        // (mem_add_card / mem_drop_card update AI memories and, when the
        // human is a participant, the human's SEEN notes.)
        self.mem_drop_card(caster, target, target_gift);
        self.mem_add_card(caster, target, caster_gift);
        self.mem_drop_card(target, caster, caster_gift);
        self.mem_add_card(target, caster, target_gift);
        for ai in 0..4 {
            if ai != caster && ai != target {
                self.ai_memory[ai].known.remove(&caster);
                self.ai_memory[ai].known.remove(&target);
            }
        }
        if HUMAN != caster && HUMAN != target {
            self.human_notes.remove(&caster);
            self.human_notes.remove(&target);
        }
    }

    fn resolve_plunder_step(&mut self, caster: usize, target: usize) {
        if !self.players[caster].alive || !self.players[target].alive {
            return;
        }
        if self.players[target].hand.is_empty() {
            return;
        }
        if caster == HUMAN {
            let cards = self.players[target].hand.clone();
            self.awaiting = Some(Await::Steal {
                target,
                cards,
                replacement: false,
            });
        } else {
            let idx = self.ai_choose_steal(caster, target);
            let card = self
                .players[target]
                .hand
                .get(idx)
                .copied()
                .unwrap_or(self.players[target].hand[0]);
            self.resolve_plunder(caster, target, card);
        }
    }

    // ---- unique court effects -------------------------------------------------

    /// Jack of Clubs · Jack's Shakedown: the target discards their lowest
    /// card and takes 1 fire damage (a discarded Cursed Queen claims them).
    fn resolve_shakedown(&mut self, caster: usize, target: usize) {
        if !self.players[target].alive {
            return;
        }
        let Some(card) = lowest_card_in(&self.players[target].hand) else {
            self.apply_card_damage(target, SHAKEDOWN_DAMAGE, "Jack's Shakedown", caster);
            return;
        };
        if let Some(idx) = self.players[target].hand.iter().position(|c| *c == card) {
            self.players[target].hand.remove(idx);
        }
        self.discard.push(card);
        self.mem_remove_card(target, card);
        let tname = self.name_of(target);
        self.log(
            format!(
                "{} {} up {} to Jack's Shakedown!",
                tname,
                verb(target, "gives", "give"),
                card.name()
            ),
            LogKind::Spell,
        );
        if card.is_cursed_queen() {
            self.players[target].final_card = Some(card);
            self.eliminate(
                target,
                "Cursed Queen was forced out by Jack's Shakedown",
                Some(card),
            );
            return;
        }
        self.apply_card_damage(target, SHAKEDOWN_DAMAGE, "Jack's Shakedown", caster);
    }

    /// Queen of Clubs · Queen's Command: the target chooses between discarding
    /// their highest card and taking 2 fire damage. Humans choose in a modal;
    /// CPU targets decide with `ai_choose_command_take_damage`.
    fn resolve_command(&mut self, caster: usize, target: usize) {
        if !self.players[target].alive {
            return;
        }
        let damage = self.card_damage(COMMAND_DAMAGE);
        let highest = highest_card_in(&self.players[target].hand);
        let Some(highest) = highest else {
            let tname = self.name_of(target);
            self.log(
                format!(
                    "{} {} no card to yield to Queen's Command and takes the blow!",
                    tname,
                    verb(target, "has", "have")
                ),
                LogKind::Spell,
            );
            self.apply_damage(target, damage, "Queen's Command", Some(caster));
            return;
        };
        if target == HUMAN {
            self.awaiting = Some(Await::Command {
                caster,
                highest,
                damage,
            });
            return;
        }
        if self.ai_choose_command_take_damage(target, caster, damage) {
            let tname = self.name_of(target);
            self.log(
                format!(
                    "{} {} Queen's Command and takes the blow!",
                    tname,
                    verb(target, "defies", "defy")
                ),
                LogKind::Spell,
            );
            self.apply_damage(target, damage, "Queen's Command", Some(caster));
        } else {
            self.discard_to_command(target, highest);
        }
    }

    /// The command target yields their highest card instead of taking damage.
    fn discard_to_command(&mut self, target: usize, card: Card) {
        if let Some(idx) = self.players[target].hand.iter().position(|c| *c == card) {
            self.players[target].hand.remove(idx);
            self.discard.push(card);
            self.mem_remove_card(target, card);
        }
        let tname = self.name_of(target);
        self.log(
            format!(
                "{} {} {} to Queen's Command!",
                tname,
                verb(target, "yields", "yield"),
                card.name()
            ),
            LogKind::Spell,
        );
        if card.is_cursed_queen() {
            self.players[target].final_card = Some(card);
            self.eliminate(
                target,
                "Cursed Queen was forced out by Queen's Command",
                Some(card),
            );
        }
    }

    /// Human answer to an AI's Queen's Command: yield the highest card.
    pub fn submit_command_discard(&mut self) {
        let Some(Await::Command { highest, .. }) = self.awaiting.clone() else {
            return;
        };
        self.awaiting = None;
        self.discard_to_command(HUMAN, highest);
        self.drive();
    }

    /// Human answer to an AI's Queen's Command: refuse and take the damage.
    pub fn submit_command_take_damage(&mut self) {
        let Some(Await::Command { caster, damage, .. }) = self.awaiting.clone() else {
            return;
        };
        self.awaiting = None;
        self.log("You defy Queen's Command and take the blow!", LogKind::Spell);
        self.apply_damage(HUMAN, damage, "Queen's Command", Some(caster));
        self.drive();
    }

    /// King of Diamonds · King's Ransom: if the caster is human, pause for a
    /// steal choice; otherwise the AI picks the best card and resolves at once.
    fn resolve_ransom_step(&mut self, caster: usize, target: usize) {
        if !self.players[caster].alive || !self.players[target].alive {
            return;
        }
        if self.players[target].hand.is_empty() {
            return;
        }
        if caster == HUMAN {
            let cards = self.players[target].hand.clone();
            self.awaiting = Some(Await::Steal {
                target,
                cards,
                replacement: true,
            });
        } else {
            let idx = self.ai_choose_steal(caster, target);
            let card = self
                .players[target]
                .hand
                .get(idx)
                .copied()
                .unwrap_or(self.players[target].hand[0]);
            self.resolve_ransom(caster, target, card);
        }
    }

    /// Take `card` from `target`'s hand into `caster`'s hand (open to the
    /// caster), then `target` draws a replacement from the deck.
    pub fn resolve_ransom(&mut self, caster: usize, target: usize, card: Card) {
        if !self.players[caster].alive || !self.players[target].alive {
            return;
        }
        let Some(idx) = self.players[target].hand.iter().position(|c| *c == card) else {
            return;
        };
        let seen_hand = self.players[target].hand.clone();
        self.players[target].hand.remove(idx);
        self.players[caster].hand.push(card);

        // The caster sees the hand they picked from; the victim knows what
        // left. Observers lose track of the victim's hand before the new draw.
        self.mem_set_hand(caster, target, &seen_hand[..]);
        self.mem_drop_card(caster, target, card);
        self.mem_add_card(target, caster, card);
        for ai in 0..4 {
            if ai != caster && ai != target {
                self.ai_memory[ai].known.remove(&target);
            }
        }
        if HUMAN != caster && HUMAN != target {
            self.human_notes.remove(&target);
        }

        // The victim draws a replacement from the deck (which may rebuild from
        // the discard pile and raise Rising Stakes).
        let replacement = self.draw_silent(target);

        let (nc, nt) = (self.name_of(caster), self.name_of(target));
        let projectiles = vec![
            CardProjectile::new(target, caster, ProjectileKind::Arcane),
            CardProjectile::self_cast(target, ProjectileKind::Draw),
        ];
        let log_line = if caster == HUMAN {
            if replacement.is_some() {
                format!(
                    "You take {} from {}'s hand under King's Ransom! {} {} a replacement.",
                    card.name(),
                    nt,
                    nt,
                    verb(target, "draws", "draw")
                )
            } else {
                format!(
                    "You take {} from {}'s hand under King's Ransom. No replacement remains.",
                    card.name(),
                    nt
                )
            }
        } else if target == HUMAN {
            if replacement.is_some() {
                format!(
                    "{} takes {} from your hand under King's Ransom! You {} a replacement.",
                    nc,
                    card.name(),
                    verb(HUMAN, "draws", "draw")
                )
            } else {
                format!(
                    "{} takes {} from your hand under King's Ransom. No replacement remains.",
                    nc,
                    card.name()
                )
            }
        } else if replacement.is_some() {
            format!(
                "{} takes a card from {}'s hand under King's Ransom. {} {} a replacement.",
                nc,
                nt,
                nt,
                verb(target, "draws", "draw")
            )
        } else {
            format!(
                "{} takes a card from {}'s hand under King's Ransom. No replacement remains.",
                nc, nt
            )
        };
        self.log_fx(log_line, LogKind::Spell, projectiles);
    }

    /// King of Clubs · King's Standard: 1 fire damage to every rival; gain 1
    /// Ward for each rival actually struck (Fire Shield turns a hit back and
    /// denies its Ward). The Standard still resolves if the caster falls to a
    /// reflected hit, but a fallen caster gains no further Ward.
    fn resolve_standard(&mut self, caster: usize) {
        let targets = self.other_alive(caster);
        let mut gained = 0;
        for t in targets {
            if !self.players[t].alive {
                continue;
            }
            let shielded = self.players[t].fire_shield;
            self.apply_card_damage(t, STANDARD_DAMAGE, "King's Standard", caster);
            if !shielded && self.players[caster].alive {
                self.players[caster].ward += STANDARD_WARD;
                gained += 1;
            }
        }
        if gained > 0 && self.players[caster].alive {
            let name = self.name_of(caster);
            let ward = self.players[caster].ward;
            self.log_fx(
                format!(
                    "{} {} {} Ward from the King's Standard. ({} Ward)",
                    name,
                    verb(caster, "gains", "gain"),
                    gained,
                    ward
                ),
                LogKind::Spell,
                vec![CardProjectile::self_cast(caster, ProjectileKind::Ward)],
            );
        }
    }

    pub fn resolve_plunder(&mut self, caster: usize, target: usize, card: Card) {
        if !self.players[caster].alive || !self.players[target].alive {
            return;
        }
        let Some(idx) = self.players[target].hand.iter().position(|c| *c == card) else {
            return;
        };
        // Everyone present during the theft: the thief sees the full hand.
        let seen_hand = self.players[target].hand.clone();
        self.players[target].hand.remove(idx);
        self.players[caster].hand.push(card);

        let (nc, nt) = (self.name_of(caster), self.name_of(target));
        if caster == HUMAN {
            self.log(
                format!("You plunder {} from {}'s hand!", card.name(), nt),
                LogKind::Spell,
            );
        } else if target == HUMAN {
            self.log(
                format!("{} plunders {} from your hand!", nc, card.name()),
                LogKind::Spell,
            );
        } else {
            self.log(
                format!(
                    "{} plunders a card from {}'s hand in secret.",
                    nc, nt
                ),
                LogKind::Spell,
            );
        }
        // Thief now knows the victim's remaining hand exactly.
        self.mem_set_hand(caster, target, &seen_hand[..]);
        self.mem_drop_card(caster, target, card);
        // Victim knows the thief took that card.
        self.mem_add_card(target, caster, card);
        // Observers only know the victim's hand changed.
        for ai in 0..4 {
            if ai != caster && ai != target {
                self.ai_memory[ai].known.remove(&target);
            }
        }
        if HUMAN != caster && HUMAN != target {
            self.human_notes.remove(&target);
        }
    }

    fn apply_bottom(&mut self, pid: usize, indices: &[usize]) {
        let mut idxs: Vec<usize> = indices.to_vec();
        idxs.sort_unstable();
        idxs.dedup();
        idxs.retain(|&i| i < self.players[pid].hand.len());
        if idxs.is_empty() {
            return;
        }
        idxs.sort_unstable_by(|a, b| b.cmp(a));
        let mut returned_cards = Vec::new();
        for idx in idxs {
            let card = self.players[pid].hand.remove(idx);
            returned_cards.push(card);
        }
        // Bottoming is hidden from other wizards; Cursed Queen is safe there.
        let mut names = Vec::new();
        for card in returned_cards {
            self.mem_remove_card(pid, card);
            names.push(card.name());
            self.deck.push_back(card);
        }
        self.mem_forget_observers(pid);
        if !names.is_empty() {
            let name = self.name_of(pid);
            self.log(
                format!(
                    "{} {} {} on the bottom of the deck.",
                    name,
                    verb(pid, "places", "place"),
                    names.join(" and ")
                ),
                LogKind::Spell,
            );
        }
    }

    // ---- public player actions (human UI & AI both use these) --------------

    fn can_act(&self) -> bool {
        self.phase != Phase::GameOver && self.awaiting.is_none()
    }

    fn take_hand_card(&mut self, pid: usize, idx: usize) -> Option<Card> {
        if idx >= self.players[pid].hand.len() {
            return None;
        }
        let card = self.players[pid].hand.remove(idx);
        self.discard.push(card);
        self.mem_remove_card(pid, card);
        Some(card)
    }

    /// Play a literal 3–7 alone: discard it and draw a replacement. Stoking
    /// is a free action usable once per turn — the turn does not pass, so
    /// the wizard may take their normal play afterwards.
    pub fn play_stoke(&mut self, pid: usize, idx: usize) {
        if !self.can_act() || !self.players[pid].alive || self.players[pid].stoked_this_turn {
            return;
        }
        let Some(&card) = self.players[pid].hand.get(idx) else {
            return;
        };
        if !card.is_low_magic() {
            return;
        }
        self.take_hand_card(pid, idx);
        self.players[pid].stoked_this_turn = true;
        self.draw_silent(pid);
        let name = self.name_of(pid);
        let n = self.deck.len();
        self.log_fx(
            format!(
                "{} {} the flames with {} and {} a replacement. ({} left in the deck.)",
                name,
                verb(pid, "stokes", "stoke"),
                card.name(),
                verb(pid, "draws", "draw"),
                n
            ),
            LogKind::Info,
            vec![CardProjectile::self_cast(pid, ProjectileKind::Draw)],
        );
        // Free action: do NOT call drive()/finish_action() here.
    }

    pub fn play_eight(&mut self, pid: usize, idx: usize) {
        if !self.can_act() || !self.players[pid].alive {
            return;
        }
        let Some(&card) = self.players[pid].hand.get(idx) else {
            return;
        };
        if card.rank != Rank::Eight {
            return;
        }
        self.take_hand_card(pid, idx);
        let name = self.name_of(pid);
        self.players[pid].ward += WARD_GAIN;
        let ward = self.players[pid].ward;
        self.log_fx(
            format!(
                "{} {} {} and {} an Octet Ward. (+{} Ward → {} Ward)",
                name,
                verb(pid, "plays", "play"),
                card.name(),
                verb(pid, "raises", "raise"),
                WARD_GAIN,
                ward
            ),
            LogKind::Spell,
            vec![CardProjectile::self_cast(pid, ProjectileKind::Ward)],
        );
        self.drive();
    }

    pub fn play_nine(&mut self, pid: usize, idx: usize) {
        if !self.can_act() || !self.players[pid].alive {
            return;
        }
        let Some(&card) = self.players[pid].hand.get(idx) else {
            return;
        };
        if card.rank != Rank::Nine {
            return;
        }
        self.take_hand_card(pid, idx);
        let name = self.name_of(pid);
        let targets = self.other_alive(pid);
        let shots = targets
            .iter()
            .map(|&t| CardProjectile::new(pid, t, ProjectileKind::Wave))
            .collect();
        self.log_fx(
            format!(
                "{} {} {} and {} the Ninth Wave!",
                name,
                verb(pid, "plays", "play"),
                card.name(),
                verb(pid, "unleashes", "unleash")
            ),
            LogKind::Spell,
            shots,
        );
        for t in targets {
            self.queue.push_back(Step::WaveHit { caster: pid, target: t });
        }
        self.drive();
    }

    pub fn play_ten(&mut self, pid: usize, idx: usize) {
        if !self.can_act() || !self.players[pid].alive {
            return;
        }
        let Some(&card) = self.players[pid].hand.get(idx) else {
            return;
        };
        if card.rank != Rank::Ten {
            return;
        }
        self.take_hand_card(pid, idx);
        let name = self.name_of(pid);
        self.log(
            format!(
                "{} {} {} and {} the Reclaim — draw 2, return 1 to the bottom.",
                name,
                verb(pid, "plays", "play"),
                card.name(),
                verb(pid, "begins", "begin")
            ),
            LogKind::Spell,
        );
        self.queue.push_back(Step::BottomDraw { caster: pid });
        self.drive();
    }

    pub fn play_two(&mut self, pid: usize, idx: usize, target: usize) {
        if !self.can_act() || !self.players[pid].alive {
            return;
        }
        let Some(&card) = self.players[pid].hand.get(idx) else {
            return;
        };
        if card.rank != Rank::Two {
            return;
        }
        if self.players[pid].hand.len() < 2 || !self.target_allowed(pid, target, TargetKind::Duel) {
            return;
        }
        self.take_hand_card(pid, idx);
        let (name, tname) = (self.name_of(pid), self.name_of(target));
        self.log_fx(
            format!(
                "{} {} {} and {} {} to a duel!",
                name,
                verb(pid, "plays", "play"),
                card.name(),
                verb(pid, "challenges", "challenge"),
                tname
            ),
            LogKind::Spell,
            vec![CardProjectile::new(pid, target, ProjectileKind::Duel)],
        );
        self.queue.push_back(Step::Duel { caster: pid, target });
        self.drive();
    }

    /// Play any of the twelve court cards (Jacks, Queens and Kings).
    ///
    /// * `target` is required for targeted court cards and ignored for
    ///   self-cast/global ones.
    /// * `guess` is required only for Jack of Spades · Jack's Guess.
    ///
    /// Cursed Queen is rejected: it can never be played.
    pub fn play_court(
        &mut self,
        pid: usize,
        idx: usize,
        target: Option<usize>,
        guess: Option<Guess>,
    ) {
        if !self.can_act() || !self.players[pid].alive {
            return;
        }
        let Some(&card) = self.players[pid].hand.get(idx) else {
            return;
        };
        let Some(court) = card.court() else {
            return;
        };
        if court == CourtCard::QueenOfSpades {
            return;
        }

        // Validate everything before spending the card.
        let target = if let Some(kind) = court.target_kind() {
            let Some(t) = target else { return };
            if !self.target_allowed(pid, t, kind) {
                return;
            }
            Some(t)
        } else {
            None
        };
        if court.needs_own_partner() && self.players[pid].hand.len() < 2 {
            return;
        }
        if court == CourtCard::JackOfSpades && guess.is_none() {
            return;
        }

        self.take_hand_card(pid, idx);
        let name = self.name_of(pid);
        let plays = verb(pid, "plays", "play");
        match court {
            CourtCard::JackOfSpades => {
                let t = target.unwrap();
                let tname = self.name_of(t);
                let g = guess.unwrap();
                self.log(
                    format!(
                        "{} {} {} and {} \"{}\" against {}.",
                        name,
                        plays,
                        card.name(),
                        verb(pid, "guesses", "guess"),
                        g.label(),
                        tname
                    ),
                    LogKind::Spell,
                );
                self.queue.push_back(Step::JackHit {
                    caster: pid,
                    target: t,
                    guess: g,
                });
            }
            CourtCard::QueenOfSpades => unreachable!("Cursed Queen cannot be played"),
            CourtCard::KingOfSpades => {
                let t = target.unwrap();
                let tname = self.name_of(t);
                self.log_fx(
                    format!(
                        "{} {} {} and {} a King's Hex on {}!",
                        name,
                        plays,
                        card.name(),
                        verb(pid, "lays", "lay"),
                        tname
                    ),
                    LogKind::Spell,
                    vec![CardProjectile::new(pid, t, ProjectileKind::Shadow)],
                );
                self.hex = Some(HexMark {
                    target: t,
                    caster: pid,
                    cast_turn: self.turn_number,
                });
            }
            CourtCard::JackOfHearts => {
                let p = &mut self.players[pid];
                let healed = VOW_HEAL.min(p.max_hp - p.hp).max(0);
                p.hp += healed;
                p.ward += VOW_WARD;
                let (hp, max_hp, ward) = (p.hp, p.max_hp, p.ward);
                self.log_fx(
                    format!(
                        "{} {} {} and {} {} HP and {} {} Ward. ({}/{} HP, {} Ward)",
                        name,
                        plays,
                        card.name(),
                        verb(pid, "restores", "restore"),
                        healed,
                        verb(pid, "raises", "raise"),
                        VOW_WARD,
                        hp,
                        max_hp,
                        ward
                    ),
                    LogKind::Good,
                    vec![
                        CardProjectile::self_cast(pid, ProjectileKind::Heal),
                        CardProjectile::self_cast(pid, ProjectileKind::Ward),
                    ],
                );
            }
            CourtCard::QueenOfHearts => {
                let rivals = self.other_alive(pid);
                let (healed_self, hp, max_hp) = {
                    let p = &mut self.players[pid];
                    let healed = MERCY_HEAL.min(p.max_hp - p.hp).max(0);
                    p.hp += healed;
                    (healed, p.hp, p.max_hp)
                };
                for &t in &rivals {
                    let p = &mut self.players[t];
                    let healed = MERCY_RIVAL_HEAL.min(p.max_hp - p.hp).max(0);
                    p.hp += healed;
                }
                let mut shots = vec![CardProjectile::self_cast(pid, ProjectileKind::Heal)];
                shots.extend(
                    rivals
                        .iter()
                        .map(|&t| CardProjectile::new(pid, t, ProjectileKind::Heal)),
                );
                self.log_fx(
                    format!(
                        "{} {} {} and {} {} HP; every rival restores {} HP. ({}/{} HP)",
                        name,
                        plays,
                        card.name(),
                        verb(pid, "restores", "restore"),
                        healed_self,
                        MERCY_RIVAL_HEAL,
                        hp,
                        max_hp
                    ),
                    LogKind::Good,
                    shots,
                );
            }
            CourtCard::KingOfHearts => {
                let t = target.unwrap();
                let tname = self.name_of(t);
                self.log(
                    format!(
                        "{} {} {} and {} a King's Gift with {}.",
                        name,
                        plays,
                        card.name(),
                        verb(pid, "seals", "seal"),
                        tname
                    ),
                    LogKind::Spell,
                );
                self.queue.push_back(Step::KingGift { caster: pid, target: t });
            }
            CourtCard::JackOfDiamonds => {
                let mut drawn = 0;
                for _ in 0..WINDFALL_DRAW {
                    if self.draw_silent(pid).is_some() {
                        drawn += 1;
                    }
                }
                let n = self.deck.len();
                self.log_fx(
                    format!(
                        "{} {} {} and {} {} card{} from the deck. ({} left in the deck.)",
                        name,
                        plays,
                        card.name(),
                        verb(pid, "draws", "draw"),
                        drawn,
                        if drawn == 1 { "" } else { "s" },
                        n
                    ),
                    LogKind::Good,
                    vec![CardProjectile::self_cast(pid, ProjectileKind::Draw)],
                );
            }
            CourtCard::QueenOfDiamonds => {
                let t = target.unwrap();
                let tname = self.name_of(t);
                let at = if t == HUMAN {
                    "your hand".to_string()
                } else {
                    format!("{}'s hand", tname)
                };
                self.log_fx(
                    format!(
                        "{} {} {} and {} at {}.",
                        name,
                        plays,
                        card.name(),
                        verb(pid, "peers", "peer"),
                        at
                    ),
                    LogKind::Spell,
                    vec![CardProjectile::new(pid, t, ProjectileKind::Arcane)],
                );
                self.queue.push_back(Step::Peek {
                    viewer: pid,
                    target: t,
                });
            }
            CourtCard::KingOfDiamonds => {
                let t = target.unwrap();
                let tname = self.name_of(t);
                let possessive = if t == HUMAN {
                    "your hand".to_string()
                } else {
                    format!("{}'s hand", tname)
                };
                self.log_fx(
                    format!(
                        "{} {} {} and {} to {}.",
                        name,
                        plays,
                        card.name(),
                        verb(pid, "looks", "look"),
                        possessive
                    ),
                    LogKind::Spell,
                    vec![CardProjectile::new(pid, t, ProjectileKind::Arcane)],
                );
                self.queue.push_back(Step::Ransom {
                    caster: pid,
                    target: t,
                });
            }
            CourtCard::JackOfClubs => {
                let t = target.unwrap();
                let tname = self.name_of(t);
                self.log_fx(
                    format!(
                        "{} {} {} against {}!",
                        name,
                        plays,
                        card.name(),
                        tname
                    ),
                    LogKind::Spell,
                    vec![CardProjectile::new(pid, t, ProjectileKind::Fire)],
                );
                self.queue.push_back(Step::Shakedown {
                    caster: pid,
                    target: t,
                });
            }
            CourtCard::QueenOfClubs => {
                let t = target.unwrap();
                let tname = self.name_of(t);
                self.log_fx(
                    format!(
                        "{} {} {} and {} {} to submit!",
                        name,
                        plays,
                        card.name(),
                        verb(pid, "orders", "order"),
                        tname
                    ),
                    LogKind::Spell,
                    vec![CardProjectile::new(pid, t, ProjectileKind::Arcane)],
                );
                self.queue.push_back(Step::Command {
                    caster: pid,
                    target: t,
                });
            }
            CourtCard::KingOfClubs => {
                let targets = self.other_alive(pid);
                let shots = targets
                    .iter()
                    .map(|&t| CardProjectile::new(pid, t, ProjectileKind::Fire))
                    .collect();
                self.log_fx(
                    format!(
                        "{} {} {} and {} the court!",
                        name,
                        plays,
                        card.name(),
                        verb(pid, "rallies", "rally")
                    ),
                    LogKind::Spell,
                    shots,
                );
                self.queue.push_back(Step::Standard { caster: pid });
            }
        }
        self.drive();
    }

    pub fn play_ace(&mut self, pid: usize, idx: usize, target: usize) {
        if !self.can_act() || !self.players[pid].alive {
            return;
        }
        let Some(&card) = self.players[pid].hand.get(idx) else {
            return;
        };
        if card.rank != Rank::Ace {
            return;
        }
        if !self.target_allowed(pid, target, TargetKind::Fireball) {
            return;
        }
        self.take_hand_card(pid, idx);
        let (name, tname) = (self.name_of(pid), self.name_of(target));
        self.log_fx(
            format!(
                "{} {} {} and {} Fireball at {}!",
                name,
                verb(pid, "plays", "play"),
                card.name(),
                verb(pid, "casts", "cast"),
                tname
            ),
            LogKind::Spell,
            vec![CardProjectile::new(pid, target, ProjectileKind::Fire)],
        );
        self.queue.push_back(Step::Fireball {
            caster: pid,
            target,
        });
        self.drive();
    }

    /// Play a Joker as any basic (non-court) spell: Stoke, Duel, Octet Ward,
    /// Ninth Wave, Reclaim or Fireball. The Joker is spent; court cards are
    /// unique and cannot be copied.
    pub fn play_joker_copy(
        &mut self,
        pid: usize,
        joker_idx: usize,
        copy: CopySpell,
        target: Option<usize>,
    ) {
        if !self.can_act() || !self.players[pid].alive {
            return;
        }
        let Some(&card) = self.players[pid].hand.get(joker_idx) else {
            return;
        };
        if !card.is_joker() {
            return;
        }
        // Validate the whole play before spending the Joker.
        match copy {
            CopySpell::Stoke => {
                if self.players[pid].stoked_this_turn {
                    return;
                }
            }
            CopySpell::Eight | CopySpell::Nine | CopySpell::Ten => {}
            CopySpell::Two => {
                let Some(t) = target else { return };
                if self.players[pid].hand.len() < 2
                    || !self.target_allowed(pid, t, TargetKind::Duel)
                {
                    return;
                }
            }
            CopySpell::Ace => {
                let Some(t) = target else { return };
                if !self.target_allowed(pid, t, TargetKind::Fireball) {
                    return;
                }
            }
        }
        self.take_hand_card(pid, joker_idx);
        let name = self.name_of(pid);
        self.log(
            format!(
                "{} {} Joker as {} — Master Veleho weaves the spell!",
                name,
                verb(pid, "plays", "play"),
                copy.name()
            ),
            LogKind::Spell,
        );
        let tname = target.map(|t| self.name_of(t)).unwrap_or_default();
        match copy {
            CopySpell::Stoke => {
                self.players[pid].stoked_this_turn = true;
                self.draw_silent(pid);
                let n = self.deck.len();
                self.log_fx(
                    format!(
                        "{} {} a card from the borrowed Stoke. ({} left in the deck.)",
                        name,
                        verb(pid, "draws", "draw"),
                        n
                    ),
                    LogKind::Info,
                    vec![CardProjectile::self_cast(pid, ProjectileKind::Draw)],
                );
                // Borrowed Stoke is the same free cycle: keep the turn.
                return;
            }
            CopySpell::Eight => {
                self.players[pid].ward += WARD_GAIN;
                let ward = self.players[pid].ward;
                self.log_fx(
                    format!(
                        "{} {} an Octet Ward with the borrowed spell. (+{} Ward → {} Ward)",
                        name,
                        verb(pid, "raises", "raise"),
                        WARD_GAIN,
                        ward
                    ),
                    LogKind::Spell,
                    vec![CardProjectile::self_cast(pid, ProjectileKind::Ward)],
                );
            }
            CopySpell::Nine => {
                let targets = self.other_alive(pid);
                let shots = targets
                    .iter()
                    .map(|&t| CardProjectile::new(pid, t, ProjectileKind::Wave))
                    .collect();
                self.log_fx(
                    format!(
                        "{} {} the Ninth Wave with the borrowed spell!",
                        name,
                        verb(pid, "unleashes", "unleash")
                    ),
                    LogKind::Spell,
                    shots,
                );
                for t in targets {
                    self.queue.push_back(Step::WaveHit { caster: pid, target: t });
                }
            }
            CopySpell::Ten => {
                self.queue.push_back(Step::BottomDraw { caster: pid });
            }
            CopySpell::Two => {
                if let Some(t) = target {
                    self.log_fx(
                        format!(
                            "{} {} {} to a duel with the borrowed 2!",
                            name,
                            verb(pid, "challenges", "challenge"),
                            tname
                        ),
                        LogKind::Spell,
                        vec![CardProjectile::new(pid, t, ProjectileKind::Duel)],
                    );
                    self.queue.push_back(Step::Duel { caster: pid, target: t });
                }
            }
            CopySpell::Ace => {
                if let Some(t) = target {
                    self.log_fx(
                        format!(
                            "{} {} Fireball at {} with the borrowed Ace!",
                            name,
                            verb(pid, "casts", "cast"),
                            tname
                        ),
                        LogKind::Spell,
                        vec![CardProjectile::new(pid, t, ProjectileKind::Fire)],
                    );
                    self.queue.push_back(Step::Fireball { caster: pid, target: t });
                }
            }
        }
        self.drive();
    }

    fn remove_pair_cards(&mut self, pid: usize, mut indices: [usize; 2]) -> Vec<Card> {
        indices.sort_unstable();
        let cards: Vec<Card> = indices
            .iter()
            .filter_map(|&idx| self.players[pid].hand.get(idx).copied())
            .collect();
        let mut remove_order = indices;
        remove_order.sort_unstable_by(|a, b| b.cmp(a));
        for &idx in &remove_order {
            if idx < self.players[pid].hand.len() {
                let card = self.players[pid].hand.remove(idx);
                self.mem_remove_card(pid, card);
            }
        }
        self.discard.extend(cards.iter().copied());
        cards
    }

    /// Invoke Black Magic with the two cards at `pair` (whose indices are
    /// chosen by the caller — the engine does not auto-spend).
    pub fn play_black_pair(
        &mut self,
        pid: usize,
        spell: BlackSpell,
        targets: &[usize],
        pair: [usize; 2],
    ) {
        if !self.can_act() || !self.players[pid].alive {
            return;
        }
        let Some(info) = self.pair_info_for_indices(pid, PairColor::Black, pair) else {
            return;
        };
        if targets.len() != self.black_spell_target_count(pid, spell) {
            return;
        }
        let mut valid = self.black_spell_targets(pid, spell);
        let mut seen = Vec::new();
        for &t in targets {
            if !valid.contains(&t) || seen.contains(&t) {
                return;
            }
            seen.push(t);
        }
        valid.clear();
        let cards = self.remove_pair_cards(pid, info.indices);
        let names = cards
            .iter()
            .map(|c| c.name())
            .collect::<Vec<_>>()
            .join(" + ");
        let name = self.name_of(pid);
        let mut shots = vec![CardProjectile::self_cast(pid, ProjectileKind::Shadow)];
        shots.extend(
            targets
                .iter()
                .map(|&t| CardProjectile::new(pid, t, ProjectileKind::Shadow)),
        );
        self.log_fx(
            format!(
                "{} {} BLACK MAGIC with {} ({} pips) — {}!",
                name,
                verb(pid, "invokes", "invoke"),
                names,
                info.pip_sum,
                spell.name()
            ),
            LogKind::Spell,
            shots,
        );
        let cost = pip_sum_damage(info.pip_sum);
        match spell {
            BlackSpell::CursedFireball => {
                self.queue.push_back(Step::SelfDamage {
                    caster: pid,
                    amount: CURSED_FIREBALL_SELF_DAMAGE,
                    label: "Cursed Fireball".to_string(),
                });
                let base = cursed_fireball_damage(info.pip_sum);
                for &t in targets {
                    self.queue.push_back(Step::CursedFireballBlast {
                        caster: pid,
                        target: t,
                        base,
                    });
                }
            }
            BlackSpell::LesserEvil => {
                self.queue.push_back(Step::SelfDamage {
                    caster: pid,
                    amount: cost,
                    label: format!("Lesser Evil (pip sum {})", info.pip_sum),
                });
                if let Some(&t) = targets.first() {
                    self.queue.push_back(Step::LesserEvil { caster: pid, target: t });
                }
            }
            BlackSpell::RoguesHeist => {
                self.queue.push_back(Step::SelfDamage {
                    caster: pid,
                    amount: cost,
                    label: format!("Rogue's Heist (pip sum {})", info.pip_sum),
                });
                if let Some(&t) = targets.first() {
                    self.queue.push_back(Step::Plunder { caster: pid, target: t });
                }
            }
        }
        self.drive();
    }

    /// Invoke Protection Magic with the two cards at `pair` chosen by the
    /// caller.
    pub fn play_red_pair(&mut self, pid: usize, spell: RedSpell, pair: [usize; 2]) {
        if !self.can_act() || !self.players[pid].alive {
            return;
        }
        let Some(info) = self.pair_info_for_indices(pid, PairColor::Red, pair) else {
            return;
        };
        if !self.red_spell_available(pid, spell) {
            return;
        }
        let cards = self.remove_pair_cards(pid, info.indices);
        let names = cards
            .iter()
            .map(|c| c.name())
            .collect::<Vec<_>>()
            .join(" + ");
        let name = self.name_of(pid);
        self.log(
            format!(
                "{} {} PROTECTION MAGIC with {} ({} pips) — {}!",
                name,
                verb(pid, "invokes", "invoke"),
                names,
                info.pip_sum,
                spell.name()
            ),
            LogKind::Spell,
        );
        match spell {
            RedSpell::FireShield => {
                let bonus = fire_shield_reflect_bonus(info.pip_sum);
                self.players[pid].fire_shield = true;
                self.players[pid].fire_shield_bonus = bonus;
                let info_line = if bonus > 0 {
                    format!(
                        "{} {} Fire Shield (+{} reflect) — the next damage a rival deals them is turned back!",
                        name,
                        verb(pid, "raises", "raise"),
                        bonus
                    )
                } else {
                    format!(
                        "{} {} Fire Shield — the next damage a rival deals them is turned back!",
                        name,
                        verb(pid, "raises", "raise")
                    )
                };
                self.log_fx(
                    info_line,
                    LogKind::Spell,
                    vec![CardProjectile::self_cast(pid, ProjectileKind::Ward)],
                );
            }
            RedSpell::MendingBubble => {
                let heal = mending_bubble_heal(info.pip_sum);
                let p = &mut self.players[pid];
                let healed = heal.min(p.max_hp - p.hp).max(0);
                p.hp += healed;
                let (hp, max_hp) = (p.hp, p.max_hp);
                if healed > 0 {
                    self.log_fx(
                        format!(
                            "{} {} restored by Mending Bubble (+{} HP). ({}/{} HP)",
                            name,
                            verb(pid, "is", "are"),
                            healed,
                            hp,
                            max_hp
                        ),
                        LogKind::Good,
                        vec![CardProjectile::self_cast(pid, ProjectileKind::Heal)],
                    );
                } else {
                    self.log_fx(
                        format!(
                            "{} {} Mending Bubble, but is already at full health. ({}/{} HP)",
                            name,
                            verb(pid, "raises", "raise"),
                            hp,
                            max_hp
                        ),
                        LogKind::Spell,
                        vec![CardProjectile::self_cast(pid, ProjectileKind::Heal)],
                    );
                }
            }
            RedSpell::CourtWard => {
                let bonus_ward = court_ward_bonus_ward(info.pip_sum);
                self.players[pid].court_ward = true;
                self.players[pid].ward += bonus_ward;
                self.log_fx(
                    format!(
                        "{} {} Court Ward and {} {} Ward — rivals cannot target them with cards until their next turn!",
                        name,
                        verb(pid, "raises", "raise"),
                        verb(pid, "gains", "gain"),
                        bonus_ward
                    ),
                    LogKind::Spell,
                    vec![CardProjectile::self_cast(pid, ProjectileKind::Ward)],
                );
            }
        }
        self.drive();
    }

    pub fn pass_turn(&mut self, pid: usize) {
        if !self.can_act() || !self.players[pid].alive {
            return;
        }
        let name = self.name_of(pid);
        if pid == HUMAN {
            self.log("You have no legal play and pass.", LogKind::Info);
        } else {
            self.log(
                format!("{} has no legal play and passes.", name),
                LogKind::Info,
            );
        }
        self.drive();
    }

    // ---- resolving human pauses --------------------------------------------

    pub fn submit_bottom(&mut self, indices: &[usize]) {
        let Some(Await::Bottom { count }) = self.awaiting.clone() else {
            return;
        };
        let mut unique: Vec<usize> = indices.to_vec();
        unique.sort_unstable();
        unique.dedup();
        if unique.len() != count || unique.iter().any(|&i| i >= self.players[HUMAN].hand.len()) {
            return;
        }
        self.awaiting = None;
        self.apply_bottom(HUMAN, &unique);
        self.drive();
    }

    pub fn submit_wager(&mut self, idx: usize) {
        let Some(Await::Wager {
            opponent,
            cpu_wager,
            human_is_caster,
        }) = self.awaiting.clone()
        else {
            return;
        };
        if idx >= self.players[HUMAN].hand.len() {
            return;
        }
        let human_card = self.players[HUMAN].hand[idx];
        self.awaiting = None;
        if human_is_caster {
            self.resolve_duel(HUMAN, opponent, human_card, cpu_wager);
        } else {
            self.resolve_duel(opponent, HUMAN, cpu_wager, human_card);
        }
        self.drive();
    }

    pub fn submit_steal(&mut self, idx: usize) {
        let Some(Await::Steal {
            target,
            cards,
            replacement,
        }) = self.awaiting.clone()
        else {
            return;
        };
        let Some(&card) = cards.get(idx) else {
            return;
        };
        self.awaiting = None;
        if replacement {
            self.resolve_ransom(HUMAN, target, card);
        } else {
            self.resolve_plunder(HUMAN, target, card);
        }
        self.drive();
    }

    pub fn submit_king_gift(&mut self, idx: usize) {
        let Some(Await::KingGift {
            opponent,
            cpu_gift,
            human_is_caster,
        }) = self.awaiting.clone()
        else {
            return;
        };
        if idx >= self.players[HUMAN].hand.len() {
            return;
        }
        let human_card = self.players[HUMAN].hand[idx];
        self.awaiting = None;
        if human_is_caster {
            self.resolve_king_gift(HUMAN, opponent, human_card, cpu_gift);
        } else {
            self.resolve_king_gift(opponent, HUMAN, cpu_gift, human_card);
        }
        self.drive();
    }

    pub fn ack_reveal(&mut self) {
        if matches!(self.awaiting, Some(Await::Reveal { .. })) {
            self.awaiting = None;
            self.drive();
        }
    }

    // ---- AI entry point (takes one complete turn / response) ---------------

    pub fn ai_take_turn(&mut self) {
        if self.phase != Phase::AiTurn {
            return;
        }
        let pid = self.current;
        if pid == HUMAN || !self.players[pid].alive {
            return;
        }
        self.ai_play_best(pid);
    }

    /// When the human is already out but two or more rivals remain, resolve
    /// all remaining AI turns straight to the end of the round. The fast-
    /// forwarded turns still append to the chronicle; the caller decides what
    /// (if anything) to animate. Returns the number of AI turns resolved.
    pub fn fast_forward_to_round_end(&mut self) -> u32 {
        let mut turns = 0;
        while self.phase == Phase::AiTurn
            && self.awaiting.is_none()
            && !self.players[HUMAN].alive
            && turns < 2000
        {
            let pid = self.current;
            if pid == HUMAN || !self.players[pid].alive {
                break;
            }
            self.ai_take_turn();
            turns += 1;
        }
        turns
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn c(code: &str) -> Card {
        let suit = match code.chars().last().unwrap() {
            'S' => 0,
            'H' => 1,
            'D' => 2,
            'C' => 3,
            other => panic!("bad suit {other} in {code}"),
        };
        let rank_part = &code[..code.len() - 1];
        let rank_idx = match rank_part {
            "A" => 0,
            "2" => 1,
            "3" => 2,
            "4" => 3,
            "5" => 4,
            "6" => 5,
            "7" => 6,
            "8" => 7,
            "9" => 8,
            "10" => 9,
            "J" => 10,
            "Q" => 11,
            "K" => 12,
            other => panic!("bad rank {other}"),
        };
        Card::from_id(suit * 13 + rank_idx)
    }

    fn joker(n: u8) -> Card {
        Card::from_id(52 + n.min(1))
    }

    /// Clean table with no cards anywhere, all wizards fresh, human to act.
    fn table() -> Game {
        let mut g = Game::new_game(7);
        for p in &mut g.players {
            p.hand.clear();
            p.alive = true;
            p.hp = MAX_HP;
            p.max_hp = MAX_HP;
            p.ward = 0;
            p.fire_shield = false;
            p.fire_shield_bonus = 0;
            p.court_ward = false;
            p.stoked_this_turn = false;
            p.eliminated_reason = None;
            p.final_card = None;
            p.final_hp = MAX_HP;
        }
        g.deck.clear();
        g.discard.clear();
        g.queue.clear();
        g.awaiting = None;
        g.current = HUMAN;
        g.phase = Phase::HumanTurn;
        g.turn_number = 1;
        g.turn_serial = 0;
        g.heat = 0;
        g.log.clear();
        g.winners.clear();
        g.end_reason = None;
        g.ai_memory = vec![AiMemory::default(); 4];
        g.human_notes.clear();
        g
    }

    /// Deal specific hands, then build the deck from every remaining card.
    fn deal(g: &mut Game, hands: [Vec<Card>; 4]) {
        let mut used: HashSet<u8> = HashSet::new();
        for (i, h) in hands.iter().enumerate() {
            for card in h {
                assert!(used.insert(card.id), "duplicate card {:?}", card);
            }
            g.players[i].hand = h.clone();
        }
        g.deck.clear();
        g.discard.clear();
        for card in Card::full_deck() {
            if !used.contains(&card.id) {
                g.deck.push_back(card);
            }
        }
        g.queue.clear();
        g.awaiting = None;
        g.current = HUMAN;
        g.phase = Phase::HumanTurn;
        g.turn_number = 1;
        g.heat = 0;
        g.hex = None;
        g.winners.clear();
        g.end_reason = None;
        g.ai_memory = vec![AiMemory::default(); 4];
        g.human_notes.clear();
        g.log.clear();
        for p in &mut g.players {
            p.alive = true;
            p.hp = MAX_HP;
            p.max_hp = MAX_HP;
            p.ward = 0;
            p.fire_shield = false;
            p.fire_shield_bonus = 0;
            p.court_ward = false;
            p.stoked_this_turn = false;
            p.eliminated_reason = None;
            p.final_card = None;
            p.final_hp = MAX_HP;
        }
    }

    fn solver(g: &mut Game) {
        loop {
            match g.awaiting.clone() {
                Some(Await::Bottom { count }) => {
                    let picks = g.ai_choose_bottom(HUMAN, count);
                    g.submit_bottom(&picks);
                }
                Some(Await::Wager { opponent, .. }) => {
                    let idx = g.ai_choose_wager(HUMAN, opponent);
                    g.submit_wager(idx);
                }
                Some(Await::Steal { target, .. }) => {
                    let idx = g.ai_choose_steal(HUMAN, target);
                    g.submit_steal(idx);
                }
                Some(Await::KingGift { opponent, .. }) => {
                    let idx = g.ai_choose_gift(HUMAN, opponent);
                    g.submit_king_gift(idx);
                }
                Some(Await::Command { caster, damage, .. }) => {
                    if g.ai_choose_command_take_damage(HUMAN, caster, damage) {
                        g.submit_command_take_damage();
                    } else {
                        g.submit_command_discard();
                    }
                }
                Some(Await::Reveal { .. }) => g.ack_reveal(),
                None => break,
            }
            if g.phase == Phase::GameOver {
                break;
            }
        }
    }

    fn total_cards(g: &Game) -> usize {
        g.deck.len()
            + g.discard.len()
            + g.players.iter().map(|p| p.hand.len()).sum::<usize>()
    }

    fn log_text(g: &Game) -> String {
        g.log.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn new_game_is_sane() {
        let g = Game::new_game(12345);
        assert_eq!(g.players.len(), 4);
        assert_eq!(g.players[HUMAN].hand.len(), 5, "starts with 4 dealt + 1 turn draw");
        for pid in 1..4 {
            assert_eq!(g.players[pid].hand.len(), 4);
        }
        assert_eq!(g.deck.len(), 37, "54 - 16 dealt - 1 drawn");
        assert_eq!(total_cards(&g), 54);
        assert_eq!(g.current, HUMAN);
        assert_eq!(g.phase, Phase::HumanTurn);
        assert_eq!(g.heat, 0);
        for p in &g.players {
            assert_eq!(p.hp, MAX_HP);
            assert_eq!(p.max_hp, 10);
            assert!(p.alive);
            assert_eq!(p.ward, 0);
        }
        assert_eq!(g.log.len(), 4);
    }

    #[test]
    fn card_strength_and_names() {
        assert_eq!(c("AS").strength(), 1);
        assert_eq!(c("2H").strength(), 2);
        assert_eq!(c("10D").strength(), 10);
        assert_eq!(c("JC").strength(), 11);
        assert_eq!(c("QH").strength(), 12);
        assert_eq!(c("KC").strength(), 13);
        assert_eq!(joker(0).strength(), 14);
        assert_eq!(c("QS").strength(), 15);
        assert!(c("QS").is_cursed_queen());
        assert!(!c("QH").is_cursed_queen());
        assert_eq!(Card::from_id(11), c("QS"));
        assert!(joker(1).is_joker());
        assert_eq!(c("QS").name(), "Cursed Queen (Queen of Spades)");
        assert!(c("AH").is_red() && c("AD").is_red());
        assert!(c("AS").is_black() && c("AC").is_black());
    }

    #[test]
    fn pair_detection() {
        let mut g = table();
        // 3♣, 7♠, 5♣, A♠, Joker: every legal black pair is offered, sorted
        // by pip sum. The player can pick any of them, including the Joker
        // even though literal partners are held.
        deal(
            &mut g,
            [vec![c("3C"), c("7S"), c("5C"), c("AS"), joker(0)], vec![], vec![], vec![]],
        );
        let infos = g.pair_infos_for(HUMAN, PairColor::Black);
        assert_eq!(infos.len(), 9, "3 magic cards x partners, incl. Joker pairs");
        assert!(infos.iter().all(|i| i.color == PairColor::Black));
        assert_eq!(infos[0].indices, [0, 3]);
        assert_eq!(infos[0].pip_sum, 4, "3♣ + A♠ is the lowest-pip black pair");
        assert_eq!(infos.last().unwrap().pip_sum, 12);
        assert_eq!(g.pair_info_for(HUMAN, PairColor::Black).unwrap().indices, [0, 3]);
        assert_eq!(
            g.pair_info_for_indices(HUMAN, PairColor::Black, [3, 0]).unwrap().indices,
            [0, 3],
            "pair validation accepts either order and normalises indices"
        );
        let joker_pair = g
            .pair_info_for_indices(HUMAN, PairColor::Black, [0, 4])
            .expect("Joker may be chosen as a 3-pip partner even with literal partners");
        assert_eq!(joker_pair.pip_sum, 6);
        assert!(g.pair_info_for(HUMAN, PairColor::Red).is_none());

        // A red 3–7 pairs with a red 2 or red 8–10 as readily as another 3–7.
        deal(&mut g, [vec![c("3H"), c("8D"), c("10C"), c("KS")], vec![], vec![], vec![]]);
        let infos = g.pair_infos_for(HUMAN, PairColor::Red);
        assert_eq!(infos.len(), 1);
        assert_eq!(infos[0].indices, [0, 1]);
        assert_eq!(infos[0].pip_sum, 11, "3♥ + 8♦: non-face value contributes its pips");
        assert!(g.pair_info_for(HUMAN, PairColor::Black).is_none(), "10♣ and K♠ have no black 3–7 magic card");

        // Face cards can never partner a 3–7, and a pair needs a literal 3–7.
        deal(&mut g, [vec![c("3C"), c("KS"), c("QH"), c("JD")], vec![], vec![], vec![]]);
        assert!(g.pair_info_for(HUMAN, PairColor::Black).is_none(), "K♠ is a face card, not a partner");
        assert!(g.pair_info_for(HUMAN, PairColor::Red).is_none());
        deal(&mut g, [vec![c("AS"), c("8C"), c("2H"), c("9D")], vec![], vec![], vec![]]);
        assert!(g.pair_info_for(HUMAN, PairColor::Black).is_none());
        assert!(g.pair_info_for(HUMAN, PairColor::Red).is_none());
        deal(&mut g, [vec![c("3C"), c("5H")], vec![], vec![], vec![]]);
        assert!(g.pair_info_for(HUMAN, PairColor::Black).is_none(), "no black partner for 3♣");
        assert!(g.pair_info_for(HUMAN, PairColor::Red).is_none(), "no red 3–7 to invoke 5♥");
        deal(&mut g, [vec![joker(0), joker(1)], vec![], vec![], vec![]]);
        assert!(g.pair_info_for(HUMAN, PairColor::Black).is_none(), "two Jokers cannot pair");
        assert!(g.pair_info_for(HUMAN, PairColor::Red).is_none());

        // Lowest magic card + lowest partner remains the first/best preview.
        deal(&mut g, [vec![c("7S"), c("3C"), c("2C"), c("9S")], vec![], vec![], vec![]]);
        let info = g.pair_info_for(HUMAN, PairColor::Black).unwrap();
        assert_eq!(info.indices, [1, 2], "3♣ + 2♣ is the lowest-pip pair");
        assert_eq!(info.pip_sum, 5);
        assert_eq!(g.pair_infos_for(HUMAN, PairColor::Black).len(), 5);

        // Joker pairs are real options alongside literal ones.
        deal(&mut g, [vec![c("6D"), joker(0), c("2D"), c("3C")], vec![], vec![], vec![]]);
        let red = g.pair_infos_for(HUMAN, PairColor::Red);
        assert_eq!(red[0].indices, [0, 2], "6♦ + 2♦ = 8 pips is lowest");
        assert_eq!(red[0].pip_sum, 8);
        let joker_pair = g.pair_info_for_indices(HUMAN, PairColor::Red, [0, 1]).unwrap();
        assert_eq!(joker_pair.pip_sum, 9, "6♦ + Joker = 6 + 3 pips");

        // Both colours can have choices at once.
        deal(&mut g, [vec![c("4S"), c("5H"), joker(0), c("10C")], vec![], vec![], vec![]]);
        assert_eq!(g.pair_infos_for(HUMAN, PairColor::Black).len(), 2);
        assert_eq!(g.pair_infos_for(HUMAN, PairColor::Red).len(), 1);
        assert_eq!(g.pair_colors_with_card(HUMAN, 2), vec![PairColor::Black, PairColor::Red]);
        assert_eq!(g.pair_colors_with_card(HUMAN, 3), vec![PairColor::Black]);
        assert!(g.pair_colors_with_card(HUMAN, 0).contains(&PairColor::Black));
        assert!(!g.pair_colors_with_card(HUMAN, 0).contains(&PairColor::Red));

        // Invalid chosen pairs are rejected.
        assert!(g.pair_info_for_indices(HUMAN, PairColor::Black, [0, 0]).is_none());
        assert!(g.pair_info_for_indices(HUMAN, PairColor::Black, [0, 1]).is_none(), "mixed colours");
        assert!(g.pair_info_for_indices(HUMAN, PairColor::Red, [0, 3]).is_none());
        assert!(g.pair_info_for_indices(HUMAN, PairColor::Black, [0, 99]).is_none());
        deal(&mut g, [vec![c("3C"), c("KS")], vec![], vec![], vec![]]);
        assert!(g.pair_info_for_indices(HUMAN, PairColor::Black, [0, 1]).is_none(), "face card cannot partner");

        // Pip tiers for the full 4–17 range.
        assert_eq!(pip_tier(4), 1);
        assert_eq!(pip_tier(8), 1);
        assert_eq!(pip_tier(9), 2);
        assert_eq!(pip_tier(12), 2);
        assert_eq!(pip_tier(13), 3);
        assert_eq!(pip_tier(17), 3);
        assert_eq!(pip_sum_damage(4), 1);
        assert_eq!(pip_sum_damage(8), 1);
        assert_eq!(pip_sum_damage(9), 2);
        assert_eq!(pip_sum_damage(12), 2);
        assert_eq!(pip_sum_damage(13), 3);
        assert_eq!(pip_sum_damage(17), 3);
        assert_eq!(cursed_fireball_damage(4), 2);
        assert_eq!(cursed_fireball_damage(9), 3);
        assert_eq!(cursed_fireball_damage(13), 4);
        assert_eq!(fire_shield_reflect_bonus(4), 0);
        assert_eq!(fire_shield_reflect_bonus(9), 1);
        assert_eq!(fire_shield_reflect_bonus(13), 2);
        assert_eq!(mending_bubble_heal(4), 3);
        assert_eq!(mending_bubble_heal(9), 4);
        assert_eq!(mending_bubble_heal(13), 5);
        assert_eq!(court_ward_bonus_ward(4), 0);
        assert_eq!(court_ward_bonus_ward(9), 1);
        assert_eq!(court_ward_bonus_ward(13), 2);
    }

    #[test]
    fn cursed_fireball_can_target_the_last_remaining_rival() {
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("AS"), c("6H"), c("9D")], vec![c("KH"), c("7C")], vec![c("8S")], vec![c("10S")]],
        );
        assert_eq!(
            g.black_spell_target_count(HUMAN, BlackSpell::CursedFireball),
            2,
            "with two or more rivals alive Cursed Fireball still needs two targets"
        );
        assert_eq!(g.black_spell_targets(HUMAN, BlackSpell::CursedFireball).len(), 3);

        g.players[2].alive = false;
        g.players[3].alive = false;
        assert_eq!(g.alive_count(), 2);
        assert_eq!(
            g.black_spell_target_count(HUMAN, BlackSpell::CursedFireball),
            1,
            "with only one rival left Cursed Fireball needs one target"
        );
        assert!(g.black_spell_available(HUMAN, BlackSpell::CursedFireball));
        assert!(g.black_spell_available_for_pair(
            HUMAN,
            BlackSpell::CursedFireball,
            [0, 1]
        ));
        assert!(g.pair_color_has_spell(HUMAN, PairColor::Black));
        assert_eq!(
            g.black_spell_targets(HUMAN, BlackSpell::CursedFireball),
            vec![1]
        );

        // A two-target call is rejected when only one rival remains.
        g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1, 1], [0, 1]);
        assert_eq!(g.players[HUMAN].hand.len(), 4, "invalid target count spends nothing");
        assert_eq!(g.players[1].hp, MAX_HP);

        // One valid target resolves the blast once on the last rival.
        g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1], [0, 1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 1, "Fireball self-cost remains 1");
        assert_eq!(g.players[1].hp, MAX_HP - 2, "low-tier blast hits the last rival once");
        assert!(g.discard.contains(&c("3C")) && g.discard.contains(&c("AS")));
        assert_eq!(g.alive_count(), 2);
        assert_eq!(g.current, 1);
        assert_eq!(g.phase, Phase::AiTurn);

        // With three rivals alive, a lone target is still not enough.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("AS"), c("6H"), c("9D")], vec![c("KH"), c("7C")], vec![c("8S")], vec![c("10S")]],
        );
        g.players[3].alive = false;
        assert_eq!(
            g.black_spell_target_count(HUMAN, BlackSpell::CursedFireball),
            2
        );
        g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1], [0, 1]);
        assert_eq!(g.players[HUMAN].hand.len(), 4, "one target rejected with two rivals alive");
        assert_eq!(g.players[1].hp, MAX_HP);
    }

    #[test]
    fn non_face_partners_invoke_pair_magic() {
        // 3♣ + A♠ invokes Black Magic: pip sum 4 = low tier, so Cursed
        // Fireball deals 2 to each target and costs 1 self-damage.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("AS"), c("6H"), c("9D")], vec![c("KH"), c("7C")], vec![c("8S")], vec![c("10S")]],
        );
        let info = g.pair_info_for_indices(HUMAN, PairColor::Black, [0, 1]).unwrap();
        assert_eq!(info.pip_sum, 4);
        g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1, 2], [0, 1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 1, "pip 4 costs 1 HP");
        assert_eq!(g.players[1].hp, MAX_HP - 2, "low-tier Cursed Fireball deals 2");
        assert_eq!(g.players[2].hp, MAX_HP - 2);
        assert!(g.discard.contains(&c("3C")) && g.discard.contains(&c("AS")));
        assert!(g.players[HUMAN].hand.contains(&c("6H")) && g.players[HUMAN].hand.contains(&c("9D")));

        // 3♥ + 8♦ = 11 pips (mid tier): Fire Shield reflects +1.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3H"), c("8D"), c("KS"), c("QC")], vec![c("AS"), c("2C")], vec![c("7S")], vec![c("10S")]],
        );
        let info = g.pair_info_for_indices(HUMAN, PairColor::Red, [0, 1]).unwrap();
        assert_eq!(info.pip_sum, 11);
        g.play_red_pair(HUMAN, RedSpell::FireShield, [0, 1]);
        assert!(g.players[HUMAN].fire_shield);
        assert_eq!(g.players[HUMAN].fire_shield_bonus, 1);
        assert!(g.discard.contains(&c("3H")) && g.discard.contains(&c("8D")));
        assert!(g.players[HUMAN].hand.contains(&c("KS")) && g.players[HUMAN].hand.contains(&c("QC")));
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.awaiting = None;
        g.players[1].hand.insert(0, c("AD"));
        g.play_ace(1, 0, HUMAN);
        assert_eq!(g.players[HUMAN].hp, MAX_HP, "Fire Shield prevented the Fireball");
        assert_eq!(g.players[1].hp, MAX_HP - 3, "2 Fireball damage + 1 shield bonus reflected");
        assert!(!g.players[HUMAN].fire_shield);
        assert_eq!(g.players[HUMAN].fire_shield_bonus, 0);
    }

    #[test]
    fn chosen_pair_pips_scale_every_spell_and_reward_opposite_choices() {
        // Cursed Fireball: low 2 / mid 3 / high 4 per target, fixed 1 self-damage.
        for (hand, pair, expected) in [
            (vec![c("3C"), c("AS"), c("4C"), c("6C")], [0, 1], 2),
            (vec![c("3C"), c("7C"), c("4C"), c("6C")], [0, 1], 3),
            (vec![c("7C"), c("10S"), c("4C"), c("6C")], [0, 1], 4),
        ] {
            let mut g = table();
            deal(
                &mut g,
                [hand, vec![c("2H"), c("5H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
            );
            let info = g.pair_info_for_indices(HUMAN, PairColor::Black, pair).unwrap();
            g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1, 2], pair);
            assert_eq!(g.players[HUMAN].hp, MAX_HP - 1, "Fireball self-cost stays 1");
            assert_eq!(g.players[1].hp, MAX_HP - expected, "pip sum {}", info.pip_sum);
            assert_eq!(g.players[2].hp, MAX_HP - expected);
        }

        // Lesser Evil and Rogue's Heist: low pips cost 1, high pips cost 3.
        // In the same hand [3♣, A♠, 7♣, 10♠], the player chooses 4 or 17 pips.
        for (pair, expected_cost) in [([0, 1], 1), ([2, 3], 3)] {
            let mut g = table();
            deal(
                &mut g,
                [vec![c("3C"), c("AS"), c("7C"), c("10S")], vec![c("2H"), c("5H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
            );
            let info = g.pair_info_for_indices(HUMAN, PairColor::Black, pair).unwrap();
            let cost = pip_sum_damage(info.pip_sum);
            assert_eq!(cost, expected_cost);
            g.play_black_pair(HUMAN, BlackSpell::LesserEvil, &[1], pair);
            assert_eq!(g.players[HUMAN].hp, MAX_HP - expected_cost, "Lesser Evil self-cost");
            assert_eq!(g.players[1].hp, MAX_HP - 2, "Lesser Evil damage stays 2");
            assert!(g.discard.contains(&c(if pair == [0, 1] { "3C" } else { "7C" })));
            assert!(g.discard.contains(&c(if pair == [0, 1] { "AS" } else { "10S" })));
        }
        for (pair, expected_cost) in [([0, 1], 1), ([2, 3], 3)] {
            let mut g = table();
            deal(
                &mut g,
                [vec![c("3C"), c("AS"), c("7C"), c("10S")], vec![c("2H"), c("5H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
            );
            g.play_black_pair(HUMAN, BlackSpell::RoguesHeist, &[1], pair);
            assert_eq!(g.players[HUMAN].hp, MAX_HP - expected_cost, "Rogue's Heist self-cost");
            assert!(matches!(g.awaiting, Some(Await::Steal { target: 1, .. })));
        }

        // Mending Bubble: 3 / 4 / 5 HP by pip tier.
        for (hand, pair, expected_hp) in [
            (vec![c("3H"), c("AH"), c("4C"), c("6C")], [0, 1], 5),
            (vec![c("3H"), c("6H"), c("4C"), c("6C")], [0, 1], 6),
            (vec![c("7H"), c("10H"), c("4C"), c("6C")], [0, 1], 7),
        ] {
            let mut g = table();
            deal(
                &mut g,
                [hand, vec![c("2H"), c("5H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
            );
            g.players[HUMAN].hp = 2;
            g.play_red_pair(HUMAN, RedSpell::MendingBubble, pair);
            assert_eq!(g.players[HUMAN].hp, expected_hp);
        }

        // Fire Shield: bonus 0 / 1 / 2 reflected on top of the incoming damage.
        for (hand, pair, expected_reflect) in [
            (vec![c("3H"), c("AH"), c("4C"), c("6C")], [0, 1], 2),
            (vec![c("3H"), c("6H"), c("4C"), c("6C")], [0, 1], 3),
            (vec![c("7H"), c("10H"), c("4C"), c("6C")], [0, 1], 4),
        ] {
            let mut g = table();
            deal(
                &mut g,
                [hand, vec![c("AS"), c("2C")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
            );
            g.play_red_pair(HUMAN, RedSpell::FireShield, pair);
            g.current = 1;
            g.phase = Phase::AiTurn;
            g.awaiting = None;
            g.play_ace(1, 0, HUMAN);
            assert_eq!(g.players[HUMAN].hp, MAX_HP, "incoming Fireball prevented");
            assert_eq!(g.players[1].hp, MAX_HP - expected_reflect);
        }

        // Court Ward: untargetable and gains 0 / 1 / 2 Ward by pip tier.
        for (hand, pair, expected_ward) in [
            (vec![c("3H"), c("AH"), c("4C"), c("6C")], [0, 1], 0),
            (vec![c("3H"), c("6H"), c("4C"), c("6C")], [0, 1], 1),
            (vec![c("7H"), c("10H"), c("4C"), c("6C")], [0, 1], 2),
        ] {
            let mut g = table();
            deal(
                &mut g,
                [hand, vec![c("2H"), c("5H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
            );
            g.play_red_pair(HUMAN, RedSpell::CourtWard, pair);
            assert!(g.players[HUMAN].court_ward);
            assert_eq!(g.players[HUMAN].ward, expected_ward);
        }
    }

    #[test]
    fn eight_ward_absorbs_damage_and_stacks() {
        let mut g = table();
        deal(
            &mut g,
            [vec![c("8S"), c("8H"), c("AH"), c("4C")], vec![c("3C"), c("4D"), c("5D"), c("6D")], vec![c("7C"), c("9C"), c("10D"), c("JD")], vec![c("QC"), c("KD"), c("2D"), c("6S")]],
        );
        g.play_eight(HUMAN, 0);
        assert_eq!(g.players[HUMAN].ward, 3);
        assert_eq!(g.phase, Phase::AiTurn);
        // Back to human for a second ward.
        g.current = HUMAN;
        g.phase = Phase::HumanTurn;
        g.awaiting = None;
        g.play_eight(HUMAN, 0);
        assert_eq!(g.players[HUMAN].ward, 6);

        // Heat 1: each Fireball deals 3. First: 3 absorbed (3 ward left).
        g.heat = 1;
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.awaiting = None;
        g.players[1].hand.insert(0, c("AS"));
        g.play_ace(1, 0, HUMAN);
        assert_eq!(g.players[HUMAN].hp, MAX_HP);
        assert_eq!(g.players[HUMAN].ward, 3);
        // Second: the last 3 ward absorbs it all.
        g.players[1].hand.insert(0, c("AD"));
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.awaiting = None;
        g.play_ace(1, 0, HUMAN);
        assert_eq!(g.players[HUMAN].ward, 0);
        assert_eq!(g.players[HUMAN].hp, MAX_HP);
        // Third: full 3 damage gets through.
        g.players[1].hand.insert(0, c("AC"));
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.awaiting = None;
        g.play_ace(1, 0, HUMAN);
        assert_eq!(g.players[HUMAN].ward, 0);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 3);
    }

    #[test]
    fn ninth_wave_hits_all_and_scales_in_duel() {
        let mut g = table();
        deal(
            &mut g,
            [vec![c("9S"), c("AH"), c("4C"), c("5D")], vec![c("3C"), c("6D"), c("7D"), c("8D")], vec![c("10C"), c("JC"), c("QD"), c("KD")], vec![c("2D"), c("5C"), c("6C"), c("7C")]],
        );
        g.players[1].ward = 1;
        g.play_nine(HUMAN, 0);
        assert_eq!(g.players[1].hp, MAX_HP, "ward absorbs the 1 damage");
        assert_eq!(g.players[1].ward, 0);
        assert_eq!(g.players[2].hp, MAX_HP - 1);
        assert_eq!(g.players[3].hp, MAX_HP - 1);

        // Last rival standing: 2 damage, and Court Ward does not stop it.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("9S"), c("AH"), c("4C"), c("5D")], vec![c("3C"), c("6D"), c("7D"), c("8D")], vec![], vec![]],
        );
        g.players[2].alive = false;
        g.players[3].alive = false;
        g.players[1].court_ward = true;
        g.play_nine(HUMAN, 0);
        assert_eq!(g.players[1].hp, MAX_HP - 2);
        assert_eq!(g.phase, Phase::AiTurn);
        assert_eq!(g.current, 1);
    }

    #[test]
    fn duel_human_attacker_wins_loses_ties_and_cursed_queen_trumps() {
        // Win: K wager beats either 3 or 5.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("2H"), c("KS"), c("4D"), c("5C")], vec![c("3C"), c("5S")], vec![c("6D"), c("7D")], vec![c("8D"), c("9D")]],
        );
        g.play_two(HUMAN, 0, 1);
        let Some(Await::Wager { opponent: 1, cpu_wager, human_is_caster: true }) = g.awaiting.clone() else {
            panic!("expected wager prompt");
        };
        assert_eq!(g.phase, Phase::Resolving);
        let k_idx = g.players[HUMAN].hand.iter().position(|x| *x == c("KS")).unwrap();
        g.submit_wager(k_idx);
        assert_eq!(g.players[1].hp, MAX_HP - 2, "loser takes 2 damage");
        assert!(g.players[HUMAN].hand.contains(&c("KS")), "winner keeps the wager");
        assert!(!g.players[1].hand.contains(&cpu_wager), "loser discards the wager");
        assert_eq!(g.players[1].hand.len(), 2, "one kept card + next turn's draw");
        assert_eq!(g.players[HUMAN].hp, MAX_HP);
        let log = log_text(&g);
        assert!(log.contains("You wager King's Hex (King of Spades); Morvan wagers"), "reveal logged: {log}");
        assert!(g.ai_memory[1].known.get(&HUMAN).map(|v| v.contains(&c("KS"))).unwrap_or(false));
        assert!(g.human_notes.get(&1).map(|v| !v.contains(&cpu_wager)).unwrap_or(true), "loser's wager is gone, not held");

        // Lose: wager a 4 into a lone Joker.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("2H"), c("KS"), c("4D"), c("5C")], vec![joker(0)], vec![c("6D"), c("7D")], vec![c("8D"), c("9D")]],
        );
        g.play_two(HUMAN, 0, 1);
        let low_idx = g.players[HUMAN].hand.iter().position(|x| *x == c("4D")).unwrap();
        g.submit_wager(low_idx);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 2);
        assert_eq!(g.players[1].hp, MAX_HP);
        assert!(g.players[1].hand.contains(&joker(0)), "Joker beats the 4");
        assert!(g.players[HUMAN].hand.contains(&c("KS")), "unwagered cards stay");
        assert!(!g.players[HUMAN].hand.contains(&c("4D")));
        assert!(g.human_notes.get(&1).map(|v| v.contains(&joker(0))).unwrap_or(false), "winner's wager is revealed as held");

        // Tie: K vs K, both keep, no damage.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("2H"), c("KS"), c("4D"), c("5C")], vec![c("KH")], vec![c("6D"), c("7D")], vec![c("8D"), c("9D")]],
        );
        g.play_two(HUMAN, 0, 1);
        let k_idx = g.players[HUMAN].hand.iter().position(|x| *x == c("KS")).unwrap();
        g.submit_wager(k_idx);
        assert_eq!(g.players[1].hp, MAX_HP);
        assert_eq!(g.players[HUMAN].hp, MAX_HP);
        assert!(g.players[1].hand.contains(&c("KH")));
        assert!(log_text(&g).contains("tie the duel"));

        // Cursed Queen as a wager cannot lose and stays in hand.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("2H"), c("QS"), c("4D"), c("5C")], vec![c("KH"), c("3C")], vec![c("6D"), c("7D")], vec![c("8D"), c("9D")]],
        );
        g.play_two(HUMAN, 0, 1);
        let q_idx = g.players[HUMAN].hand.iter().position(|x| *x == c("QS")).unwrap();
        g.submit_wager(q_idx);
        assert_eq!(g.players[1].hp, MAX_HP - 2);
        assert!(g.players[HUMAN].hand.contains(&c("QS")));
        assert!(g.players[HUMAN].alive);
    }

    #[test]
    fn ai_initiated_duel_waits_for_human_wager() {
        let mut g = table();
        deal(
            &mut g,
            [vec![c("KS"), c("4D"), c("5C")], vec![c("2S"), c("AH"), c("3C")], vec![c("6D"), c("7D")], vec![c("8D"), c("9D")]],
        );
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_two(1, 0, HUMAN);
        let Some(Await::Wager { opponent, cpu_wager, human_is_caster }) = g.awaiting.clone() else {
            panic!("expected wager prompt, got {:?}", g.awaiting);
        };
        assert_eq!(opponent, 1);
        assert!(!human_is_caster);
        assert_eq!(cpu_wager, c("3C"), "Morvan wagers his least valuable card (3 of Clubs)");
        let k_idx = g.players[HUMAN].hand.iter().position(|x| *x == c("KS")).unwrap();
        g.submit_wager(k_idx);
        assert_eq!(g.players[1].hp, MAX_HP - 2, "human's King beats Morvan's 3 of Clubs");
        assert_eq!(g.players[HUMAN].hp, MAX_HP);
        assert!(g.players[1].hand.contains(&c("AH")), "Morvan keeps his Ace");
    }

    #[test]
    fn jack_guess_hit_miss_and_cursed_queen_curse() {
        // Hit: discard Seven of Hearts + 2 damage.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("JS"), c("4D"), c("5C")], vec![c("7H"), c("3C"), c("6D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_court(HUMAN, 0, Some(1), Some(Guess::Seven));
        assert_eq!(g.players[1].hp, MAX_HP - 2);
        assert!(!g.players[1].hand.contains(&c("7H")));
        assert!(g.discard.contains(&c("7H")));
        assert!(log_text(&g).contains("You guessed right! Morvan discards Seven of Hearts."));

        // Miss: no damage, nothing discarded from the target.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("JS"), c("4D"), c("5C")], vec![c("7H"), c("3C"), c("6D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.players[1].hp = 6;
        g.play_court(HUMAN, 0, Some(1), Some(Guess::King));
        assert_eq!(g.players[HUMAN].hp, MAX_HP);
        assert_eq!(g.players[1].hp, 6);
        assert!(g.players[1].hand.contains(&c("7H")));
        let log = log_text(&g);
        assert!(log.contains("You guessed wrong! Morvan holds no King."));
        assert!(!log.contains("Fool's Revenge"));

        // Cursed Queen guessed exactly: discarded, curse eliminates the holder.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("JS"), c("4D"), c("5C")], vec![c("QS"), c("3C"), c("6D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_court(HUMAN, 0, Some(1), Some(Guess::CursedQueen));
        assert!(!g.players[1].alive, "Cursed Queen forced out eliminates its holder");
        assert_eq!(g.phase, Phase::AiTurn);
        assert_eq!(g.current, 2, "dead Morvan is skipped");
        assert!(log_text(&g).contains("Cursed Queen was forced out by Jack's Guess"));

        // Guess Queen does NOT catch Cursed Queen.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("JS"), c("4D"), c("5C")], vec![c("QS"), c("3C"), c("6D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_court(HUMAN, 0, Some(1), Some(Guess::Queen));
        assert!(g.players[1].alive);
        assert!(g.players[1].hand.contains(&c("QS")));
        assert_eq!(g.players[HUMAN].hp, MAX_HP, "wrong guess: Queen does not match Cursed Queen");

        // Guess Jack catches any Jack held by the target.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("JS"), c("4D"), c("5C")], vec![c("JH"), c("3C"), c("6D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_court(HUMAN, 0, Some(1), Some(Guess::Jack));
        assert_eq!(g.players[1].hp, MAX_HP - 2);
        assert!(!g.players[1].hand.contains(&c("JH")));
        assert!(g.discard.contains(&c("JH")));
        assert!(log_text(&g).contains("You guessed right! Morvan discards Jack's Vow (Jack of Hearts)."));
    }

    #[test]
    fn queen_gaze_reveals_whole_hand_and_ai_peeks_stay_secret() {
        let mut g = table();
        deal(
            &mut g,
            [
                vec![c("QD"), c("4D"), c("5C")],
                vec![c("KH"), c("3C"), c("6D"), c("QS")],
                vec![c("8D"), c("9D")],
                vec![c("10D"), c("2S")],
            ],
        );
        let morvan_hand = g.players[1].hand.clone();
        g.play_court(HUMAN, 0, Some(1), None);
        let Some(Await::Reveal { cards, .. }) = g.awaiting.clone() else {
            panic!("expected reveal");
        };
        assert_eq!(cards, morvan_hand);
        assert_eq!(g.human_notes.get(&1).cloned().unwrap_or_default(), morvan_hand);
        g.ack_reveal();
        assert!(g.awaiting.is_none());
        assert_eq!(g.phase, Phase::AiTurn);

        // AI Morvan peeks at AI Selene with Queen of Diamonds: memory updated,
        // log hides the cards.
        let mut g = table();
        deal(
            &mut g,
            [
                vec![c("4H"), c("5C")],
                vec![c("QD"), c("3C"), c("6D")],
                vec![c("KH"), c("8D"), c("9D")],
                vec![c("10D"), c("2S")],
            ],
        );
        let selene_hand = g.players[2].hand.clone();
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_court(1, 0, Some(2), None);
        assert_eq!(g.cards_known_by(1, 2), selene_hand);
        assert!(g.human_notes.is_empty());
        let log = log_text(&g);
        assert!(log.contains("Morvan secretly studies Selene's hand."));
        assert!(!log.contains("King of Hearts"), "peek cards must not leak: {log}");
    }

    #[test]
    fn reclaim_draws_two_bottoms_one_and_buries_cursed_queen_safely() {
        let mut g = table();
        deal(
            &mut g,
            [vec![c("10H"), c("QS"), c("6S"), c("4D")], vec![c("3C"), c("5C"), c("7C")], vec![c("8C"), c("9C")], vec![c("JC"), c("QC")]],
        );
        let deck_len = g.deck.len();
        let top_two: Vec<Card> = g.deck.iter().take(2).copied().collect();
        g.play_ten(HUMAN, 0);
        assert!(matches!(g.awaiting, Some(Await::Bottom { count: 1 })));
        assert_eq!(g.players[HUMAN].hand.len(), 5, "3 kept + 2 drawn");
        assert!(g.players[HUMAN].hand.contains(&top_two[0]));
        assert!(g.players[HUMAN].hand.contains(&top_two[1]));
        assert_eq!(g.deck.len(), deck_len - 2);
        let q_idx = g.players[HUMAN].hand.iter().position(|x| *x == c("QS")).unwrap();
        g.submit_bottom(&[q_idx]);
        assert_eq!(g.players[HUMAN].hand.len(), 4);
        assert_eq!(g.deck.back(), Some(&c("QS")), "Cursed Queen goes to the bottom of the deck");
        assert!(!g.discard.contains(&c("QS")));
        assert!(g.players[HUMAN].alive, "bottoming Cursed Queen is safe");
        assert!(log_text(&g).contains("You place Cursed Queen (Queen of Spades) on the bottom of the deck."));
    }

    #[test]
    fn king_gift_between_ais_is_secret_and_swaps_lowest_cards() {
        let mut g = table();
        deal(
            &mut g,
            [
                vec![c("AS"), c("4D"), c("5C")],
                vec![c("KH"), c("4H"), c("8C"), c("9S")],
                vec![c("KD"), c("3D"), c("7H"), joker(1)],
                vec![c("AD"), c("10D"), c("6D")],
            ],
        );
        g.human_notes.insert(2, vec![c("KD"), c("3D")]);
        g.ai_memory[1].known.insert(2, vec![c("KD")]);
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_court(1, 0, Some(2), None);
        // Both gifts were chosen: Morvan gives 4♥ (lowest), Selene gives 3♦.
        assert!(g.players[2].hand.contains(&c("4H")));
        assert!(g.players[1].hand.contains(&c("3D")));
        assert!(!g.players[1].hand.contains(&c("4H")));
        assert!(!g.players[2].hand.contains(&c("3D")));
        let log = log_text(&g);
        assert!(log.contains("Morvan and Selene exchange cards in secret under a King's Gift."));
        assert!(!log.contains("4 of Hearts") && !log.contains("3 of Diamonds"), "gift cards stay secret: {log}");
        assert!(!g.human_notes.contains_key(&2), "observer loses track after a secret exchange");
        assert!(!g.ai_memory[3].known.contains_key(&2), "third-party AI also loses track");
    }

    #[test]
    fn king_gift_with_human_updates_notes_and_can_dump_cursed_queen_q() {
        let mut g = table();
        deal(
            &mut g,
            [
                vec![c("KH"), c("QS"), c("4D"), c("5C")],
                vec![c("9H"), c("3C"), c("4C"), c("6D")],
                vec![c("8D"), c("9D")],
                vec![c("10D"), c("QD")],
            ],
        );
        g.play_court(HUMAN, 0, Some(1), None);
        assert!(matches!(g.awaiting, Some(Await::KingGift { opponent: 1, human_is_caster: true, .. })));
        let q_idx = g.players[HUMAN].hand.iter().position(|x| *x == c("QS")).unwrap();
        g.submit_king_gift(q_idx);
        assert!(g.players[HUMAN].alive, "gifting Cursed Queen is safe");
        assert!(g.players[1].hand.contains(&c("QS")));
        assert!(!g.players[HUMAN].hand.contains(&c("QS")));
        assert!(g.human_notes.get(&1).map(|v| v.contains(&c("QS"))).unwrap_or(false), "human knows what they gave away");
        assert_eq!(g.human_notes.get(&1).map(|v| v.len()), Some(1), "Morvan gave 3♣ (his lowest)");
        assert!(g.players[HUMAN].hand.contains(&c("3C")));
        let log = log_text(&g);
        assert!(log.contains("You give Cursed Queen (Queen of Spades) to Morvan; Morvan gives you Three of Clubs in the King's Gift."), "log was: {log}");
    }

    #[test]
    fn plunder_human_steals_and_ai_thief_sees_whole_hand() {
        // Human casts Rogue's Heist with 3♣ + 4♣ (pip 7 = 1 self-damage).
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("4C"), c("5D"), c("6D"), c("7D")], vec![c("KH"), joker(0), c("3S"), c("9S")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_black_pair(HUMAN, BlackSpell::RoguesHeist, &[1], [0, 1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 1, "pip 7 costs 1 HP");
        let Some(Await::Steal { target, cards, .. }) = g.awaiting.clone() else {
            panic!("expected steal prompt, got {:?}", g.awaiting);
        };
        assert_eq!(target, 1);
        assert_eq!(cards.len(), 4);
        let joker_idx = cards.iter().position(|x| x.is_joker()).unwrap();
        let hand_before: Vec<Card> = g.players[1].hand.clone();
        g.submit_steal(joker_idx);
        assert!(g.players[HUMAN].hand.contains(&joker(0)));
        assert!(!g.players[1].hand.contains(&joker(0)));
        // Morvan's remaining three kept cards, then his next-turn draw.
        let kept: Vec<Card> = hand_before.into_iter().filter(|x| *x != joker(0)).collect();
        assert_eq!(kept.len(), 3);
        assert!(kept.iter().all(|x| g.players[1].hand.contains(x)));
        assert_eq!(g.players[1].hand.len(), 4, "3 kept + next turn's draw");
        let mut notes = g.human_notes.get(&1).cloned().unwrap_or_default();
        notes.sort_by_key(|x| x.id);
        let mut remaining_sorted = kept.clone();
        remaining_sorted.sort_by_key(|x| x.id);
        assert_eq!(notes, remaining_sorted, "thief knows the victim's remaining hand");

        // AI Morvan casts Rogue's Heist on the human: he sees the hand and takes
        // the best card (Ace of Spades), and the human learns he holds it.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("AS"), c("2H"), c("4D"), c("9C")], vec![c("3C"), c("4C"), c("5D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_black_pair(1, BlackSpell::RoguesHeist, &[HUMAN], [0, 1]);
        assert!(!g.players[HUMAN].hand.contains(&c("AS")));
        assert!(g.players[1].hand.contains(&c("AS")));
        assert_eq!(g.players[1].hp, MAX_HP - 1);
        assert_eq!(g.human_notes.get(&1).cloned().unwrap_or_default(), vec![c("AS")]);
        assert!(log_text(&g).contains("Morvan plunders Ace of Spades from your hand!"));
        assert_eq!(g.cards_known_by(1, HUMAN).len(), 3, "AI thief memorises the remaining hand");

        // AI vs AI: the log hides the stolen card.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("AS"), c("2H"), c("4D")], vec![c("3C"), c("4C"), c("5D")], vec![c("KH"), c("9D"), c("6D")], vec![c("10D"), c("QD"), c("7D")]],
        );
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_black_pair(1, BlackSpell::RoguesHeist, &[2], [0, 1]);
        assert!(g.players[1].hand.contains(&c("9D")), "AI steals the most valuable card (9♦)");
        assert!(!g.players[2].hand.contains(&c("9D")));
        let log = log_text(&g);
        assert!(log.contains("Morvan plunders a card from Selene's hand in secret."));
        assert!(!log.contains("9 of Diamonds"), "stolen card must not leak: {log}");
        assert!(!g.human_notes.contains_key(&2));
        assert_eq!(g.cards_known_by(1, 2).len(), 2);
    }

    #[test]
    fn cursed_queen_cannot_be_played_and_lesser_evil_punishes_holders() {
        let mut g = table();
        deal(
            &mut g,
            [vec![c("QS"), c("4D"), c("5C"), c("6H")], vec![c("3C"), c("5D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        let q_idx = g.players[HUMAN].hand.iter().position(|x| *x == c("QS")).unwrap();
        assert!(!g.card_action_available(HUMAN, q_idx), "Cursed Queen is unplayable");
        assert_eq!(g.card_action_available(HUMAN, 1), true, "other cards are playable");

        // Lesser Evil strips the highest card; Cursed Queen is highest and triggers the curse.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("4C"), c("5D"), c("6D")], vec![c("QS"), c("9S"), c("8H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_black_pair(HUMAN, BlackSpell::LesserEvil, &[1], [0, 1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 1, "pip 7 costs 1 HP");
        assert!(!g.players[1].alive, "Cursed Queen forced out by Lesser Evil eliminates its holder");
        assert!(g.discard.contains(&c("QS")));
        assert_eq!(g.phase, Phase::AiTurn);
        assert_eq!(g.current, 2);

        // Without Cursed Queen: strips the highest card (Joker) and deals 3 damage.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("4C"), c("5D"), c("6D")], vec![c("2H"), joker(0), c("8H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_black_pair(HUMAN, BlackSpell::LesserEvil, &[1], [0, 1]);
        assert!(g.players[1].alive);
        assert_eq!(g.players[1].hp, MAX_HP - 2);
        assert!(!g.players[1].hand.contains(&joker(0)));
        assert!(g.discard.contains(&joker(0)));
    }

    #[test]
    fn black_magic_cursed_fireball_resolves_even_if_caster_falls_and_heat_adds_damage() {
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("4C"), c("5D"), c("6D")], vec![c("2H"), c("5H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
        );
        g.heat = 1;
        g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1, 2], [0, 1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 1, "Cursed Fireball costs 1 self-damage");
        assert_eq!(g.players[1].hp, MAX_HP - 3, "low-tier blast 2 + heat 1");
        assert_eq!(g.players[2].hp, MAX_HP - 3);

        // Caster at 1 HP falls to the self-damage, but both blasts still land.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("4C"), c("5D"), c("6D")], vec![c("2H"), c("5H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
        );
        g.players[HUMAN].hp = 1;
        g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1, 2], [0, 1]);
        assert!(!g.players[HUMAN].alive);
        assert_eq!(g.players[1].hp, MAX_HP - 2);
        assert_eq!(g.players[2].hp, MAX_HP - 2);
        assert_eq!(g.phase, Phase::AiTurn);
        assert_eq!(g.current, 1);

        // Fire Shield reflects a Cursed Fireball blast back at the caster.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("4C"), c("5D"), c("6D")], vec![c("2H"), c("5H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
        );
        g.players[1].fire_shield = true;
        g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1, 2], [0, 1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 1 - 2, "1 self-damage + reflected 2");
        assert_eq!(g.players[1].hp, MAX_HP);
        assert!(!g.players[1].fire_shield, "Fire Shield is consumed");
        assert_eq!(g.players[2].hp, MAX_HP - 2);
    }

    #[test]
    fn red_magic_protection_effects_and_stacking() {
        // Fire Shield reflects a Fireball and is consumed.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3H"), c("4H"), c("5D"), c("6D")], vec![c("AS"), c("2H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
        );
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_red_pair(HUMAN, RedSpell::FireShield, [0, 1]);
        assert!(g.players[HUMAN].fire_shield);
        // It is still Morvan's turn; give him an Ace and fire at the human.
        g.players[1].hand.insert(0, c("AD"));
        g.play_ace(1, 0, HUMAN);
        assert_eq!(g.players[HUMAN].hp, MAX_HP, "Fireball was prevented");
        assert_eq!(g.players[1].hp, MAX_HP - 2, "and reflected for 2");
        assert!(!g.players[HUMAN].fire_shield);
        assert!(log_text(&g).contains("Fire Shield flares around You!"));

        // Mending Bubble heals 3 at low pips (4–8), capped at 10.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3H"), c("4H"), c("5D"), c("6D")], vec![c("2H"), c("2C")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
        );
        g.players[HUMAN].hp = 3;
        g.play_red_pair(HUMAN, RedSpell::MendingBubble, [0, 1]);
        assert_eq!(g.players[HUMAN].hp, 6);
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3H"), c("4H"), c("5D"), c("6D")], vec![c("2H"), c("2C")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
        );
        g.players[HUMAN].hp = 8;
        g.play_red_pair(HUMAN, RedSpell::MendingBubble, [0, 1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP);

        // Court Ward blocks all targeting until the human's next turn.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3H"), c("4H"), c("5D"), c("6D")], vec![c("AS"), c("2C")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
        );
        g.play_red_pair(HUMAN, RedSpell::CourtWard, [0, 1]);
        assert!(g.players[HUMAN].court_ward);
        assert_eq!(g.players[HUMAN].ward, 0, "low pips add no Ward");
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.awaiting = None;
        assert!(!g.target_allowed(1, HUMAN, TargetKind::Fireball));
        assert!(!g.target_allowed(1, HUMAN, TargetKind::Duel));
        assert!(g.valid_targets(1, TargetKind::Fireball).is_empty() || !g.valid_targets(1, TargetKind::Fireball).contains(&HUMAN));
        // Expires at the start of the human's next turn: Azrael finishes his
        // action, so play passes to the human and begin_turn(HUMAN) runs.
        g.current = 3;
        g.phase = Phase::AiTurn;
        g.awaiting = None;
        g.finish_action();
        assert_eq!(g.current, HUMAN);
        assert!(!g.players[HUMAN].court_ward);
        // Court Ward does not stop the Ninth Wave.
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.awaiting = None;
        g.players[1].hand = vec![c("9S"), c("2C")];
        g.players[HUMAN].court_ward = true;
        g.players[HUMAN].ward = 0;
        let hp_before = g.players[HUMAN].hp;
        g.play_nine(1, 0);
        assert_eq!(g.players[HUMAN].hp, hp_before - 1);
    }

    #[test]
    fn rising_stakes_rise_when_deck_reburns_and_boost_card_damage() {
        let mut g = table();
        deal(
            &mut g,
            [vec![c("AS"), c("AD"), c("4D"), c("5C")], vec![c("3C"), c("5D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
        );
        // Empty the deck and put a few cards in the discard pile.
        g.deck.clear();
        g.discard = vec![c("2S"), c("2D"), c("3H"), c("4H"), c("6H"), c("7H")];
        g.players[1].hand = vec![c("3C"), c("5D")];
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.players[1].hand.insert(0, c("2S")); // no clash: discard has 2S? avoid duplicate
        g.discard.retain(|x| *x != c("2S"));
        g.players[1].hand[0] = c("AH");
        g.play_ace(1, 0, HUMAN);
        // The Fireball landed before the stakes rose; drawing for the next turn
        // rebuilt the deck from the discard pile.
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 2, "Fireball 2 before the stakes rose");
        assert_eq!(g.heat, 1);
        let log = log_text(&g);
        assert!(log.contains("The deck is reborn from the discard pile! RISING STAKES 1"));
        assert_eq!(g.card_damage(FIREBALL_DAMAGE), 3);
        g.heat = 2;
        assert_eq!(g.card_damage(FIREBALL_DAMAGE), 4);
    }

    #[test]
    fn empty_hand_draws_a_safety_card_after_acting() {
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3H"), c("4H")], vec![c("2C"), c("5D"), c("6D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD"), c("JD")]],
        );
        g.play_red_pair(HUMAN, RedSpell::CourtWard, [0, 1]);
        assert_eq!(g.players[HUMAN].hand.len(), 1, "empty hand after the pair drew one fresh card");
        assert_eq!(g.phase, Phase::AiTurn);
        assert!(log_text(&g).contains("You have an empty hand and draw a fresh card."));
    }

    #[test]
    fn end_conditions_sole_survivor_and_everyone_fell() {
        // Sole survivor via Fireball.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("AS"), c("4D"), c("5C")], vec![c("2H"), c("5D")], vec![], vec![]],
        );
        g.players[1].hp = 2;
        g.players[2].alive = false;
        g.players[3].alive = false;
        g.play_ace(HUMAN, 0, 1);
        assert_eq!(g.phase, Phase::GameOver);
        assert_eq!(g.end_reason, Some(EndReason::SoleSurvivor));
        assert_eq!(g.winners, vec![HUMAN]);
        assert!(log_text(&g).contains("win the ritual!"));

        // Everyone falls: human at 2 HP casts Lesser Evil with a 12+ pip black
        // pair (3 self-damage) while the last rival holds Cursed Queen.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("6C"), c("7C"), c("5D")], vec![c("QS"), c("2H")], vec![], vec![]],
        );
        g.players[HUMAN].hp = 2;
        // Only one rival alive? Keep 3 alive so the turn does not end early:
        // give Selene and Azrael no cards but alive flags.
        g.play_black_pair(HUMAN, BlackSpell::LesserEvil, &[1], [0, 1]);
        assert!(!g.players[HUMAN].alive, "3 self-damage knocks out a 2 HP caster");
        assert!(!g.players[1].alive, "Cursed Queen curse knocks out the target");
        // Selene is still alive → not everyone fell; next turn belongs to her.
        assert_eq!(g.alive_count(), 2);
        assert_eq!(g.current, 2);

        // Truly everyone falls: Selene also at 0 but alive flag still true? Use
        // a two-player table via direct elimination of the bystanders.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("6C"), c("7C"), c("5D")], vec![c("QS"), c("2H")], vec![c("8D")], vec![c("9D")]],
        );
        g.players[2].alive = false;
        g.players[3].alive = false;
        g.players[HUMAN].hp = 2;
        g.play_black_pair(HUMAN, BlackSpell::LesserEvil, &[1], [0, 1]);
        assert_eq!(g.phase, Phase::GameOver);
        assert_eq!(g.end_reason, Some(EndReason::EveryoneFell));
        assert!(g.winners.is_empty());
        assert!(log_text(&g).contains("The darkness takes everyone."));
    }

    #[test]
    fn joker_copies_basic_spells_and_pairs_with_a_low_card() {
        // Copy Ace
        let mut g = table();
        deal(
            &mut g,
            [vec![joker(0), c("4D"), c("5C")], vec![c("2H"), c("5D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_joker_copy(HUMAN, 0, CopySpell::Ace, Some(1));
        assert_eq!(g.players[1].hp, MAX_HP - 2);
        assert!(g.discard.contains(&joker(0)));

        // Copy Two → duel prompt
        let mut g = table();
        deal(
            &mut g,
            [vec![joker(0), c("KS"), c("5C")], vec![c("2H"), c("5D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_joker_copy(HUMAN, 0, CopySpell::Two, Some(1));
        assert!(matches!(g.awaiting, Some(Await::Wager { .. })));
        g.submit_wager(0); // K♠
        assert_eq!(g.players[1].hp, MAX_HP - 2);

        // Copy Eight
        let mut g = table();
        deal(
            &mut g,
            [vec![joker(0), c("4D"), c("5C")], vec![c("2H"), c("5D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_joker_copy(HUMAN, 0, CopySpell::Eight, None);
        assert_eq!(g.players[HUMAN].ward, 3);
        assert_eq!(g.phase, Phase::AiTurn);

        // Copy Nine
        let mut g = table();
        deal(
            &mut g,
            [vec![joker(0), c("4D"), c("5C")], vec![c("2H"), c("5D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_joker_copy(HUMAN, 0, CopySpell::Nine, None);
        assert_eq!(g.players[1].hp, MAX_HP - 1);
        assert_eq!(g.players[2].hp, MAX_HP - 1);
        assert_eq!(g.players[3].hp, MAX_HP - 1);

        // Copy Ten → reclaim awaits bottom
        let mut g = table();
        deal(
            &mut g,
            [vec![joker(0), c("4D"), c("5C")], vec![c("2H"), c("5D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.play_joker_copy(HUMAN, 0, CopySpell::Ten, None);
        assert!(matches!(g.awaiting, Some(Await::Bottom { count: 1 })));
        assert_eq!(g.players[HUMAN].hand.len(), 4);

        // Copy Stoke
        let mut g = table();
        deal(
            &mut g,
            [vec![joker(0), c("4D"), c("5C")], vec![c("7H"), c("5D")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        let before = g.players[HUMAN].hand.len();
        g.play_joker_copy(HUMAN, 0, CopySpell::Stoke, None);
        assert_eq!(g.players[HUMAN].hand.len(), before, "Joker discarded, one card drawn");
        assert!(g.discard.contains(&joker(0)));
        assert_eq!(g.phase, Phase::HumanTurn, "borrowed Stoke is a free action");
        assert_eq!(g.current, HUMAN);
        // The drawn Ace (top of the undealt deck) can still be played this turn.
        let ace_idx = g.players[HUMAN].hand.iter().position(|x| *x == c("AS")).unwrap();
        g.play_ace(HUMAN, ace_idx, 1);
        assert_eq!(g.players[1].hp, MAX_HP - 2);
        assert_eq!(g.phase, Phase::AiTurn);

        // Pair Joker with a single black low: pip = low + 3 for that colour.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), joker(0), c("5H"), c("9D")], vec![c("2H"), c("5D")], vec![c("8D"), c("9S")], vec![c("10D"), c("QD"), c("JD")]],
        );
        let info = g.pair_info_for(HUMAN, PairColor::Black).unwrap();
        assert_eq!(info.indices, [0, 1], "3♣ + Joker");
        assert_eq!(info.pip_sum, 6);
        // Red now offers both 5♥ + Joker (8 pips) and 5♥ + 9♦ (14 pips).
        let red = g.pair_infos_for(HUMAN, PairColor::Red);
        assert!(red.iter().any(|p| p.indices == [1, 2] && p.pip_sum == 8));
        assert!(red.iter().any(|p| p.indices == [2, 3] && p.pip_sum == 14));
        g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1, 2], [0, 1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 1, "pip 6 costs 1 HP");
        assert_eq!(g.players[1].hp, MAX_HP - 2, "low-tier Cursed Fireball deals 2");
        assert_eq!(g.players[2].hp, MAX_HP - 2);
        assert!(g.discard.contains(&joker(0)) && g.discard.contains(&c("3C")));
        assert!(g.players[HUMAN].hand.contains(&c("5H")) && g.players[HUMAN].hand.contains(&c("9D")));
    }

    #[test]
    fn ward_absorbs_self_damage_costs_and_fire_shield_does_not_reflect_them() {
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("4C"), c("JS"), c("5D")], vec![c("KH"), c("5H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.players[HUMAN].ward = 2;
        g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1, 2], [0, 1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP, "Ward paid the 1 HP Cursed Fireball cost");
        assert_eq!(g.players[HUMAN].ward, 1);

        // Fire Shield does not reflect black-magic self-costs.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("4C"), c("JS"), c("5D")], vec![c("KH"), c("5H")], vec![c("8D"), c("9D")], vec![c("10D"), c("QD")]],
        );
        g.players[HUMAN].fire_shield = true;
        g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1, 2], [0, 1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 1, "self-cost is not reflected");
        assert_eq!(g.players[1].hp, MAX_HP - 2, "Fire Shield did not add reflection damage");
        assert_eq!(g.players[2].hp, MAX_HP - 2);
        assert!(g.players[HUMAN].fire_shield, "Fire Shield still waits for a rival's card");
    }

    #[test]
    fn every_court_card_is_unique() {
        assert_eq!(CourtCard::ALL.len(), 12);
        let mut names = HashSet::new();
        let mut descs = HashSet::new();
        let mut cards = HashSet::new();
        for court in CourtCard::ALL {
            assert!(names.insert(court.name()), "duplicate name {}", court.name());
            assert!(descs.insert(court.description()), "duplicate description {}", court.name());
            let c = court.card();
            assert!(cards.insert(c.id), "duplicate card for {}", court.name());
            assert_eq!(c.court(), Some(court));
            assert_eq!(c.rank, court.rank());
            assert_eq!(c.suit, Some(court.suit()));
            assert!(c.name().starts_with(court.name()));
            assert!(court.description().len() > 40, "{} needs real rules text", court.name());
        }
        // Only Cursed Queen is unplayable; every other court card is playable
        // in a fresh four-player table with a stocked rival hand.
        let mut g = table();
        let all_others: Vec<Card> = CourtCard::ALL
            .into_iter()
            .filter(|c| *c != CourtCard::QueenOfSpades)
            .map(|c| c.card())
            .collect();
        g.players[1].hand = vec![c("4C"), c("5C")];
        for &card in &all_others {
            g.current = HUMAN;
            g.phase = Phase::HumanTurn;
            g.awaiting = None;
            g.players[HUMAN].hand = vec![card];
            let avail = g.card_action_available(HUMAN, 0);
            if card.court() == Some(CourtCard::KingOfHearts) {
                assert!(!avail, "King's Gift needs a partner in hand");
                g.players[HUMAN].hand = vec![card, c("4D")];
                assert!(g.card_action_available(HUMAN, 0));
            } else {
                assert!(avail, "{} should be selectable", card.name());
            }
        }
        g.players[HUMAN].hand = vec![c("QS")];
        g.players[HUMAN].alive = true;
        assert!(!g.card_action_available(HUMAN, 0));
        // Joker only copies the six basic spells.
        assert_eq!(CopySpell::ALL.len(), 6);
        assert!(CopySpell::ALL.iter().all(|s| s.name().contains("·")));
        // Guess still names ranks, with Cursed Queen and Joker as their own guesses.
        assert!(Guess::CursedQueen.matches(c("QS")));
        assert!(!Guess::Queen.matches(c("QS")));
        assert!(Guess::Queen.matches(c("QH")));
        assert!(Guess::Queen.matches(c("QC")));
        assert!(Guess::King.matches(c("KC")));
        assert!(Guess::Jack.matches(c("JS")));
        assert!(Guess::Jack.matches(c("JH")));
        assert!(Guess::Jack.matches(c("JD")));
        assert!(Guess::Jack.matches(c("JC")));
        assert!(!Guess::Jack.matches(c("QS")));
        assert_eq!(Guess::from_rank(Rank::Jack), Some(Guess::Jack));
    }

    #[test]
    fn vow_windfall_mercy_and_standard() {
        // J♥ Jack's Vow: heal 2 (capped at 10) and gain 2 Ward.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("JH"), c("4C")], vec![c("3C")], vec![c("5D")], vec![c("6D")]],
        );
        g.players[HUMAN].hp = 7;
        g.play_court(HUMAN, 0, None, None);
        assert_eq!(g.players[HUMAN].hp, 9);
        assert_eq!(g.players[HUMAN].ward, 2);
        assert!(log_text(&g).contains("Jack's Vow"));

        let mut g = table();
        deal(
            &mut g,
            [vec![c("JH"), c("4C")], vec![c("3C")], vec![c("5D")], vec![c("6D")]],
        );
        g.players[HUMAN].hp = 9;
        g.play_court(HUMAN, 0, None, None);
        assert_eq!(g.players[HUMAN].hp, MAX_HP, "healing caps at 10");
        assert_eq!(g.players[HUMAN].ward, 2);

        // J♦ Jack's Windfall: draw 2 cards.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("JD"), c("4C")], vec![c("3C")], vec![c("5D")], vec![c("6D")]],
        );
        g.deck.clear();
        g.deck.push_back(c("AS"));
        g.deck.push_back(c("KS"));
        g.deck.push_back(c("2C"));
        g.play_court(HUMAN, 0, None, None);
        assert!(g.players[HUMAN].hand.contains(&c("AS")));
        assert!(g.players[HUMAN].hand.contains(&c("KS")));
        assert_eq!(g.players[HUMAN].hand.len(), 3, "kept 4♣ + 2 drawn");
        assert!(g.discard.contains(&c("JD")), "Windfall itself is in the discard pile");

        // Q♥ Queen's Mercy: self +5, every living rival +1, capped at 10.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("QH"), c("4C")], vec![c("3C")], vec![c("5D")], vec![c("6D")]],
        );
        g.players[HUMAN].hp = 4;
        g.players[1].hp = 8;
        g.players[2].hp = 10;
        g.players[3].alive = false;
        g.players[3].hp = 4;
        g.play_court(HUMAN, 0, None, None);
        assert_eq!(g.players[HUMAN].hp, 9, "restores 5 HP");
        assert_eq!(g.players[1].hp, 9);
        assert_eq!(g.players[2].hp, 10, "rival healing caps at 10");
        assert_eq!(g.players[3].hp, 4, "dead rivals are not healed");

        // K♣ King's Standard: 1 fire damage to every rival, +1 Ward per rival
        // actually struck. Fire Shield turns a hit back and denies its Ward.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("KC"), c("4C")], vec![c("3C")], vec![c("5D")], vec![c("6D")]],
        );
        g.players[1].ward = 1; // absorbs the 1 damage, still struck
        g.players[3].fire_shield = true; // reflects; no Ward from this rival
        g.play_court(HUMAN, 0, None, None);
        assert_eq!(g.players[1].hp, MAX_HP, "ward absorbed the Standard hit");
        assert_eq!(g.players[1].ward, 0);
        assert_eq!(g.players[2].hp, MAX_HP - 1);
        assert_eq!(g.players[3].hp, MAX_HP, "Fire Shield prevented its hit");
        assert!(!g.players[3].fire_shield, "Fire Shield was consumed");
        // Ward raised from rivals 1 and 2 already sits on the caster, so it
        // absorbs the 1 reflected back by rival 3 (2 gained - 1 spent = 1).
        assert_eq!(g.players[HUMAN].hp, MAX_HP, "Ward absorbed the reflected hit");
        assert_eq!(g.players[HUMAN].ward, 1, "2 Ward gained from rivals 1-2, 1 spent on the reflect");

        // Standard scales with Rising Stakes and Hex.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("KC"), c("4C")], vec![c("3C")], vec![c("5D")], vec![c("6D")]],
        );
        g.heat = 1;
        g.hex = Some(HexMark { target: 2, caster: 3, cast_turn: 1 });
        g.play_court(HUMAN, 0, None, None);
        assert_eq!(g.players[1].hp, MAX_HP - 2, "1 + heat 1");
        assert_eq!(g.players[2].hp, MAX_HP - 3, "1 + heat 1 + hex 1");
        assert_eq!(g.players[3].hp, MAX_HP - 2);
        assert_eq!(g.players[HUMAN].ward, 3);
    }

    #[test]
    fn shakedown_and_command_offer_distinct_counterplay() {
        // J♣ Shakedown: discard lowest + 1 fire damage.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("JC"), c("4C")], vec![c("5H"), c("3C"), c("9D")], vec![c("8C")], vec![c("7D")]],
        );
        g.play_court(HUMAN, 0, Some(1), None);
        assert_eq!(g.players[1].hp, MAX_HP - 1);
        assert!(!g.players[1].hand.contains(&c("3C")), "lowest card discarded");
        assert!(g.discard.contains(&c("3C")));
        assert!(g.players[1].hand.contains(&c("5H")) && g.players[1].hand.contains(&c("9D")));
        assert!(log_text(&g).contains("gives up Three of Clubs to Jack's Shakedown!"));

        // Shakedown on a hand holding only Cursed Queen forces the curse.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("JC"), c("4C")], vec![c("QS")], vec![c("8C")], vec![c("7D")]],
        );
        g.play_court(HUMAN, 0, Some(1), None);
        assert!(!g.players[1].alive);
        assert_eq!(g.players[1].hp, MAX_HP, "the curse, not damage, eliminates");
        assert!(log_text(&g).contains("Cursed Queen was forced out by Jack's Shakedown"));

        // Q♣ Command: a healthy AI target refuses to yield a King's Gift and
        // takes 2 fire damage instead.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("QC"), c("4C")], vec![c("KH"), c("7C")], vec![c("8C")], vec![c("7D")]],
        );
        g.play_court(HUMAN, 0, Some(1), None);
        assert_eq!(g.players[1].hp, MAX_HP - 2);
        assert!(g.players[1].hand.contains(&c("KH")), "refused to yield King's Gift");
        assert!(log_text(&g).contains("defies Queen's Command and takes the blow!"));

        // A low-health AI target yields its highest card instead of taking lethal.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("QC"), c("4C")], vec![c("5H"), c("7C")], vec![c("8C")], vec![c("7D")]],
        );
        g.players[1].hp = 2;
        g.play_court(HUMAN, 0, Some(1), None);
        assert_eq!(g.players[1].hp, 2);
        assert!(g.players[1].hand.contains(&c("5H")));
        assert!(!g.players[1].hand.contains(&c("7C")), "yielded highest card");
        assert!(log_text(&g).contains("yields Seven of Clubs to Queen's Command!"));

        // A Cursed Queen holder refuses (taking damage) rather than discarding
        // the Queen; with 2 HP that refusal is fatal.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("QC"), c("4C")], vec![c("QS"), c("5H")], vec![c("8C")], vec![c("7D")]],
        );
        g.players[1].hp = 2;
        g.play_court(HUMAN, 0, Some(1), None);
        assert!(!g.players[1].alive);
        assert!(g.discard.contains(&c("QS")) && g.discard.contains(&c("5H")), "Cursed Queen stayed in hand and went to discard on knockout");
        assert!(!log_text(&g).contains("Cursed Queen was forced out by Queen's Command"));

        // An empty-handed rival can only take the damage (scaled by heat).
        let mut g = table();
        deal(
            &mut g,
            [vec![c("QC"), c("4C")], vec![], vec![c("8C")], vec![c("7D")]],
        );
        g.heat = 1;
        assert!(g.target_allowed(HUMAN, 1, TargetKind::Command));
        g.play_court(HUMAN, 0, Some(1), None);
        assert_eq!(g.players[1].hp, MAX_HP - 3, "2 + heat 1");
        assert!(log_text(&g).contains("has no card to yield to Queen's Command"));

        // Human target: an AI's Queen's Command pauses for a choice, then
        // discards exactly the highest card.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("KH"), c("4C"), c("2D")], vec![c("QC"), c("5H")], vec![c("8C")], vec![c("7D")]],
        );
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_court(1, 0, Some(HUMAN), None);
        let Some(Await::Command { caster, highest, damage }) = g.awaiting.clone() else {
            panic!("expected Queen's Command prompt, got {:?}", g.awaiting);
        };
        assert_eq!(caster, 1);
        assert_eq!(damage, 2);
        assert_eq!(highest, c("KH"), "King's Gift is the human's highest card");
        g.submit_command_discard();
        assert_eq!(g.players[HUMAN].hp, MAX_HP);
        assert!(!g.players[HUMAN].hand.contains(&c("KH")));
        assert!(g.players[HUMAN].hand.contains(&c("4C")) && g.players[HUMAN].hand.contains(&c("2D")));
        assert!(log_text(&g).contains("You yield King's Gift (King of Hearts) to Queen's Command!"));

        // Human target refuses: takes the damage, keeps the card. Fire Shield
        // turns the refused Command back on the caster.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("KH"), c("4C"), c("2D")], vec![c("QC"), c("5H")], vec![c("8C")], vec![c("7D")]],
        );
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_court(1, 0, Some(HUMAN), None);
        g.players[HUMAN].fire_shield = true;
        g.submit_command_take_damage();
        assert_eq!(g.players[HUMAN].hp, MAX_HP, "Fire Shield prevented the Command damage");
        assert_eq!(g.players[1].hp, MAX_HP - 2, "and turned 2 back on Morvan");
        assert!(g.players[HUMAN].hand.contains(&c("KH")), "refusing keeps the highest card");
        assert!(!g.players[HUMAN].fire_shield);

        // Human Cursed Queen holder who discards to Command is eliminated.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("QS"), c("4C")], vec![c("QC"), c("5H")], vec![c("8C")], vec![c("7D")]],
        );
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_court(1, 0, Some(HUMAN), None);
        assert!(matches!(g.awaiting, Some(Await::Command { .. })));
        g.submit_command_discard();
        assert!(!g.players[HUMAN].alive, "discarding Cursed Queen to Command is lethal");
        assert!(log_text(&g).contains("Cursed Queen was forced out by Queen's Command"));
    }

    #[test]
    fn kings_hex_amplifies_every_hit_and_expires_after_next_turn() {
        use ProjectileKind::*;
        // Cast King's Hex, let the three rivals take empty turns, then hit the
        // hexed rival with Fireball on the next human turn.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("KS"), c("AS"), c("4C")], vec![c("3C"), c("5D")], vec![c("6D"), c("7S")], vec![c("8C"), c("9S")]],
        );
        g.players[1].hand.clear(); // keep rivals from having awkward forced draws
        g.players[2].hand.clear();
        g.players[3].hand.clear();
        let at = g.log.len();
        g.play_court(HUMAN, 0, Some(1), None);
        assert_eq!(g.hex_target(), Some(1));
        assert_eq!(g.players[1].hp, MAX_HP, "Hex itself deals no damage");
        assert_eq!(shots_since(&g, at), vec![(HUMAN, 1, Shadow)]);
        let cast_turn = g.hex.unwrap().cast_turn;
        assert_eq!(cast_turn, 1);
        // Rivals take three empty turns (passing through begin_turn draws).
        for _ in 0..3 {
            g.finish_action();
        }
        assert_eq!(g.current, HUMAN);
        assert_eq!(g.hex_target(), Some(1), "Hex survives until the end of the caster's next turn");
        assert!(g.turn_number > cast_turn);
        // The kept Ace is the follow-up.
        let ace_idx = g.players[HUMAN]
            .hand
            .iter()
            .position(|x| *x == c("AS"))
            .expect("Ace should still be in hand");
        g.play_ace(HUMAN, ace_idx, 1);
        assert_eq!(g.players[1].hp, MAX_HP - 3, "Fireball 2 + Hex 1");
        assert!(g.hex.is_none(), "Hex fades at the end of the caster's next turn");
        assert!(log_text(&g).contains("Your King's Hex fades."));

        // Self-damage is amplified too: a hexed Cursed Fireball caster pays 2.
        let mut g2 = table();
        deal(
            &mut g2,
            [vec![c("AS"), c("5C")], vec![c("3C"), c("4C"), c("AH")], vec![c("8D")], vec![c("7D")]],
        );
        g2.hex = Some(HexMark { target: 1, caster: HUMAN, cast_turn: 1 });
        g2.current = 1;
        g2.phase = Phase::AiTurn;
        g2.play_black_pair(1, BlackSpell::CursedFireball, &[HUMAN, 2], [0, 1]);
        assert_eq!(g2.players[1].hp, MAX_HP - 2, "1 self-cost + 1 Hex");
        assert_eq!(g2.players[HUMAN].hp, MAX_HP - 2, "low-tier Cursed Fireball 2");
        assert_eq!(g2.players[2].hp, MAX_HP - 2);

        // Fire Shield prevents the hit before Hex applies: the hexed target
        // takes nothing, and the caster suffers the normal 2 reflection.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("AS"), c("4C")], vec![c("3C"), c("5D")], vec![c("8D")], vec![c("7D")]],
        );
        g.hex = Some(HexMark { target: 1, caster: HUMAN, cast_turn: 1 });
        g.players[1].fire_shield = true;
        g.play_ace(HUMAN, 0, 1);
        assert_eq!(g.players[1].hp, MAX_HP, "Fire Shield prevented the hit");
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 2, "normal 2 reflected, no Hex bonus on the shielded rival");
        assert!(!g.players[1].fire_shield);

        // A hexed attacker striking a Fire Shield takes the reflected damage
        // plus Hex (3 instead of 2).
        let mut g = table();
        deal(
            &mut g,
            [vec![c("4C")], vec![c("AS"), c("3C")], vec![c("8D")], vec![c("7D")]],
        );
        g.hex = Some(HexMark { target: 1, caster: 2, cast_turn: 1 });
        g.players[HUMAN].fire_shield = true;
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_ace(1, 0, HUMAN);
        assert_eq!(g.players[HUMAN].hp, MAX_HP, "Fire Shield prevented it");
        assert_eq!(g.players[1].hp, MAX_HP - 3, "reflected 2 + Hex 1");
        assert!(g.hex.is_some(), "Hex remains after the reflect");

        // Hex ends immediately when its caster (or its target) is eliminated.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("4C")], vec![c("AS"), c("3C")], vec![c("8D")], vec![c("7D")]],
        );
        g.hex = Some(HexMark { target: 1, caster: HUMAN, cast_turn: 1 });
        g.players[HUMAN].hp = 2;
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_ace(1, 0, HUMAN);
        assert!(!g.players[HUMAN].alive);
        assert!(g.hex.is_none(), "Hex vanishes when its caster falls");
    }

    #[test]
    fn kings_ransom_steals_with_replacement_and_stays_fair() {
        // Human K♦: pick a card from Morvan's revealed hand; Morvan draws a replacement.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("KD"), c("4C")], vec![c("KH"), c("7C"), c("3D")], vec![c("8C")], vec![c("6D")]],
        );
        g.play_court(HUMAN, 0, Some(1), None);
        let Some(Await::Steal { target: 1, cards, replacement: true }) = g.awaiting.clone() else {
            panic!("expected King's Ransom picker, got {:?}", g.awaiting);
        };
        assert_eq!(cards, vec![c("KH"), c("7C"), c("3D")]);
        let idx = cards.iter().position(|x| *x == c("KH")).unwrap();
        g.submit_steal(idx);
        assert!(g.players[HUMAN].hand.contains(&c("KH")));
        assert!(!g.players[1].hand.contains(&c("KH")));
        assert_eq!(g.players[1].hand.len(), 4, "2 kept + replacement + Morvan's next-turn draw");
        assert!(g.players[1].hand.contains(&c("7C")) && g.players[1].hand.contains(&c("3D")));
        let note = g.human_notes.get(&1).cloned().unwrap_or_default();
        assert_eq!(note.len(), 2, "thief knows the two kept cards, not the new draw");
        assert!(note.contains(&c("7C")) && note.contains(&c("3D")) && !note.contains(&c("KH")));
        assert!(g.ai_memory[1].known.get(&HUMAN).map(|v| v.contains(&c("KH"))).unwrap_or(false), "victim knows what was taken");
        assert!(log_text(&g).contains("You take King's Gift (King of Hearts) from Morvan's hand under King's Ransom! Morvan draws a replacement."));

        // Stealing Cursed Queen with King's Ransom is safe (the holder draws).
        let mut g = table();
        deal(
            &mut g,
            [vec![c("KD"), c("4C")], vec![c("QS"), c("7C"), c("3D")], vec![c("8C")], vec![c("6D")]],
        );
        g.play_court(HUMAN, 0, Some(1), None);
        let Some(Await::Steal { cards, replacement: true, .. }) = g.awaiting.clone() else {
            panic!("expected ransom picker");
        };
        let qi = cards.iter().position(|x| x.is_cursed_queen()).unwrap();
        g.submit_steal(qi);
        assert!(g.players[HUMAN].alive, "holding Cursed Queen is safe");
        assert!(g.players[HUMAN].hand.contains(&c("QS")));
        assert_eq!(g.players[1].hand.len(), 4, "replacement drawn, then Morvan's turn draw");

        // AI vs AI: K♦ takes the best card and the log hides the identity.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("2H"), c("4C")], vec![c("KD"), c("5C")], vec![c("KH"), c("QC"), c("3D")], vec![c("6D"), c("7S")]],
        );
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_court(1, 0, Some(2), None);
        assert!(g.players[1].hand.contains(&c("QC")), "AI takes Selene's Queen's Command (value 68)");
        assert!(!g.players[2].hand.contains(&c("QC")));
        assert_eq!(g.players[2].hand.len(), 4, "stolen card replaced, then Selene's turn draw");
        let log = log_text(&g);
        assert!(log.contains("Morvan takes a card from Selene's hand under King's Ransom. Selene draws a replacement."));
        assert!(!log.contains("Queen's Command (Queen of Clubs)"), "AI-vs-AI ransom must not leak the card: {log}");

        // King's Ransom needs a target with cards; K♥ needs a partner in hand.
        let mut g = table();
        deal(
            &mut g,
            [vec![c("KD"), c("4C")], vec![], vec![], vec![]],
        );
        assert!(!g.card_action_available(HUMAN, 0), "no rival has a hand to ransom");
    }

    #[test]
    #[ignore]
    fn balance_report() {
        // Run with: cargo test balance_report -- --ignored --nocapture
        let n = 300u64;
        let (mut wins, mut heat_games, mut heat_sum, mut turns_sum, mut fell) =
            ([0u32; 4], 0u32, 0u32, 0u32, 0u32);
        let mut spells: std::collections::BTreeMap<&'static str, u32> = std::collections::BTreeMap::new();
        let mut court_plays: std::collections::BTreeMap<&'static str, u32> = std::collections::BTreeMap::new();
        let (mut duels, mut jack_hits, mut jack_misses) = (0u32, 0u32, 0u32);
        for seed in 0..n {
            let mut g = Game::new_game(seed.wrapping_mul(104729).wrapping_add(7));
            let mut guard = 0;
            while g.phase != Phase::GameOver {
                guard += 1;
                assert!(guard < 6000);
                if g.awaiting.is_some() {
                    solver(&mut g);
                    continue;
                }
                match g.phase {
                    Phase::HumanTurn => g.ai_play_best(HUMAN),
                    Phase::AiTurn => g.ai_take_turn(),
                    _ => panic!("resolving without awaiting"),
                }
            }
            turns_sum += g.turn_number;
            heat_sum += g.heat;
            if g.heat > 0 {
                heat_games += 1;
            }
            if g.winners.is_empty() {
                fell += 1;
            }
            for &w in &g.winners {
                wins[w] += 1;
            }
            for line in log_text(&g).lines() {
                if line.contains("to a duel") {
                    duels += 1;
                }
                if line.contains("guessed right") {
                    jack_hits += 1;
                }
                if line.contains("guessed wrong") {
                    jack_misses += 1;
                }
                if line.contains("invokes BLACK MAGIC") || line.contains("invokes PROTECTION MAGIC") {
                    for key in [
                        "Cursed Fireball", "Lesser Evil", "Rogue's Heist",
                        "Fire Shield", "Mending Bubble", "Court Ward",
                    ] {
                        if line.contains(key) {
                            *spells.entry(key).or_insert(0) += 1;
                        }
                    }
                }
                if line.contains(" play") || line.contains(" play ") || line.contains("play ") {
                    for court in CourtCard::ALL {
                        if line.contains(court.name()) && line.contains("play") {
                            *court_plays.entry(court.name()).or_insert(0) += 1;
                        }
                    }
                }
            }
        }
        println!(
            "balance over {n} games: wins {wins:?}, avg turns {:.1}, heat games {heat_games}, avg heat {:.2}, everyone-fell {fell}",
            turns_sum as f32 / n as f32,
            heat_sum as f32 / n as f32
        );
        println!("duels {duels}, jack hits {jack_hits} / misses {jack_misses}");
        println!("spells {spells:?}");
        println!("court plays {court_plays:?}");
    }

    fn shots_since(g: &Game, from: usize) -> Vec<(usize, usize, ProjectileKind)> {
        g.log[from..]
            .iter()
            .flat_map(|l| l.projectiles.iter().map(|p| (p.from, p.to, p.kind)))
            .collect()
    }

    fn turn_of(g: &mut Game, pid: usize) {
        g.current = pid;
        g.phase = if pid == HUMAN { Phase::HumanTurn } else { Phase::AiTurn };
    }

    #[test]
    fn stoke_is_a_free_replacement_action() {
        let mut g = table();
        deal(
            &mut g,
            [vec![c("3C"), c("AS")], vec![c("2H")], vec![c("5D")], vec![c("6D")]],
        );
        g.deck.clear();
        g.deck.extend([c("4C"), c("8C"), c("9C")]);
        g.discard.clear();
        let turn = g.turn_number;
        g.play_stoke(HUMAN, 0);
        assert_eq!(g.players[HUMAN].hand, vec![c("AS"), c("4C")], "3♣ replaced by 4♣");
        assert!(g.players[HUMAN].stoked_this_turn);
        assert!(g.discard.contains(&c("3C")), "the stoked card is discarded");
        assert_eq!(g.phase, Phase::HumanTurn, "Stoke keeps the turn");
        assert_eq!(g.current, HUMAN);
        assert_eq!(g.turn_number, turn, "no new turn begins");
        assert_eq!(g.queue.len(), 0);
        // A second Stoke in the same turn is rejected — even though the
        // replacement is another 3–7.
        g.play_stoke(HUMAN, 1);
        assert_eq!(g.players[HUMAN].hand, vec![c("AS"), c("4C")]);
        assert_eq!(g.players[HUMAN].hand.len(), 2);
        assert_eq!(g.phase, Phase::HumanTurn);
        assert_eq!(g.current, HUMAN);
        assert!(!g.discard.contains(&c("4C")), "the replacement stays in hand");
        // The same turn can still end with a normal play.
        g.play_ace(HUMAN, 0, 1);
        assert_eq!(g.players[1].hp, MAX_HP - 2);
        assert_eq!(g.phase, Phase::AiTurn);
        assert_eq!(g.current, 1);
        // Stoke refreshes when the wizard's next turn begins.
        g.current = 3;
        g.phase = Phase::AiTurn;
        g.awaiting = None;
        g.finish_action();
        assert_eq!(g.current, HUMAN);
        assert!(!g.players[HUMAN].stoked_this_turn, "Stoke is once per turn");
        g.play_stoke(HUMAN, 0);
        assert!(g.players[HUMAN].stoked_this_turn);
    }

    #[test]
    fn joker_as_stoke_is_free_and_shares_the_once_per_turn_limit() {
        let mut g = table();
        deal(
            &mut g,
            [vec![joker(0), joker(1), c("KS")], vec![c("2H")], vec![c("5D")], vec![c("6D")]],
        );
        g.deck.clear();
        g.deck.extend([c("4C"), c("8C"), c("9C")]);
        g.discard.clear();
        g.play_joker_copy(HUMAN, 0, CopySpell::Stoke, None);
        assert!(g.players[HUMAN].stoked_this_turn);
        assert_eq!(g.phase, Phase::HumanTurn, "borrowed Stoke keeps the turn");
        assert_eq!(g.players[HUMAN].hand, vec![joker(1), c("KS"), c("4C")]);
        assert!(g.discard.contains(&joker(0)));
        // A second Joker cannot Stoke again this turn; it is not spent.
        g.play_joker_copy(HUMAN, 0, CopySpell::Stoke, None);
        assert_eq!(g.players[HUMAN].hand, vec![joker(1), c("KS"), c("4C")]);
        assert!(!g.discard.contains(&joker(1)));
        assert_eq!(g.phase, Phase::HumanTurn);
        // The Joker can still copy a different spell and end the turn.
        g.play_joker_copy(HUMAN, 0, CopySpell::Eight, None);
        assert_eq!(g.players[HUMAN].ward, 3);
        assert_eq!(g.phase, Phase::AiTurn);
        assert_eq!(g.current, 1);
    }

    #[test]
    fn card_effects_log_projectiles_at_affected_players() {
        use ProjectileKind::*;

        // Stoke: a draw spell thrown at the caster themself.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("3C"), c("AH")];
        g.deck.push_back(c("2S"));
        let at = g.log.len();
        g.play_stoke(HUMAN, 0);
        assert_eq!(shots_since(&g, at), vec![(HUMAN, HUMAN, Draw)]);

        // Octet Ward: self-cast protection.
        let mut g = table();
        turn_of(&mut g, 1);
        g.players[1].hand = vec![c("8C"), c("AH")];
        let at = g.log.len();
        g.play_eight(1, 0);
        assert_eq!(shots_since(&g, at), vec![(1, 1, Ward)]);

        // Reclaim: draw 2 / bottom 1 lands on the caster.
        let mut g = table();
        turn_of(&mut g, 1);
        g.players[1].hand = vec![c("10C"), c("4H"), c("5H")];
        g.deck.extend([c("AS"), c("KS"), c("QS")]);
        let at = g.log.len();
        g.play_ten(1, 0);
        assert_eq!(shots_since(&g, at), vec![(1, 1, Draw)]);

        // Ninth Wave: one wave projectile per rival.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("9C")];
        let at = g.log.len();
        g.play_nine(HUMAN, 0);
        assert_eq!(
            shots_since(&g, at),
            vec![(HUMAN, 1, Wave), (HUMAN, 2, Wave), (HUMAN, 3, Wave)]
        );

        // Fireball into Fire Shield: shot to the target, then turned back on the caster.
        let mut g = table();
        turn_of(&mut g, 1);
        g.players[1].hand = vec![c("AS")];
        g.players[2].fire_shield = true;
        let at = g.log.len();
        g.play_ace(1, 0, 2);
        assert_eq!(shots_since(&g, at), vec![(1, 2, Fire), (2, 1, Fire)]);

        // Duel: challenge projectile, then a winning bolt from winner to loser.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("2S"), c("KS"), c("4C")];
        g.players[1].hand = vec![c("3C"), c("4D")];
        let at = g.log.len();
        g.play_two(HUMAN, 0, 1);
        assert_eq!(shots_since(&g, at), vec![(HUMAN, 1, Duel)]);
        let at = g.log.len();
        g.submit_wager(0); // wager the King
        assert_eq!(shots_since(&g, at), vec![(HUMAN, 1, Duel)]);

        // Jack's Guess: hit -> caster to target; miss -> no projectile; Cursed Queen -> curse.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("JS"), c("4C")];
        g.players[1].hand = vec![c("3C"), c("4D")];
        let at = g.log.len();
        g.play_court(HUMAN, 0, Some(1), Some(Guess::Three));
        assert_eq!(shots_since(&g, at), vec![(HUMAN, 1, Fire)]);

        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("JS"), c("4C")];
        g.players[1].hand = vec![c("4D"), c("5D")];
        let at = g.log.len();
        g.play_court(HUMAN, 0, Some(1), Some(Guess::Three));
        assert!(shots_since(&g, at).is_empty(), "a wrong guess fires no projectile");

        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("JS"), c("4C")];
        g.players[1].hand = vec![c("QS"), c("4D")];
        let at = g.log.len();
        g.play_court(HUMAN, 0, Some(1), Some(Guess::CursedQueen));
        assert_eq!(shots_since(&g, at), vec![(HUMAN, 1, Shadow)]);

        // Queen's Gaze: an arcane eye-bolt at the hand being read.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("QD"), c("4C")];
        g.players[1].hand = vec![c("3C"), c("4D")];
        g.deck.push_back(c("AS"));
        let at = g.log.len();
        g.play_court(HUMAN, 0, Some(1), None);
        assert_eq!(shots_since(&g, at), vec![(HUMAN, 1, Arcane)]);
        g.ack_reveal();

        // King's Gift: cards fly both ways once the exchange resolves.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("KH"), c("4C")];
        g.players[1].hand = vec![c("3C"), c("4D")];
        g.deck.push_back(c("AS"));
        let at = g.log.len();
        g.play_court(HUMAN, 0, Some(1), None);
        assert!(shots_since(&g, at).is_empty(), "nothing has been exchanged yet");
        g.submit_king_gift(0);
        assert_eq!(
            shots_since(&g, at),
            vec![(HUMAN, 1, Arcane), (1, HUMAN, Arcane)]
        );

        // Black magic: self-cost plus every target, in shadow violet.
        let mut g = table();
        turn_of(&mut g, 1);
        g.players[1].hand = vec![c("4C"), c("6C"), c("9D")];
        let at = g.log.len();
        g.play_black_pair(1, BlackSpell::CursedFireball, &[0, 2], [0, 1]);
        assert_eq!(
            shots_since(&g, at),
            vec![(1, 1, Shadow), (1, 0, Shadow), (1, 2, Shadow)]
        );

        let mut g = table();
        turn_of(&mut g, 1);
        g.players[1].hand = vec![c("4C"), c("6C"), c("9D")];
        g.players[2].hand = vec![c("3D"), c("4D")];
        let at = g.log.len();
        g.play_black_pair(1, BlackSpell::LesserEvil, &[2], [0, 1]);
        assert_eq!(
            shots_since(&g, at),
            vec![(1, 1, Shadow), (1, 2, Shadow)]
        );

        let mut g = table();
        turn_of(&mut g, 1);
        g.players[1].hand = vec![c("4C"), c("6C"), c("9D")];
        g.players[2].hand = vec![c("3D"), c("4D")];
        let at = g.log.len();
        g.play_black_pair(1, BlackSpell::RoguesHeist, &[2], [0, 1]);
        assert_eq!(
            shots_since(&g, at),
            vec![(1, 1, Shadow), (1, 2, Shadow)]
        );

        // Protection magic: ward, heal or court ward thrown at the caster.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("4H"), c("6H")];
        let at = g.log.len();
        g.play_red_pair(HUMAN, RedSpell::FireShield, [0, 1]);
        assert_eq!(shots_since(&g, at), vec![(HUMAN, HUMAN, Ward)]);

        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hp = 5;
        g.players[HUMAN].hand = vec![c("4H"), c("6H")];
        let at = g.log.len();
        g.play_red_pair(HUMAN, RedSpell::MendingBubble, [0, 1]);
        assert_eq!(shots_since(&g, at), vec![(HUMAN, HUMAN, Heal)]);

        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("4H"), c("6H")];
        let at = g.log.len();
        g.play_red_pair(HUMAN, RedSpell::CourtWard, [0, 1]);
        assert_eq!(shots_since(&g, at), vec![(HUMAN, HUMAN, Ward)]);

        // ---- unique court cards: every new effect reports its affected players ----

        // J♥ Jack's Vow: heal and ward both land on the caster.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("JH")];
        g.players[HUMAN].hp = 6;
        let at = g.log.len();
        g.play_court(HUMAN, 0, None, None);
        assert_eq!(
            shots_since(&g, at),
            vec![(HUMAN, HUMAN, Heal), (HUMAN, HUMAN, Ward)]
        );

        // Q♥ Queen's Mercy: heal lands on the caster and every rival.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("QH")];
        g.players[HUMAN].hp = 5;
        g.players[1].hp = 8;
        let at = g.log.len();
        g.play_court(HUMAN, 0, None, None);
        assert_eq!(
            shots_since(&g, at),
            vec![(HUMAN, HUMAN, Heal), (HUMAN, 1, Heal), (HUMAN, 2, Heal), (HUMAN, 3, Heal)]
        );

        // J♦ Jack's Windfall: draw bolt to the caster themself.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("JD"), c("4C")];
        let at = g.log.len();
        g.play_court(HUMAN, 0, None, None);
        assert_eq!(shots_since(&g, at), vec![(HUMAN, HUMAN, Draw)]);

        // J♣ Jack's Shakedown: fire bolt at the shaken-down rival.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("JC")];
        g.players[1].hand = vec![c("5H"), c("7C")];
        let at = g.log.len();
        g.play_court(HUMAN, 0, Some(1), None);
        assert_eq!(shots_since(&g, at), vec![(HUMAN, 1, Fire)]);

        // Q♣ Queen's Command: arcane order to the target; AI yields without damage.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("QC")];
        g.players[1].hand = vec![c("5H"), c("7C")];
        let at = g.log.len();
        g.play_court(HUMAN, 0, Some(1), None);
        assert_eq!(shots_since(&g, at), vec![(HUMAN, 1, Arcane)]);

        // K♠ King's Hex: shadow hex bolt at the target.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("KS")];
        let at = g.log.len();
        g.play_court(HUMAN, 0, Some(1), None);
        assert_eq!(shots_since(&g, at), vec![(HUMAN, 1, Shadow)]);

        // K♦ King's Ransom: cast look at the hand, then card + draw flow back.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("KD")];
        g.players[1].hand = vec![c("3C"), c("4D")];
        g.deck.push_back(c("AS"));
        let at = g.log.len();
        g.play_court(HUMAN, 0, Some(1), None);
        assert_eq!(shots_since(&g, at), vec![(HUMAN, 1, Arcane)]);
        let at = g.log.len();
        g.submit_steal(0);
        assert_eq!(
            shots_since(&g, at),
            vec![(1, HUMAN, Arcane), (1, 1, Draw)]
        );

        // K♣ King's Standard: fire bolt to every rival, ward bolt back to caster.
        let mut g = table();
        turn_of(&mut g, HUMAN);
        g.players[HUMAN].hand = vec![c("KC")];
        let at = g.log.len();
        g.play_court(HUMAN, 0, None, None);
        assert_eq!(
            shots_since(&g, at),
            vec![
                (HUMAN, 1, Fire),
                (HUMAN, 2, Fire),
                (HUMAN, 3, Fire),
                (HUMAN, HUMAN, Ward)
            ]
        );
    }

    #[test]
    fn joker_copy_spells_also_throw_projectiles() {
        use ProjectileKind::*;
        let setup = |hand: Vec<Card>, target: Vec<Card>| {
            let mut g = table();
            turn_of(&mut g, 1);
            g.players[1].hand = hand;
            g.players[2].hand = target;
            g
        };

        let mut g = setup(vec![joker(0), c("4C")], vec![]);
        g.deck.push_back(c("AS"));
        let at = g.log.len();
        g.play_joker_copy(1, 0, CopySpell::Stoke, None);
        assert_eq!(shots_since(&g, at), vec![(1, 1, Draw)]);

        let mut g = setup(vec![joker(0), c("KS")], vec![c("3D")]);
        let at = g.log.len();
        g.play_joker_copy(1, 0, CopySpell::Two, Some(2));
        let shots = shots_since(&g, at);
        assert_eq!(shots.first(), Some(&(1, 2, Duel)));
        assert!(shots.iter().all(|s| s.2 == Duel));

        let mut g = setup(vec![joker(0), c("4C")], vec![]);
        let at = g.log.len();
        g.play_joker_copy(1, 0, CopySpell::Eight, None);
        assert_eq!(shots_since(&g, at), vec![(1, 1, Ward)]);

        let mut g = setup(vec![joker(0), c("4C")], vec![]);
        let at = g.log.len();
        g.play_joker_copy(1, 0, CopySpell::Nine, None);
        assert_eq!(
            shots_since(&g, at),
            vec![(1, 0, Wave), (1, 2, Wave), (1, 3, Wave)]
        );

        let mut g = setup(vec![joker(0), c("KS"), c("4C")], vec![]);
        g.deck.extend([c("AS"), c("QS"), c("JS")]);
        let at = g.log.len();
        g.play_joker_copy(1, 0, CopySpell::Ten, None);
        assert_eq!(shots_since(&g, at), vec![(1, 1, Draw)]);

        let mut g = setup(vec![joker(0), c("4C")], vec![c("3D"), c("4D")]);
        let at = g.log.len();
        g.play_joker_copy(1, 0, CopySpell::Ace, Some(2));
        assert_eq!(shots_since(&g, at), vec![(1, 2, Fire)]);
    }

    #[test]
    fn fast_forward_to_round_end_resolves_remaining_rivals() {
        let mut g = table();
        deal(
            &mut g,
            [
                vec![c("3C"), c("4C"), c("4D")],
                vec![c("KH"), c("7H")],
                vec![c("8D"), c("9D")],
                vec![c("10D"), c("QD"), c("JD")],
            ],
        );
        g.players[HUMAN].hp = 1;
        // A black-magic self-cost knocks the human out.
        g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1, 2], [0, 1]);
        assert!(!g.players[HUMAN].alive);
        assert_eq!(g.phase, Phase::AiTurn, "two or more rivals still stand");
        let log_before = g.log.len();
        let turn_before = g.turn_number;
        let resolved = g.fast_forward_to_round_end();
        assert!(resolved >= 1, "remaining AI turns are resolved");
        assert_eq!(g.phase, Phase::GameOver);
        assert!(g.log.len() > log_before, "fast-forwarded turns reach the chronicle");
        assert!(g.turn_number > turn_before);
        match g.end_reason.expect("round ends") {
            EndReason::SoleSurvivor => {
                assert_eq!(g.alive_count(), 1);
                assert_eq!(g.winners.len(), 1);
                assert_ne!(g.winners[0], HUMAN);
            }
            EndReason::EveryoneFell => {
                assert_eq!(g.alive_count(), 0);
                assert!(g.winners.is_empty());
            }
        }
        assert_eq!(g.fast_forward_to_round_end(), 0, "already over");
    }

    #[test]
    fn ai_simulations_finish_and_conserve_cards() {
        let mut total_turns = 0u32;
        let mut heat_games = 0u32;
        let mut winners = [0u32; 4];
        let mut no_winner = 0u32;
        let n = 240u64;
        for seed in 0..n {
            let mut g = Game::new_game(seed.wrapping_mul(7919).wrapping_add(13));
            let mut guard = 0u32;
            while g.phase != Phase::GameOver {
                guard += 1;
                assert!(guard < 4000, "seed {seed} did not finish");
                assert_eq!(total_cards(&g), 54, "cards leaked, seed {seed}");
                if g.awaiting.is_some() {
                    solver(&mut g);
                    continue;
                }
                match g.phase {
                    Phase::HumanTurn => {
                        assert_eq!(g.current, HUMAN, "seed {seed}");
                        g.ai_play_best(HUMAN);
                    }
                    Phase::AiTurn => g.ai_take_turn(),
                    Phase::Resolving => panic!("resolving without an awaiting prompt, seed {seed}"),
                    Phase::GameOver => {}
                }
                for p in &g.players {
                    assert!(p.hp >= 0 && p.hp <= MAX_HP, "hp out of range, seed {seed}");
                    assert!(p.ward >= 0);
                }
            }
            assert_eq!(total_cards(&g), 54, "card conservation, seed {seed}");
            total_turns += g.turn_number;
            if g.heat > 0 {
                heat_games += 1;
            }
            if g.winners.is_empty() {
                no_winner += 1;
                assert_eq!(g.end_reason, Some(EndReason::EveryoneFell));
                assert_eq!(g.alive_count(), 0);
            } else {
                for &w in &g.winners {
                    assert!(g.players[w].alive);
                    winners[w] += 1;
                }
            }
        }
        let avg_turns = total_turns as f32 / n as f32;
        println!(
            "AI sim: avg turns {:.1}, heat games {}/{}, wins {:?}, no-winner {}",
            avg_turns, heat_games, n, winners, no_winner
        );
        assert!(avg_turns < 90.0, "rounds should not drag: avg {avg_turns}");
        assert!(avg_turns > 8.0, "rounds should not end trivially fast: avg {avg_turns}");
        assert!(heat_games < (n as u32), "Rising Stakes is a safety valve, not every round");
    }
}
