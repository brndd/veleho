//! Core rules engine for VELEHO 2.0 (single-player, three CPU rivals).
//!
//! The drinking-game penalties from the original rules are mapped to hit
//! points: every fireball or shot costs HP, pip-sum spells cost a scaled
//! amount of HP, and a wizard who reaches 0 HP is knocked out. Card
//! elimination rules are kept intact. See `rules.rs` for the player-facing
//! summary.
#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};

pub const HUMAN: usize = 0;
pub const MAX_HP: i32 = 5;
pub const SHOT_DAMAGE: i32 = 2;
pub const FIREBALL_DAMAGE: i32 = 1;

/// Self-damage for the pip-sum black magic spells (Pikkupaha and
/// Veijariheitto) on the 5-HP scale. A literal pair sums to 7–13 pips and a
/// Joker counts as 3; the cost is bucketed so dark magic stays risky without
/// always being suicide:
///   pip sum  6–8  → 1 HP
///   pip sum  9–11 → 2 HP
///   pip sum 12–13 → 3 HP
pub fn pip_sum_damage(pip_sum: i32) -> i32 {
    if pip_sum <= 8 {
        1
    } else if pip_sum <= 11 {
        2
    } else {
        3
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

    pub fn is_face(self) -> bool {
        matches!(self, Rank::Jack | Rank::Queen | Rank::King)
    }
    pub fn is_low_magic(self) -> bool {
        matches!(
            self,
            Rank::Three | Rank::Four | Rank::Five | Rank::Six | Rank::Seven
        )
    }
    pub fn is_number(self) -> bool {
        matches!(
            self,
            Rank::Two
                | Rank::Three
                | Rank::Four
                | Rank::Five
                | Rank::Six
                | Rank::Seven
                | Rank::Eight
                | Rank::Nine
                | Rank::Ten
        )
    }
    /// Numeric value for pip-sum spells (Joker substitutes as a 3).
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

    /// Pata Q: the Queen of Spades, highest card in the game.
    pub fn is_pata_q(self) -> bool {
        self.rank == Rank::Queen && self.suit == Some(Suit::Spades)
    }

    /// Strength for comparisons and the final showdown.
    /// Ace = 1, ..., King = 13, Joker = 14, Pata Q = 15.
    pub fn strength(self) -> i32 {
        if self.is_pata_q() {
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
        if self.is_pata_q() {
            return "Pata Q (Queen of Spades)".to_string();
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

    /// Low magic card: a literal 3-7. Jokers are handled separately.
    pub fn is_low_magic(self) -> bool {
        self.rank.is_low_magic() && self.suit.is_some()
    }

    /// Black or red school for literal 3-7 cards. Joker = None.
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

    pub fn asset_name(self) -> String {
        format!("generated/cards/card_{:02}.png", self.id)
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
    KirottuFireball,
    Pikkupaha,
    VeijariHeitto,
}

impl BlackSpell {
    pub const ALL: [BlackSpell; 3] = [
        BlackSpell::KirottuFireball,
        BlackSpell::Pikkupaha,
        BlackSpell::VeijariHeitto,
    ];
    pub fn name(self) -> &'static str {
        match self {
            BlackSpell::KirottuFireball => "Kirottu Fireball",
            BlackSpell::Pikkupaha => "Pikkupaha",
            BlackSpell::VeijariHeitto => "Veijariheitto",
        }
    }
    pub fn subtitle(self) -> &'static str {
        match self {
            BlackSpell::KirottuFireball => "Cursed Fireball",
            BlackSpell::Pikkupaha => "Lesser Evil",
            BlackSpell::VeijariHeitto => "Rogue's Switch",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            BlackSpell::KirottuFireball => {
                "Take 1 fire damage, then cast a Fireball at two different wizards."
            }
            BlackSpell::Pikkupaha => {
                "Take 1–3 fire damage from the pair's pip sum. One wizard gives up their hand card and draws a new one."
            }
            BlackSpell::VeijariHeitto => {
                "Take 1–3 fire damage from the pair's pip sum. Two wizards swap hand cards."
            }
        }
    }
    pub fn target_count(self) -> usize {
        match self {
            BlackSpell::KirottuFireball | BlackSpell::VeijariHeitto => 2,
            BlackSpell::Pikkupaha => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RedSpell {
    Tulikilpi,
    BubbleShield,
    HovinTurva,
}

impl RedSpell {
    pub const ALL: [RedSpell; 3] = [RedSpell::Tulikilpi, RedSpell::BubbleShield, RedSpell::HovinTurva];
    pub fn name(self) -> &'static str {
        match self {
            RedSpell::Tulikilpi => "Tulikilpi",
            RedSpell::BubbleShield => "Bubble Shield",
            RedSpell::HovinTurva => "Hovin turva",
        }
    }
    pub fn subtitle(self) -> &'static str {
        match self {
            RedSpell::Tulikilpi => "Fire Shield",
            RedSpell::BubbleShield => "Bubble Shield",
            RedSpell::HovinTurva => "Court Ward",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            RedSpell::Tulikilpi => {
                "The next wizard who plays a Jack against you takes 1 fire damage and the guess is deflected. Consumed when triggered."
            }
            RedSpell::BubbleShield => {
                "You can never again be targeted by black magic. Lasts for the rest of the round."
            }
            RedSpell::HovinTurva => {
                "Face-card spells (J, Q, K) cannot target you until the start of your next turn. Fireballs still can."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CopySpell {
    Two,
    Eight,
    Ten,
    Jack,
    Queen,
    King,
    Ace,
}

impl CopySpell {
    pub const ALL: [CopySpell; 7] = [
        CopySpell::Two,
        CopySpell::Eight,
        CopySpell::Ten,
        CopySpell::Jack,
        CopySpell::Queen,
        CopySpell::King,
        CopySpell::Ace,
    ];
    pub fn name(self) -> &'static str {
        match self {
            CopySpell::Two => "2 · Compare",
            CopySpell::Eight => "8 · Immunity",
            CopySpell::Ten => "10 · Draw & Return",
            CopySpell::Jack => "J · Guess",
            CopySpell::Queen => "Q · Peek",
            CopySpell::King => "K · Swap",
            CopySpell::Ace => "A · Fireball",
        }
    }
    pub fn target_kind(self) -> Option<TargetKind> {
        match self {
            CopySpell::Two => Some(TargetKind::Compare2),
            CopySpell::Eight | CopySpell::Ten => None,
            CopySpell::Jack => Some(TargetKind::Jack),
            CopySpell::Queen => Some(TargetKind::Queen),
            CopySpell::King => Some(TargetKind::King),
            CopySpell::Ace => Some(TargetKind::Fireball),
        }
    }
    pub fn needs_guess(self) -> bool {
        matches!(self, CopySpell::Jack)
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
    Queen,
    King,
    PataQ,
    Joker,
}

impl Guess {
    /// All legal guesses. Jack cannot be guessed; Pata Q and Joker are
    /// separate, specific guesses.
    pub const ALL: [Guess; 14] = [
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
        Guess::Queen,
        Guess::King,
        Guess::PataQ,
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
            Guess::Queen => "Queen",
            Guess::King => "King",
            Guess::PataQ => "Pata Q",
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
            Rank::Queen => Guess::Queen,
            Rank::King => Guess::King,
            Rank::Joker => Guess::Joker,
            Rank::Jack => return None,
        })
    }
    pub fn matches(self, card: Card) -> bool {
        if card.is_joker() {
            // A Joker only falls to a specific Joker guess.
            return self == Guess::Joker;
        }
        if card.is_pata_q() {
            return self == Guess::PataQ;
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
            Rank::Queen => self == Guess::Queen,
            Rank::King => self == Guess::King,
            Rank::Jack => false,
            Rank::Joker => self == Guess::Joker,
        }
    }
    /// Convert a known card into the guess that catches it.
    /// Returns None for a Jack (which cannot be guessed).
    pub fn countering(card: Card) -> Option<Guess> {
        if card.is_joker() {
            Some(Guess::Joker)
        } else if card.is_pata_q() {
            Some(Guess::PataQ)
        } else {
            Guess::from_rank(card.rank)
        }
    }
    /// Map a plain rank guess to its label; used for AI probability weights.
    pub fn weight_guess(self) -> Option<Guess> {
        if self == Guess::PataQ {
            None
        } else {
            Some(self)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetKind {
    Compare2,
    Jack,
    Queen,
    King,
    Fireball,
    BlackMagic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlackTargets {
    Kirottu(usize, usize),
    Pikkupaha(usize),
    Veijari(usize, usize),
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
    /// 8: immune to all opponent spells until the start of your next turn.
    pub shield_8: bool,
    /// Hovin turva: immune to face-card spells (J/Q/K) until your next turn.
    pub court_ward: bool,
    /// Tulikilpi: deflects the next Jack played at you.
    pub fire_shield: bool,
    /// Bubble Shield: permanent immunity to black magic.
    pub bubble: bool,
    pub eliminated_reason: Option<String>,
    pub final_card: Option<Card>,
    pub final_hp: i32,
    /// AI personality seed; unused for the human.
    pub persona: AiPersona,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiPersona {
    Human,
    Ember,  // Morvan: bold, loves fire
    Moon,   // Selene: patient, values knowledge and shields
    Veil,   // Azrael: unpredictable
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

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub turn: u32,
    pub text: String,
    pub kind: LogKind,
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
    DeckExhausted,
    RitualComplete,
    EveryoneFell,
}

impl EndReason {
    pub fn headline(self) -> &'static str {
        match self {
            EndReason::SoleSurvivor => "Last Wizard Standing",
            EndReason::DeckExhausted => "The Deck Is Spent",
            EndReason::RitualComplete => "The Ritual Is Complete",
            EndReason::EveryoneFell => "The Darkness Takes All",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            EndReason::SoleSurvivor => "Every other wizard has fallen. The survivor wins the ritual.",
            EndReason::DeckExhausted => "No cards remain in the deck. The highest surviving hand card wins.",
            EndReason::RitualComplete => "All four Aces and both Jokers lie in the discard pile.",
            EndReason::EveryoneFell => "No wizard remains alive. There is no winner.",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Await {
    /// Human played 10 (or copied it): choose `count` cards to put on the bottom.
    Bottom { count: usize },
    /// Human holds J and was struck by a Fireball: may guess the attacker's hand.
    RevengeGuess { attacker: usize },
    /// Human gets to look at a card.
    Reveal {
        title: String,
        subtitle: String,
        card: Card,
        footer: String,
    },
}

#[derive(Clone, Debug)]
pub enum Step {
    Fireball { caster: usize, target: usize },
    Refill { target: usize },
    RevengeGuess { guesser: usize, attacker: usize },
    Peek { viewer: usize, target: usize, gaze: bool },
    Compare2 { caster: usize, target: usize },
    SwapK { caster: usize, target: usize },
    BottomDraw { caster: usize },
    BottomChoice { caster: usize, count: usize },
    SelfDamage { caster: usize, amount: i32, label: String },
    Pikkupaha { target: usize },
    SwapPair { a: usize, b: usize },
}

#[derive(Clone, Debug, Default)]
pub struct AiMemory {
    /// Cards this AI has secretly seen in opponents' hands. Cleared whenever
    /// that opponent's hand changes.
    pub known: HashMap<usize, Card>,
}

#[derive(Clone, Debug)]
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
    pub discard: Vec<Card>,
    pub current: usize,
    pub turn_number: u32,
    pub phase: Phase,
    pub queue: VecDeque<Step>,
    pub awaiting: Option<Await>,
    pub log: Vec<LogEntry>,
    pub rng: Rng,
    pub jacks_recycled: bool,
    pub winners: Vec<usize>,
    pub end_reason: Option<EndReason>,
    pub ai_memory: Vec<AiMemory>,
    /// Cards the human player has secretly seen in opponents' hands. Cleared
    /// whenever that opponent's hand changes. Purely a memory aid.
    pub human_notes: HashMap<usize, Card>,
    /// Incremented whenever a new turn begins. Used by the UI to restart the AI timer.
    pub turn_serial: u32,
    pub seed: u64,
    /// Optional presentation capture: when enabled, every log entry also stores
    /// a full snapshot of the game immediately after that entry. The UI uses
    /// this to replay CPU turns beat by beat. Always `None` during normal play.
    pub log_snapshots: Option<Vec<Game>>,
}

pub const PLAYER_SETUP: [(&str, &str); 4] = [
    ("You", "Wanhin Wiisain"),
    ("Morvan", "The Ember-Handed"),
    ("Selene", "The Moon-Eyed"),
    ("Azrael", "The Veiled"),
];

impl Game {
    pub fn new_game(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut deck: VecDeque<Card> = Card::full_deck().into();
        let mut shuffled: Vec<Card> = deck.drain(..).collect();
        rng.shuffle(&mut shuffled);
        deck = shuffled.into();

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
                shield_8: false,
                court_ward: false,
                fire_shield: false,
                bubble: false,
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
            jacks_recycled: false,
            winners: Vec::new(),
            end_reason: None,
            ai_memory: vec![AiMemory::default(); 4],
            human_notes: HashMap::new(),
            turn_serial: 0,
            seed,
            log_snapshots: None,
        };

        // Everyone takes one starting hand card, face down to the others.
        for pid in 0..4 {
            if let Some(card) = game.draw_from_deck() {
                game.players[pid].hand.push(card);
            }
        }
        game.push_log(
            "The cards are dealt. Each wizard holds one secret hand card.",
            LogKind::System,
        );
        game.push_log(
            "You are the oldest and wisest, so you take the first turn.",
            LogKind::System,
        );
        game.push_log(
            "Hit points replace drinks: fireballs and shots cost HP. Fall to 0 HP and you are out.",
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

    pub fn aces_in_discard(&self) -> usize {
        self.discard
            .iter()
            .filter(|c| c.rank == Rank::Ace && c.suit.is_some())
            .count()
    }

    pub fn jokers_in_discard(&self) -> usize {
        self.discard.iter().filter(|c| c.is_joker()).count()
    }

    pub fn jacks_in_discard(&self) -> usize {
        self.discard.iter().filter(|c| c.rank == Rank::Jack).count()
    }

    pub fn pata_q_location(&self) -> &'static str {
        let qs = Card::from_id(11); // Queen of Spades
        if self.discard.contains(&qs) {
            "Discard"
        } else if self.deck.contains(&qs) {
            "Deck"
        } else {
            "In hand"
        }
    }

    pub fn card_is_known(&self, ai: usize, target: usize) -> Option<Card> {
        self.ai_memory.get(ai).and_then(|m| m.known.get(&target).copied())
    }

    pub fn last_log(&self) -> Option<&LogEntry> {
        self.log.last()
    }

    pub fn recent_log(&self, n: usize) -> Vec<&LogEntry> {
        let start = self.log.len().saturating_sub(n);
        self.log[start..].iter().collect()
    }

    /// Explain why a card can or cannot be played right now (used by UI & AI).
    pub fn joker_can_copy_spell(&self, pid: usize, joker_idx: usize) -> bool {
        let p = &self.players[pid];
        if p.hand.get(joker_idx).map(|c| !c.is_joker()).unwrap_or(true) {
            return false;
        }
        if self.aces_in_discard() >= 2 {
            return true;
        }
        let other = if joker_idx == 0 { p.hand.get(1) } else { p.hand.get(0) };
        other.map(|c| c.is_pata_q()).unwrap_or(false)
    }

    /// A 9 must be played if the hand also contains a literal 3-7 card.
    pub fn forced_nine_index(&self, pid: usize) -> Option<usize> {
        let p = &self.players[pid];
        let has_nine = p.hand.iter().position(|c| c.rank == Rank::Nine);
        let has_low = p.hand.iter().any(|c| c.is_low_magic());
        if has_nine.is_some() && has_low {
            has_nine
        } else {
            None
        }
    }

    pub fn pair_info(&self, pid: usize) -> Option<PairInfo> {
        let hand = &self.players[pid].hand;
        if hand.len() != 2 {
            return None;
        }
        let (a, b) = (hand[0], hand[1]);
        let a_magic = a.is_low_magic();
        let b_magic = b.is_low_magic();
        let a_joker = a.is_joker();
        let b_joker = b.is_joker();
        // At least one literal 3-7; the other may be a 3-7 or a Joker.
        if (!a_magic && !b_magic) || (!a_joker && !a_magic) || (!b_joker && !b_magic) {
            return None;
        }
        let color = match (a.magic_color(), b.magic_color()) {
            (Some(ca), Some(cb)) if ca == cb => ca,
            (Some(c), None) | (None, Some(c)) => c,
            _ => return None,
        };
        let pip_sum = a.rank.pip_value() + b.rank.pip_value();
        Some(PairInfo {
            color,
            indices: [0, 1],
            pip_sum,
        })
    }

    pub fn valid_targets(&self, actor: usize, kind: TargetKind) -> Vec<usize> {
        (0..self.players.len())
            .filter(|&t| self.target_allowed(actor, t, kind))
            .collect()
    }

    pub fn target_allowed(&self, actor: usize, target: usize, kind: TargetKind) -> bool {
        if target == actor {
            return false;
        }
        let t = &self.players[target];
        if !t.alive || t.hand.is_empty() {
            return false;
        }
        // 8 immunity blocks every opponent spell.
        if t.shield_8 {
            return false;
        }
        match kind {
            TargetKind::Compare2 | TargetKind::Fireball => true,
            TargetKind::Jack | TargetKind::Queen | TargetKind::King => !t.court_ward,
            // Black magic is blocked by Bubble Shield; court ward only stops face cards.
            TargetKind::BlackMagic => !t.bubble,
        }
    }

    pub fn red_spell_available(&self, pid: usize, spell: RedSpell) -> bool {
        let p = &self.players[pid];
        match spell {
            RedSpell::Tulikilpi => !p.fire_shield,
            RedSpell::BubbleShield => !p.bubble,
            RedSpell::HovinTurva => !p.court_ward,
        }
    }

    pub fn black_spell_targets_available(&self, pid: usize, spell: BlackSpell) -> bool {
        self.valid_targets(pid, TargetKind::BlackMagic).len() >= spell.target_count()
    }

    /// Whether a card can legally be selected at all right now. (Does not
    /// include target availability.)
    pub fn card_playable_basic(&self, pid: usize, idx: usize) -> bool {
        let p = &self.players[pid];
        let Some(card) = p.hand.get(idx).copied() else {
            return false;
        };
        if let Some(forced) = self.forced_nine_index(pid) {
            return idx == forced;
        }
        if card.is_joker() {
            // Either a pair substitute or copied as a spell (if eligible).
            return self.pair_info(pid).is_some() || self.joker_can_copy_spell(pid, idx);
        }
        true
    }

    /// True if the player has at least one legal action other than playing Pata Q.
    pub fn has_non_suicidal_play(&self, pid: usize) -> bool {
        let p = &self.players[pid];
        if self.forced_nine_index(pid).is_some() {
            return true; // the forced 9 is always safe
        }
        if let Some(pair) = self.pair_info(pid) {
            let _ = pair;
            // Pair cards can always be played singly, except Joker alone.
            if p.hand.iter().any(|c| c.is_low_magic()) {
                return true;
            }
        }
        for (idx, card) in p.hand.iter().enumerate() {
            if card.is_pata_q() {
                continue;
            }
            if self.card_action_available(pid, idx) {
                return true;
            }
        }
        false
    }

    /// Full availability check for a single hand index.
    pub fn card_action_available(&self, pid: usize, idx: usize) -> bool {
        if !self.card_playable_basic(pid, idx) {
            return false;
        }
        let Some(card) = self.players[pid].hand.get(idx).copied() else {
            return false;
        };
        if let Some(forced) = self.forced_nine_index(pid) {
            return idx == forced;
        }
        if card.is_joker() {
            if self.pair_info(pid).is_some() {
                // Joker can be used in a pair; if copy eligibility is missing
                // this still makes it selectable for pair magic.
                return true;
            }
            if self.joker_can_copy_spell(pid, idx) {
                return CopySpell::ALL.iter().any(|&copy| match copy.target_kind() {
                    None => true,
                    Some(kind) => !self.valid_targets(pid, kind).is_empty(),
                });
            }
            return false;
        }
        if card.is_pata_q() {
            return true;
        }
        match card.rank {
            Rank::Ace => !self.valid_targets(pid, TargetKind::Fireball).is_empty(),
            Rank::Two => {
                !self.valid_targets(pid, TargetKind::Compare2).is_empty()
                    && self.other_hand_card(pid, idx).is_some()
            }
            Rank::Jack => !self.valid_targets(pid, TargetKind::Jack).is_empty(),
            Rank::Queen => !self.valid_targets(pid, TargetKind::Queen).is_empty(),
            Rank::King => {
                !self.valid_targets(pid, TargetKind::King).is_empty()
                    && self.other_hand_card(pid, idx).is_some()
            }
            Rank::Three | Rank::Four | Rank::Five | Rank::Six | Rank::Seven | Rank::Eight
            | Rank::Nine | Rank::Ten => true,
            Rank::Joker => false,
        }
    }

    pub fn other_hand_card(&self, pid: usize, idx: usize) -> Option<Card> {
        let hand = &self.players[pid].hand;
        if hand.len() < 2 {
            return None;
        }
        if idx == 0 {
            hand.get(1).copied()
        } else {
            hand.get(0).copied()
        }
    }

    /// Human fallback if nothing can be played (practically unreachable).
    pub fn can_pass(&self, pid: usize) -> bool {
        !self.has_non_suicidal_play(pid)
    }

    // ---- logging & low-level card movement --------------------------------

    fn push_log(&mut self, text: impl Into<String>, kind: LogKind) {
        self.log.push(LogEntry {
            turn: self.turn_number,
            text: text.into(),
            kind,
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

    fn name_of(&self, pid: usize) -> String {
        self.players[pid].name.clone()
    }

    fn forget_hand(&mut self, pid: usize) {
        for mem in &mut self.ai_memory {
            mem.known.remove(&pid);
        }
        self.human_notes.remove(&pid);
    }

    fn draw_from_deck(&mut self) -> Option<Card> {
        self.deck.pop_front()
    }

    fn draw_one_to_hand(&mut self, pid: usize, announce: bool) -> Option<Card> {
        let card = self.draw_from_deck()?;
        self.forget_hand(pid);
        self.players[pid].hand.push(card);
        if announce {
            let name = self.name_of(pid);
            let n = self.deck.len();
            self.log(
                format!("{} draws a card. ({} left in the deck.)", name, n),
                LogKind::Info,
            );
        }
        Some(card)
    }

    fn replenish_if_empty(&mut self, pid: usize) {
        if self.players[pid].alive && self.players[pid].hand.is_empty() {
            if self.draw_one_to_hand(pid, false).is_some() {
                let name = self.name_of(pid);
                self.log(
                    format!("{} has an empty hand and draws a fresh card.", name),
                    LogKind::Info,
                );
            }
        }
    }

    fn shuffle_deck(&mut self) {
        let mut v: Vec<Card> = self.deck.drain(..).collect();
        self.rng.shuffle(&mut v);
        self.deck = v.into();
    }

    fn recycle_jacks_if_ready(&mut self) {
        if self.jacks_recycled {
            return;
        }
        let count = self.discard.iter().filter(|c| c.rank == Rank::Jack).count();
        if count == 4 {
            self.jacks_recycled = true;
            let (jacks, rest): (Vec<Card>, Vec<Card>) = self
                .discard
                .drain(..)
                .partition(|c| c.rank == Rank::Jack);
            self.discard = rest;
            self.deck.extend(jacks);
            self.shuffle_deck();
            self.log(
                "All four Jacks have been played! They are shuffled back into the deck — this happens only once per round.",
                LogKind::System,
            );
        }
    }

    fn discard_card(&mut self, card: Card) {
        self.discard.push(card);
        self.recycle_jacks_if_ready();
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
            p.shield_8 = false;
            p.court_ward = false;
            p.fire_shield = false;
            p.bubble = false;
            p.eliminated_reason = Some(reason.clone());
            if p.final_card.is_none() {
                p.final_card = final_override.or_else(|| p.hand.first().copied());
            }
            p.final_hp = p.hp.max(0);
        }
        let cards: Vec<Card> = self.players[pid].hand.drain(..).collect();
        for card in cards {
            self.discard.push(card);
        }
        self.forget_hand(pid);
        self.log(
            format!("{} is out of the ritual: {}.", name, reason),
            LogKind::Elimination,
        );
        self.recycle_jacks_if_ready();
    }

    /// Subtract HP and log it, without checking for knockout.
    fn apply_damage_only(&mut self, pid: usize, amount: i32, source: &str) -> i32 {
        if amount <= 0 {
            return self.players[pid].hp;
        }
        let name = self.name_of(pid);
        let (hp, max_hp) = {
            let p = &mut self.players[pid];
            p.hp = (p.hp - amount).max(0);
            (p.hp, p.max_hp)
        };
        self.log(
            format!(
                "{} takes {} fire damage from {}. ({} / {} HP)",
                name, amount, source, hp, max_hp
            ),
            LogKind::Damage,
        );
        hp
    }

    /// Apply damage. Reaching 0 HP eliminates the player immediately.
    fn apply_damage(&mut self, pid: usize, amount: i32, source: &str) {
        if amount <= 0 || !self.players[pid].alive {
            return;
        }
        let hp = self.apply_damage_only(pid, amount, source);
        if hp == 0 {
            self.eliminate(pid, "burned out at 0 HP", None);
        }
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
        // Switch to the new turn's phase before logging, so presentation
        // snapshots taken at each log entry already show the right actor.
        self.phase = if pid == HUMAN {
            Phase::HumanTurn
        } else {
            Phase::AiTurn
        };
        // Statuses keyed to "until your next turn" expire now.
        if self.players[pid].shield_8 {
            self.players[pid].shield_8 = false;
            let name = self.name_of(pid);
            self.log(format!("{}'s Octet Ward fades.", name), LogKind::Info);
        }
        if self.players[pid].court_ward {
            self.players[pid].court_ward = false;
            let name = self.name_of(pid);
            self.log(format!("{}'s Court Ward fades.", name), LogKind::Info);
        }
        // An empty hand gets one card, then the turn's draw is taken.
        if self.players[pid].hand.is_empty() {
            self.replenish_if_empty(pid);
        }
        if let Some(card) = self.draw_from_deck() {
            self.forget_hand(pid);
            self.players[pid].hand.push(card);
            let name = self.name_of(pid);
            let n = self.deck.len();
            self.log(
                format!("{} draws a card. ({} left in the deck.)", name, n),
                LogKind::Info,
            );
        }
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
        if self.deck.is_empty() {
            self.end_game(EndReason::DeckExhausted);
            return;
        }
        if self.aces_in_discard() == 4 && self.jokers_in_discard() == 2 {
            self.end_game(EndReason::RitualComplete);
            return;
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
        self.end_reason = Some(reason);
        self.phase = Phase::GameOver;

        let alive: Vec<usize> = (0..self.players.len())
            .filter(|&i| self.players[i].alive)
            .collect();
        let mut winners: Vec<usize> = Vec::new();
        match reason {
            EndReason::EveryoneFell => {}
            EndReason::SoleSurvivor => {
                winners = alive.clone();
            }
            EndReason::DeckExhausted | EndReason::RitualComplete => {
                let best = alive
                    .iter()
                    .map(|&i| {
                        self.players[i]
                            .hand
                            .first()
                            .map(|c| c.strength())
                            .unwrap_or(0)
                    })
                    .max()
                    .unwrap_or(0);
                for &i in &alive {
                    let val = self.players[i]
                        .hand
                        .first()
                        .map(|c| c.strength())
                        .unwrap_or(0);
                    if val == best {
                        winners.push(i);
                    }
                }
            }
        }
        self.winners = winners.clone();

        // Snapshot final hands and hit points for wizards still standing.
        // Eliminated wizards keep the snapshot taken when they fell.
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

        // Losers at the showdown take a shot. (Only wizards still standing
        // at the final comparison are around to drink it.)
        if matches!(reason, EndReason::DeckExhausted | EndReason::RitualComplete) {
            let losers: Vec<usize> = alive
                .iter()
                .copied()
                .filter(|i| !winners.contains(i))
                .collect();
            for pid in losers {
                let name = self.name_of(pid);
                {
                    let p = &mut self.players[pid];
                    p.hp = (p.hp - SHOT_DAMAGE).max(0);
                    p.final_hp = p.hp;
                }
                let (hp, card) = {
                    let p = &self.players[pid];
                    (
                        p.hp,
                        p.final_card
                            .map(|c| c.name())
                            .unwrap_or_else(|| "no card".to_string()),
                    )
                };
                if hp == 0 {
                    self.players[pid].alive = false;
                    self.players[pid].eliminated_reason =
                        Some("knocked out by the loser's shot".to_string());
                    // Their last hand card is revealed as the final card; move
                    // it out of their hand so fallen wizards never hold cards.
                    let cards: Vec<Card> = self.players[pid].hand.drain(..).collect();
                    self.discard.extend(cards);
                    self.log(
                        format!(
                            "{} drinks the loser's shot (-{} HP) with {} in hand and collapses. (0 HP)",
                            name, SHOT_DAMAGE, card
                        ),
                        LogKind::Damage,
                    );
                } else {
                    self.log(
                        format!(
                            "{} drinks the loser's shot (-{} HP) with {} in hand. ({} HP left)",
                            name, SHOT_DAMAGE, card, hp
                        ),
                        LogKind::Damage,
                    );
                }
            }
        }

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
                        "{} ({})",
                        self.players[i].name,
                        self.players[i]
                            .final_card
                            .map(|c| c.name())
                            .unwrap_or_else(|| "no card".to_string())
                    )
                })
                .collect();
            if self.winners.len() == 1 {
                self.log(
                    format!("{} wins the ritual! The others owe a shot.", names[0]),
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
            Step::Fireball { caster, target } => self.resolve_fireball(caster, target),
            Step::Refill { target } => {
                if self.players[target].alive && self.players[target].hand.is_empty() {
                    self.replenish_if_empty(target);
                }
            }
            Step::RevengeGuess { guesser, attacker } => {
                if !self.players[guesser].alive || !self.players[attacker].alive {
                    return;
                }
                if self.players[attacker].hand.is_empty() {
                    return;
                }
                if guesser == HUMAN {
                    self.awaiting = Some(Await::RevengeGuess { attacker });
                } else {
                    let Some(guess) = self.ai_choose_guess(guesser, attacker) else {
                        return;
                    };
                    self.apply_guess(guesser, attacker, guess, "Narrin kosto");
                }
            }
            Step::Peek {
                viewer,
                target,
                gaze,
            } => {
                if !self.players[viewer].alive || !self.players[target].alive {
                    return;
                }
                let Some(card) = self.players[target].hand.first().copied() else {
                    return;
                };
                if viewer == HUMAN {
                    self.human_notes.insert(target, card);
                    let tname = self.name_of(target);
                    let (title, subtitle, footer) = if gaze {
                        (
                            "KUNINGATTAREN KATSE",
                            format!("As the fireball breaks, you glimpse {}'s hand.", tname),
                            "Only you see this card. You still draw a replacement for the Queen.",
                        )
                    } else {
                        (
                            "KUNINGATTAREN KATSE",
                            format!("You secretly look at {}'s hand.", tname),
                            "Only you see this card.",
                        )
                    };
                    self.awaiting = Some(Await::Reveal {
                        title: title.to_string(),
                        subtitle,
                        card,
                        footer: footer.to_string(),
                    });
                } else {
                    self.ai_memory[viewer].known.insert(target, card);
                    let vname = self.name_of(viewer);
                    let tname = self.name_of(target);
                    self.log(
                        format!("{} secretly studies {}'s hand.", vname, tname),
                        LogKind::Info,
                    );
                }
            }
            Step::Compare2 { caster, target } => self.resolve_compare(caster, target),
            Step::SwapK { caster, target } => self.resolve_swap_k(caster, target),
            Step::BottomDraw { caster } => {
                if !self.players[caster].alive {
                    return;
                }
                let mut drawn = 0;
                for _ in 0..2 {
                    if self.draw_one_to_hand(caster, false).is_some() {
                        drawn += 1;
                    }
                }
                let name = self.name_of(caster);
                self.log(
                    format!("{} draws {} card{} from the Ten's boon.", name, drawn, if drawn == 1 { "" } else { "s" }),
                    LogKind::Spell,
                );
                let count = 2.min(self.players[caster].hand.len().saturating_sub(1));
                if count > 0 {
                    self.queue.push_front(Step::BottomChoice { caster, count });
                }
            }
            Step::BottomChoice { caster, count } => {
                if !self.players[caster].alive {
                    return;
                }
                let count = count.min(self.players[caster].hand.len().saturating_sub(1));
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
                self.apply_damage(caster, amount, &label);
            }
            Step::Pikkupaha { target } => {
                if !self.players[target].alive || self.players[target].hand.is_empty() {
                    return;
                }
                let card = self.players[target].hand.remove(0);
                self.forget_hand(target);
                self.discard.push(card);
                let tname = self.name_of(target);
                self.log(
                    format!("Pikkupaha strikes {}: they give up {}.", tname, card.name()),
                    LogKind::Spell,
                );
                if card.is_pata_q() {
                    self.players[target].final_card = Some(card);
                    self.eliminate(target, "Pata Q was surrendered to Pikkupaha", Some(card));
                } else {
                    self.recycle_jacks_if_ready();
                    if self.players[target].alive {
                        if self.draw_one_to_hand(target, false).is_some() {
                            self.log(
                                format!("{} draws a replacement card.", tname),
                                LogKind::Info,
                            );
                        }
                    }
                }
            }
            Step::SwapPair { a, b } => {
                if !self.players[a].alive || !self.players[b].alive {
                    return;
                }
                if self.players[a].hand.is_empty() || self.players[b].hand.is_empty() {
                    return;
                }
                self.forget_hand(a);
                self.forget_hand(b);
                let ca = self.players[a].hand.remove(0);
                let cb = self.players[b].hand.remove(0);
                self.players[a].hand.push(cb);
                self.players[b].hand.push(ca);
                let (na, nb) = (self.name_of(a), self.name_of(b));
                self.log(
                    format!("Veijariheitto! {} and {} swap hand cards.", na, nb),
                    LogKind::Spell,
                );
            }
        }
    }

    // ---- individual effect resolutions -------------------------------------

    fn resolve_compare(&mut self, caster: usize, target: usize) {
        if !self.players[caster].alive || !self.players[target].alive {
            return;
        }
        let (Some(a), Some(b)) = (
            self.players[caster].hand.first().copied(),
            self.players[target].hand.first().copied(),
        ) else {
            return;
        };
        let (nc, nt) = (self.name_of(caster), self.name_of(target));
        let human_involved = caster == HUMAN || target == HUMAN;

        // Both cards are revealed only to the two wizards comparing them.
        if caster == HUMAN {
            self.human_notes.insert(target, b);
        } else {
            self.ai_memory[caster].known.insert(target, b);
        }
        if target == HUMAN {
            self.human_notes.insert(caster, a);
        } else {
            self.ai_memory[target].known.insert(caster, a);
        }

        let reveal = |g: &mut Game, line: String| {
            if human_involved {
                g.log(line, LogKind::Spell);
            } else {
                // Everyone else only learns that a comparison happened.
                g.log(
                    format!("{} and {} compare hand cards in secret.", nc, nt),
                    LogKind::Spell,
                );
            }
        };

        if a.is_joker() || b.is_joker() {
            reveal(
                self,
                if caster == HUMAN {
                    format!(
                        "You show {}. {} shows {}. A Joker cannot be beaten — neither drops.",
                        a.name(),
                        nt,
                        b.name()
                    )
                } else {
                    format!(
                        "{} shows {}. You show {}. A Joker cannot be beaten — neither drops.",
                        nc,
                        a.name(),
                        b.name()
                    )
                },
            );
            return;
        }
        let (sa, sb) = (a.strength(), b.strength());
        if sa == sb {
            reveal(
                self,
                if caster == HUMAN {
                    format!(
                        "You show {}. {} shows {}. A tie — neither drops.",
                        a.name(),
                        nt,
                        b.name()
                    )
                } else {
                    format!(
                        "{} shows {}. You show {}. A tie — neither drops.",
                        nc,
                        a.name(),
                        b.name()
                    )
                },
            );
            return;
        }
        let (loser, loser_card) = if sa < sb {
            (caster, a)
        } else {
            (target, b)
        };
        if human_involved {
            let (human_card, other_name, other_card) = if caster == HUMAN {
                (a, nt.as_str(), b)
            } else {
                (b, nc.as_str(), a)
            };
            let line = if loser == HUMAN {
                format!(
                    "You show {}. {} shows {}. Your {} is lower — you drop out!",
                    human_card.name(),
                    other_name,
                    other_card.name(),
                    loser_card.name()
                )
            } else {
                format!(
                    "You show {}. {} shows {}. {}'s {} is lower — {} drops out!",
                    human_card.name(),
                    other_name,
                    other_card.name(),
                    self.name_of(loser),
                    loser_card.name(),
                    self.name_of(loser)
                )
            };
            self.log(line, LogKind::Elimination);
        } else {
            self.log(
                format!("{} and {} compare hand cards in secret.", nc, nt),
                LogKind::Spell,
            );
        }
        self.eliminate(loser, "lost a card comparison", Some(loser_card));
    }

    fn resolve_swap_k(&mut self, caster: usize, target: usize) {
        if !self.players[caster].alive || !self.players[target].alive {
            return;
        }
        if self.players[caster].hand.is_empty() || self.players[target].hand.is_empty() {
            return;
        }
        self.forget_hand(caster);
        self.forget_hand(target);
        let ca = self.players[caster].hand.remove(0);
        let cb = self.players[target].hand.remove(0);
        self.players[caster].hand.push(cb);
        self.players[target].hand.push(ca);
        // The human always remembers a card they just handed over or received
        // in a public swap, even though other players only learn their own new card.
        if caster == HUMAN && target != HUMAN {
            self.human_notes.insert(target, ca);
        }
        if target == HUMAN && caster != HUMAN {
            self.human_notes.insert(caster, cb);
        }
        let (nc, nt) = (self.name_of(caster), self.name_of(target));
        self.log(
            format!("{} plays King and swaps hand cards with {}.", nc, nt),
            LogKind::Spell,
        );
    }

    /// Resolve a Fireball hit on `target`. The caster may already be dead if
    /// this was the second target of Kirottu Fireball and the first reflected it.
    fn resolve_fireball(&mut self, caster: usize, target: usize) {
        if !self.players[target].alive || self.players[target].hand.is_empty() {
            return;
        }
        let card = self.players[target].hand.remove(0);
        self.forget_hand(target);
        self.discard.push(card);
        let (nc, nt) = (self.name_of(caster), self.name_of(target));
        self.log(
            format!("The Fireball hits {}! They give up {}.", nt, card.name()),
            LogKind::Spell,
        );

        let caster_alive = self.players[caster].alive;
        match card.rank {
            Rank::Two
            | Rank::Three
            | Rank::Four
            | Rank::Five
            | Rank::Six
            | Rank::Seven
            | Rank::Eight
            | Rank::Nine
            | Rank::Ten => {
                self.apply_damage(target, FIREBALL_DAMAGE, "the Fireball");
                if self.players[target].alive {
                    self.queue.push_front(Step::Refill { target });
                }
            }
            Rank::Jack => {
                self.log(
                    format!(
                        "Narrin kosto! {} takes the blast and may guess {}'s hand in return.",
                        nt, nc
                    ),
                    LogKind::Spell,
                );
                self.apply_damage(target, FIREBALL_DAMAGE, "the Fireball");
                if self.players[target].alive {
                    self.queue.push_front(Step::Refill { target });
                    if self.players[caster].alive && !self.players[caster].hand.is_empty() {
                        self.queue.push_front(Step::RevengeGuess {
                            guesser: target,
                            attacker: caster,
                        });
                    }
                }
            }
            Rank::Queen => {
                if card.is_pata_q() {
                    self.log(
                        format!(
                            "Musta surma! Pata Q turns the fireball into black death. {} takes 2 fire damage and is out!",
                            nt
                        ),
                        LogKind::Elimination,
                    );
                    self.apply_damage_only(target, 2, "Musta surma");
                    self.players[target].final_card = Some(card);
                    self.eliminate(target, "Pata Q was given up to a Fireball (Musta surma)", Some(card));
                } else {
                    self.log(
                        format!(
                            "Kuningattaren katse! {} takes the blast and glimpses {}'s hand.",
                            nt, nc
                        ),
                        LogKind::Spell,
                    );
                    self.apply_damage(target, FIREBALL_DAMAGE, "the Fireball");
                    if self.players[target].alive {
                        self.queue.push_front(Step::Refill { target });
                        if self.players[caster].alive && !self.players[caster].hand.is_empty() {
                            self.queue.push_front(Step::Peek {
                                viewer: target,
                                target: caster,
                                gaze: true,
                            });
                        }
                    }
                }
            }
            Rank::King => {
                self.log(
                    format!(
                        "Kruunun kilpi! {} takes the blast. {} must hand over their own hand card and draw a new one.",
                        nt, nc
                    ),
                    LogKind::Spell,
                );
                self.apply_damage(target, FIREBALL_DAMAGE, "the Fireball");
                if self.players[target].alive {
                    let can_transfer = self.players[caster].alive
                        && !self.players[caster].hand.is_empty();
                    if can_transfer {
                        self.forget_hand(caster);
                        self.forget_hand(target);
                        let given = self.players[caster].hand.remove(0);
                        self.players[target].hand.push(given);
                        if caster == HUMAN && target != HUMAN {
                            // The human gave this card away and knows where it went.
                            self.human_notes.insert(target, given);
                        }
                        let got = if target == HUMAN {
                            format!(" You receive {}.", given.name())
                        } else {
                            String::new()
                        };
                        self.log(
                            format!("{} secretly hands a card to {}.{}", nc, nt, got),
                            LogKind::Info,
                        );
                        if self.draw_one_to_hand(caster, false).is_some() {
                            self.log(
                                format!("{} draws a fresh card.", nc),
                                LogKind::Info,
                            );
                        }
                    } else if self.players[target].hand.is_empty() {
                        self.queue.push_front(Step::Refill { target });
                    }
                }
            }
            Rank::Ace | Rank::Joker => {
                let _ = caster_alive;
                self.log(
                    format!(
                        "Wastapallo! {} turns the Fireball back on {}! {} takes 2 fire damage and drops out of the ritual.",
                        nt, nc, nc
                    ),
                    LogKind::Elimination,
                );
                self.apply_damage(caster, 2, "Wastapallo");
                self.eliminate(caster, "Wastapallo — their own Fireball was turned back", None);
                // Every Ace currently in the discard pile (including the one
                // just spent to reflect, and any Ace left in the caster's hand)
                // is shuffled back into the deck.
                let (aces, rest): (Vec<Card>, Vec<Card>) = self
                    .discard
                    .drain(..)
                    .partition(|c| c.rank == Rank::Ace && c.suit.is_some());
                let n_aces = aces.len();
                self.discard = rest;
                self.deck.extend(aces);
                self.shuffle_deck();
                if n_aces > 0 {
                    self.log(
                        format!(
                            "Wastapallo scatters {} discarded Ace{} back into the deck.",
                            n_aces,
                            if n_aces == 1 { "" } else { "s" }
                        ),
                        LogKind::System,
                    );
                }
                if self.players[target].alive {
                    self.queue.push_front(Step::Refill { target });
                }
            }
        }
    }

    fn apply_guess(&mut self, guesser: usize, target: usize, guess: Guess, source: &str) {
        if !self.players[guesser].alive || !self.players[target].alive {
            return;
        }
        let Some(card) = self.players[target].hand.first().copied() else {
            return;
        };
        let (ng, nt) = (self.name_of(guesser), self.name_of(target));
        if guess.matches(card) {
            self.log(
                format!(
                    "{} guesses {} — correct! {}'s hand card was {}. {} is struck down!",
                    ng,
                    guess.label(),
                    nt,
                    card.name(),
                    nt
                ),
                LogKind::Elimination,
            );
            self.eliminate(target, format!("{} guessed their hand correctly", source), Some(card));
        } else {
            self.log(
                format!(
                    "{} guesses {} — wrong! {}'s hand card stays secret.",
                    ng,
                    guess.label(),
                    nt
                ),
                LogKind::Spell,
            );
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
        // Remove from the highest index down so earlier indices stay valid.
        idxs.sort_unstable_by(|a, b| b.cmp(a));
        let mut returned_cards = Vec::new();
        for idx in idxs {
            let card = self.players[pid].hand.remove(idx);
            returned_cards.push(card);
        }
        // The cards go to the bottom of the deck face down. Pata Q is safe
        // here: its curse only strikes when it is played or forced out by
        // Pikkupaha or Musta surma, not when it is returned to the deck.
        self.forget_hand(pid);
        let mut names = Vec::new();
        for card in returned_cards {
            names.push(card.name());
            self.deck.push_back(card);
        }
        if !names.is_empty() {
            let verb = if pid == HUMAN { "place" } else { "places" };
            self.log(
                format!(
                    "{} {} {} on the bottom of the deck.",
                    self.name_of(pid),
                    verb,
                    names.join(" and ")
                ),
                LogKind::Spell,
            );
        }
        self.recycle_jacks_if_ready();
    }
    // ---- public player actions (human UI & AI both use these) --------------

    pub fn play_plain(&mut self, pid: usize, idx: usize) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        let Some(card) = self.players[pid].hand.get(idx).copied() else {
            return;
        };
        if card.is_pata_q() {
            self.play_pata_q(pid, idx);
            return;
        }
        if card.is_joker() {
            return; // Jokers must be played through a copy or pair.
        }
        self.players[pid].hand.remove(idx);
        self.forget_hand(pid);
        self.discard.push(card);
        self.recycle_jacks_if_ready();
        let name = self.name_of(pid);
        match card.rank {
            Rank::Eight => {
                self.players[pid].shield_8 = true;
                self.log(
                    format!(
                        "{} plays {} and raises an Octet Ward — immune to all spells until their next turn.",
                        name,
                        card.name()
                    ),
                    LogKind::Spell,
                );
            }
            Rank::Nine => {
                self.log(
                    format!("{} plays {}.", name, card.name()),
                    LogKind::Spell,
                );
            }
            Rank::Three | Rank::Four | Rank::Five | Rank::Six | Rank::Seven => {
                self.log(
                    format!(
                        "{} plays {} on its own. Without a matching partner it has no spell.",
                        name,
                        card.name()
                    ),
                    LogKind::Spell,
                );
            }
            _ => {
                self.log(
                    format!("{} plays {}.", name, card.name()),
                    LogKind::Spell,
                );
            }
        }
        self.drive();
    }

    pub fn pass_turn(&mut self, pid: usize) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        let name = self.name_of(pid);
        self.log(
            format!("{} has no safe legal play and passes.", name),
            LogKind::Info,
        );
        self.drive();
    }

    pub fn play_pata_q(&mut self, pid: usize, idx: usize) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        let Some(card) = self.players[pid].hand.get(idx).copied() else {
            return;
        };
        if !card.is_pata_q() {
            return;
        }
        self.players[pid].hand.remove(idx);
        self.forget_hand(pid);
        self.discard.push(card);
        let name = self.name_of(pid);
        self.log(
            format!(
                "{} plays Pata Q — the highest card in the game — and the Queen's curse claims them!",
                name
            ),
            LogKind::Elimination,
        );
        self.players[pid].final_card = Some(card);
        self.eliminate(pid, "played Pata Q", Some(card));
        self.drive();
    }

    pub fn play_two(&mut self, pid: usize, idx: usize, target: usize) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        let Some(card) = self.players[pid].hand.get(idx).copied() else {
            return;
        };
        if card.rank != Rank::Two {
            return;
        }
        self.players[pid].hand.remove(idx);
        self.forget_hand(pid);
        self.discard_card(card);
        let (name, tname) = (self.name_of(pid), self.name_of(target));
        // Since the player holds one remaining hand card after playing the 2,
        // at least one other card is available for comparison.
        let other = self.players[pid].hand.first().copied();
        self.log(
            format!(
                "{} plays {} and compares hand cards secretly with {}.",
                name,
                card.name(),
                tname
            ),
            LogKind::Spell,
        );
        debug_assert!(other.is_some());
        self.queue.push_back(Step::Compare2 { caster: pid, target });
        self.drive();
    }

    pub fn play_eight(&mut self, pid: usize, idx: usize) {
        self.play_plain(pid, idx);
    }

    pub fn play_ten(&mut self, pid: usize, idx: usize) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        let Some(card) = self.players[pid].hand.get(idx).copied() else {
            return;
        };
        if card.rank != Rank::Ten {
            return;
        }
        self.players[pid].hand.remove(idx);
        self.forget_hand(pid);
        self.discard_card(card);
        let name = self.name_of(pid);
        self.log(
            format!(
                "{} plays {}. Draw 2 cards, then return 2 to the bottom of the deck.",
                name,
                card.name()
            ),
            LogKind::Spell,
        );
        self.queue.push_back(Step::BottomDraw { caster: pid });
        self.drive();
    }

    pub fn play_jack(&mut self, pid: usize, idx: usize, target: usize, guess: Guess) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        let Some(card) = self.players[pid].hand.get(idx).copied() else {
            return;
        };
        if card.rank != Rank::Jack {
            return;
        }
        self.players[pid].hand.remove(idx);
        self.forget_hand(pid);
        self.discard_card(card);
        let (name, tname) = (self.name_of(pid), self.name_of(target));
        self.log(
            format!(
                "{} plays {} on {} and guesses: \"{}\".",
                name,
                card.name(),
                tname,
                guess.label()
            ),
            LogKind::Spell,
        );
        if self.players[target].fire_shield {
            self.players[target].fire_shield = false;
            self.log(
                format!(
                    "Tulikilpi flares around {}! {}'s guess is deflected and {} takes 1 fire damage.",
                    tname, name, name
                ),
                LogKind::Spell,
            );
            self.apply_damage(pid, 1, "Tulikilpi");
        } else {
            self.apply_guess(pid, target, guess, "Jack's guess");
        }
        self.drive();
    }

    pub fn play_queen(&mut self, pid: usize, idx: usize, target: usize) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        let Some(card) = self.players[pid].hand.get(idx).copied() else {
            return;
        };
        if card.rank != Rank::Queen || card.is_pata_q() {
            return;
        }
        self.players[pid].hand.remove(idx);
        self.forget_hand(pid);
        self.discard_card(card);
        let (name, tname) = (self.name_of(pid), self.name_of(target));
        self.log(
            format!("{} plays {} and peers at {}'s hand.", name, card.name(), tname),
            LogKind::Spell,
        );
        self.queue.push_back(Step::Peek {
            viewer: pid,
            target,
            gaze: false,
        });
        self.drive();
    }

    pub fn play_king(&mut self, pid: usize, idx: usize, target: usize) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        let Some(card) = self.players[pid].hand.get(idx).copied() else {
            return;
        };
        if card.rank != Rank::King {
            return;
        }
        self.players[pid].hand.remove(idx);
        self.forget_hand(pid);
        self.discard_card(card);
        self.queue.push_back(Step::SwapK { caster: pid, target });
        self.drive();
    }

    pub fn play_ace(&mut self, pid: usize, idx: usize, target: usize) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        let Some(card) = self.players[pid].hand.get(idx).copied() else {
            return;
        };
        if card.rank != Rank::Ace {
            return;
        }
        self.players[pid].hand.remove(idx);
        self.forget_hand(pid);
        self.discard_card(card);
        let (name, tname) = (self.name_of(pid), self.name_of(target));
        self.log(
            format!("{} plays {} and casts Fireball at {}!", name, card.name(), tname),
            LogKind::Spell,
        );
        self.queue.push_back(Step::Fireball { caster: pid, target });
        self.drive();
    }

    pub fn play_joker_copy(
        &mut self,
        pid: usize,
        joker_idx: usize,
        copy: CopySpell,
        target: Option<usize>,
        guess: Option<Guess>,
    ) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        if !self.joker_can_copy_spell(pid, joker_idx) {
            return;
        }
        let Some(card) = self.players[pid].hand.get(joker_idx).copied() else {
            return;
        };
        if !card.is_joker() {
            return;
        }
        self.players[pid].hand.remove(joker_idx);
        self.forget_hand(pid);
        self.discard_card(card);
        let name = self.name_of(pid);
        self.log(
            format!(
                "{} plays Joker as {} — the Master Veleho borrows a spell!",
                name,
                copy.name()
            ),
            LogKind::Spell,
        );
        match copy {
            CopySpell::Eight => {
                self.players[pid].shield_8 = true;
                self.log(
                    format!("{} gains the Octet Ward until their next turn.", name),
                    LogKind::Spell,
                );
            }
            CopySpell::Ten => {
                self.queue.push_back(Step::BottomDraw { caster: pid });
            }
            CopySpell::Two => {
                if let Some(t) = target {
                    let tname = self.name_of(t);
                    self.log(
                        format!("The Joker mimics 2: {} compares hand cards with {}.", name, tname),
                        LogKind::Spell,
                    );
                    self.queue.push_back(Step::Compare2 { caster: pid, target: t });
                }
            }
            CopySpell::Jack => {
                if let (Some(t), Some(g)) = (target, guess) {
                    let tname = self.name_of(t);
                    self.log(
                        format!(
                            "The Joker mimics Jack: {} guesses \"{}\" against {}.",
                            name,
                            g.label(),
                            tname
                        ),
                        LogKind::Spell,
                    );
                    if self.players[t].fire_shield {
                        self.players[t].fire_shield = false;
                        self.log(
                            format!(
                                "Tulikilpi flares around {}! The stolen guess is deflected and {} takes 1 fire damage.",
                                tname, name
                            ),
                            LogKind::Spell,
                        );
                        self.apply_damage(pid, 1, "Tulikilpi");
                    } else {
                        self.apply_guess(pid, t, g, "Jack's guess");
                    }
                }
            }
            CopySpell::Queen => {
                if let Some(t) = target {
                    let tname = self.name_of(t);
                    self.log(
                        format!("The Joker mimics Queen: {} peers at {}'s hand.", name, tname),
                        LogKind::Spell,
                    );
                    self.queue.push_back(Step::Peek {
                        viewer: pid,
                        target: t,
                        gaze: false,
                    });
                }
            }
            CopySpell::King => {
                if let Some(t) = target {
                    self.queue.push_back(Step::SwapK { caster: pid, target: t });
                }
            }
            CopySpell::Ace => {
                if let Some(t) = target {
                    let tname = self.name_of(t);
                    self.log(
                        format!("The Joker mimics Ace: {} hurls a Fireball at {}!", name, tname),
                        LogKind::Spell,
                    );
                    self.queue.push_back(Step::Fireball { caster: pid, target: t });
                }
            }
        }
        self.drive();
    }

    pub fn play_black_pair(&mut self, pid: usize, indices: [usize; 2], spell: BlackSpell, targets: &[usize]) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        let Some(info) = self.pair_info(pid) else {
            return;
        };
        if info.color != PairColor::Black || indices.sorted_indices() != [0, 1] {
            return;
        }
        if targets.len() != spell.target_count() {
            return;
        }
        let name = self.name_of(pid);
        let cards = self.remove_pair_cards(pid, indices);
        let names = cards.iter().map(|c| c.name()).collect::<Vec<_>>().join(" + ");
        self.log(
            format!(
                "{} invokes BLACK MAGIC with {} — {}!",
                name,
                names,
                spell.name()
            ),
            LogKind::Spell,
        );
        self.replenish_if_empty(pid);
        match spell {
            BlackSpell::KirottuFireball => {
                self.queue.push_back(Step::SelfDamage {
                    caster: pid,
                    amount: 1,
                    label: "Kirottu Fireball".to_string(),
                });
                for &t in targets {
                    self.queue.push_back(Step::Fireball { caster: pid, target: t });
                }
            }
            BlackSpell::Pikkupaha => {
                self.queue.push_back(Step::SelfDamage {
                    caster: pid,
                    amount: pip_sum_damage(info.pip_sum),
                    label: format!("Pikkupaha (pip sum {})", info.pip_sum),
                });
                if let Some(&t) = targets.first() {
                    self.queue.push_back(Step::Pikkupaha { target: t });
                }
            }
            BlackSpell::VeijariHeitto => {
                self.queue.push_back(Step::SelfDamage {
                    caster: pid,
                    amount: pip_sum_damage(info.pip_sum),
                    label: format!("Veijariheitto (pip sum {})", info.pip_sum),
                });
                if targets.len() == 2 {
                    self.queue.push_back(Step::SwapPair {
                        a: targets[0],
                        b: targets[1],
                    });
                }
            }
        }
        self.drive();
    }

    pub fn play_red_pair(&mut self, pid: usize, indices: [usize; 2], spell: RedSpell) {
        if self.phase == Phase::GameOver || self.awaiting.is_some() {
            return;
        }
        let Some(info) = self.pair_info(pid) else {
            return;
        };
        if info.color != PairColor::Red || indices.sorted_indices() != [0, 1] {
            return;
        }
        let name = self.name_of(pid);
        let cards = self.remove_pair_cards(pid, indices);
        let names = cards.iter().map(|c| c.name()).collect::<Vec<_>>().join(" + ");
        self.log(
            format!(
                "{} invokes PROTECTION MAGIC with {} — {}!",
                name,
                names,
                spell.name()
            ),
            LogKind::Spell,
        );
        match spell {
            RedSpell::Tulikilpi => {
                self.players[pid].fire_shield = true;
                self.log(
                    format!(
                        "Tulikilpi crackles around {}: the next Jack aimed at them will burn its caster.",
                        name
                    ),
                    LogKind::Spell,
                );
            }
            RedSpell::BubbleShield => {
                self.players[pid].bubble = true;
                self.log(
                    format!(
                        "A Bubble Shield seals {} away from black magic for the rest of the game.",
                        name
                    ),
                    LogKind::Spell,
                );
            }
            RedSpell::HovinTurva => {
                self.players[pid].court_ward = true;
                self.log(
                    format!(
                        "Hovin turva surrounds {}: face-card spells cannot target them until their next turn.",
                        name
                    ),
                    LogKind::Spell,
                );
            }
        }
        self.replenish_if_empty(pid);
        self.drive();
    }


    fn remove_pair_cards(&mut self, pid: usize, indices: [usize; 2]) -> Vec<Card> {
        let mut idxs = indices;
        idxs.sort_unstable_by(|a, b| b.cmp(a));
        let mut cards = Vec::new();
        for idx in idxs {
            if idx < self.players[pid].hand.len() {
                cards.push(self.players[pid].hand.remove(idx));
            }
        }
        self.forget_hand(pid);
        let mut out = Vec::new();
        for card in cards {
            self.discard.push(card);
            out.push(card);
        }
        self.recycle_jacks_if_ready();
        out
    }

    // ---- resolving human pauses --------------------------------------------

    pub fn submit_bottom(&mut self, indices: &[usize]) {
        let Some(Await::Bottom { count }) = self.awaiting else {
            return;
        };
        let mut unique: Vec<usize> = indices.to_vec();
        unique.sort_unstable();
        unique.dedup();
        if unique.len() != count || unique.iter().any(|&i| i >= self.players[HUMAN].hand.len()) {
            return;
        }
        self.awaiting = None;
        let pid = self.current;
        self.apply_bottom(pid, &unique);
        self.drive();
    }

    pub fn submit_revenge_guess(&mut self, guess: Option<Guess>) {
        let Some(Await::RevengeGuess { attacker }) = self.awaiting else {
            return;
        };
        self.awaiting = None;
        if let Some(g) = guess {
            self.apply_guess(HUMAN, attacker, g, "Narrin kosto");
        } else {
            self.log("You decline the vengeful guess.", LogKind::Info);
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
}

trait SortedIndices {
    fn sorted_indices(self) -> [usize; 2];
}
impl SortedIndices for [usize; 2] {
    fn sorted_indices(mut self) -> [usize; 2] {
        if self[0] > self[1] {
            self.swap(0, 1);
        }
        self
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
            p.shield_8 = false;
            p.court_ward = false;
            p.fire_shield = false;
            p.bubble = false;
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
        g.log.clear();
        g.winners.clear();
        g.end_reason = None;
        g.jacks_recycled = false;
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
        g.jacks_recycled = false;
        g.winners.clear();
        g.end_reason = None;
        g.ai_memory = vec![AiMemory::default(); 4];
        g.human_notes.clear();
        for p in &mut g.players {
            p.alive = true;
            p.eliminated_reason = None;
            p.final_card = None;
        }
    }

    fn solver(g: &mut Game) {
        // Satisfy any pauses that need the human brain (simulated by the AI).
        loop {
            match g.awaiting.clone() {
                Some(Await::Bottom { count }) => {
                    let picks = g.ai_choose_bottom(HUMAN, count);
                    g.submit_bottom(&picks);
                }
                Some(Await::RevengeGuess { attacker }) => {
                    let guess = g.ai_choose_guess(HUMAN, attacker);
                    g.submit_revenge_guess(guess);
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

    #[test]
    fn new_game_is_sane() {
        let g = Game::new_game(12345);
        assert_eq!(g.players.len(), 4);
        assert_eq!(g.players[HUMAN].hand.len(), 2, "starts with 1 dealt + 1 turn draw");
        assert_eq!(g.players[1].hand.len(), 1);
        assert_eq!(g.deck.len(), 49);
        assert_eq!(total_cards(&g), 54);
        assert_eq!(g.current, HUMAN);
        assert_eq!(g.phase, Phase::HumanTurn);
        for p in &g.players {
            assert_eq!(p.hp, MAX_HP);
            assert!(p.alive);
        }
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
        assert!(c("QS").is_pata_q());
        assert!(!c("QH").is_pata_q());
        assert_eq!(Card::from_id(11), c("QS"));
        assert!(joker(1).is_joker());
        assert_eq!(c("QS").name(), "Pata Q (Queen of Spades)");
        assert!(c("AH").is_red() && c("AD").is_red());
        assert!(c("AS").is_black() && c("AC").is_black());
    }

    #[test]
    fn pair_detection() {
        let mut g = table();
        deal(&mut g, [vec![c("3C"), c("5S")], vec![], vec![], vec![]]);
        let info = g.pair_info(HUMAN).unwrap();
        assert_eq!(info.color, PairColor::Black);
        assert_eq!(info.pip_sum, 8);

        deal(&mut g, [vec![c("3H"), c("7D")], vec![], vec![], vec![]]);
        let info = g.pair_info(HUMAN).unwrap();
        assert_eq!(info.color, PairColor::Red);
        assert_eq!(info.pip_sum, 10);

        // Mixed colours are not a pair.
        deal(&mut g, [vec![c("3C"), c("5H")], vec![], vec![], vec![]]);
        assert!(g.pair_info(HUMAN).is_none());

        // Joker substitutes the other 3-7 card; counts as 3 for pip sums.
        deal(&mut g, [vec![c("6D"), joker(0)], vec![], vec![], vec![]]);
        let info = g.pair_info(HUMAN).unwrap();
        assert_eq!(info.color, PairColor::Red);
        assert_eq!(info.pip_sum, 9);

        deal(&mut g, [vec![joker(0), joker(1)], vec![], vec![], vec![]]);
        assert!(g.pair_info(HUMAN).is_none());
        deal(&mut g, [vec![c("9C"), c("4S")], vec![], vec![], vec![]]);
        assert!(g.pair_info(HUMAN).is_none());
    }

    #[test]
    fn nine_is_forced_with_low_magic() {
        let mut g = table();
        deal(&mut g, [vec![c("9C"), c("4S")], vec![c("AH")], vec![c("KH")], vec![c("QH")]]);
        assert_eq!(g.forced_nine_index(HUMAN), Some(0));
        assert!(g.card_playable_basic(HUMAN, 0));
        assert!(!g.card_playable_basic(HUMAN, 1));
        // Without a 3-7, the 9 is not forced and the other card is fine.
        deal(&mut g, [vec![c("9C"), c("KS")], vec![c("AH")], vec![c("KH")], vec![c("QH")]]);
        assert_eq!(g.forced_nine_index(HUMAN), None);
        assert!(g.card_playable_basic(HUMAN, 0));
        assert!(g.card_playable_basic(HUMAN, 1));
    }

    #[test]
    fn joker_eligibility() {
        let mut g = table();
        deal(&mut g, [vec![c("3S"), joker(0)], vec![c("AH")], vec![c("KH")], vec![c("QH")]]);
        // Fewer than 2 aces in discard, other card is not Pata Q:
        // only the pair substitute is legal.
        assert!(!g.joker_can_copy_spell(HUMAN, 1));
        assert_eq!(g.pair_info(HUMAN).unwrap().color, PairColor::Black);
        assert!(g.card_action_available(HUMAN, 1));
        g.discard.push(c("AH"));
        g.discard.push(c("AD"));
        assert!(g.joker_can_copy_spell(HUMAN, 1));
        // Pair with Pata Q always unlocks the Joker's copied spell.
        deal(&mut g, [vec![c("QS"), joker(0)], vec![c("AH")], vec![c("KH")], vec![c("QH")]]);
        assert!(g.joker_can_copy_spell(HUMAN, 1));
        assert!(!g.joker_can_copy_spell(HUMAN, 0), "index 0 is Pata Q, not a Joker");
        assert!(g.pair_info(HUMAN).is_none());
    }

    #[test]
    fn compare_two_rules() {
        // Higher remaining card wins; lower holder drops.
        let mut g = table();
        deal(&mut g, [vec![c("2S"), c("KS")], vec![c("QH")], vec![c("3C")], vec![c("4D")]]);
        g.play_two(HUMAN, 0, 1);
        assert!(!g.players[1].alive);
        assert!(g.players[HUMAN].alive);
        assert!(g.discard.contains(&c("2S")) && g.discard.contains(&c("QH")));

        // Tie: neither drops.
        let mut g = table();
        deal(&mut g, [vec![c("2S"), c("KH")], vec![c("KS")], vec![c("3C")], vec![c("4D")]]);
        g.play_two(HUMAN, 0, 1);
        assert!(g.players[1].alive);
        assert!(g.players[HUMAN].alive);

        // Joker in either hand: nobody drops.
        let mut g = table();
        deal(&mut g, [vec![c("2S"), c("AS")], vec![joker(0)], vec![c("3C")], vec![c("4D")]]);
        g.play_two(HUMAN, 0, 1);
        assert!(g.players[1].alive);
        assert!(g.players[HUMAN].alive);

        // Pata Q beats a King, so the 2-player loses.
        let mut g = table();
        deal(&mut g, [vec![c("2S"), c("KH")], vec![c("QS")], vec![c("3C")], vec![c("4D")]]);
        g.play_two(HUMAN, 0, 1);
        assert!(!g.players[HUMAN].alive);
        assert!(g.players[1].alive);
        assert_eq!(g.players[HUMAN].final_card, Some(c("KH")));
    }

    #[test]
    fn comparisons_between_two_ais_stay_secret() {
        // Morvan's King beats Selene's Pata Q? No — Pata Q wins, so Morvan
        // drops, and the public log must not reveal either hand card.
        let mut g = table();
        deal(&mut g, [vec![c("3C")], vec![c("2S"), c("KH")], vec![c("QS")], vec![c("4D")]]);
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_two(1, 0, 2);
        assert!(!g.players[1].alive, "Morvan's King loses to Pata Q");
        assert!(g.players[2].alive);
        assert!(g.human_notes.is_empty(), "human learns nothing from two AIs comparing");
        let log = g.log.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        assert!(log.contains("Morvan and Selene compare hand cards in secret."));
        assert!(!log.contains("King of Hearts") && !log.contains("Queen of Spades"));
        assert!(!log.contains("Pata Q"), "even the special card must not leak");

        // A secret tie is recorded only in the two participants' memories.
        let mut g = table();
        deal(&mut g, [vec![c("3C")], vec![c("2S"), c("KH")], vec![c("KS")], vec![c("4D")]]);
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_two(1, 0, 2);
        assert!(g.players[1].alive && g.players[2].alive);
        assert!(g.human_notes.is_empty());
        assert_eq!(g.ai_memory[2].known.get(&1), Some(&c("KH")), "Selene saw Morvan's King");
        assert_eq!(
            g.ai_memory[1].known.get(&2),
            None,
            "Selene then drew a fresh card, so Morvan's note on her old hand is cleared"
        );
        let log = g.log.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        assert!(!log.contains("King"), "the tie rank stays out of the chronicle");

        // When the human is one of the two, the result is shown and the
        // opponent's card becomes a SEEN note for the human.
        let mut g = table();
        deal(&mut g, [vec![c("2S"), c("KH")], vec![c("5D")], vec![c("KS")], vec![c("4D")]]);
        g.play_two(HUMAN, 0, 2);
        assert!(g.players[HUMAN].alive && g.players[2].alive);
        assert_eq!(g.human_notes.get(&2), Some(&c("KS")));
        let log = g.log.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        assert!(log.contains("You show King of Hearts. Selene shows King of Spades. A tie"));
    }

    #[test]
    fn jack_guesses_and_pata_q() {
        // Queen guess does not catch Pata Q; Pata Q must be guessed separately.
        let mut g = table();
        deal(&mut g, [vec![c("JS"), c("5D")], vec![c("QS")], vec![c("3C")], vec![c("4D")]]);
        g.play_jack(HUMAN, 0, 1, Guess::Queen);
        assert!(g.players[1].alive);

        let mut g = table();
        deal(&mut g, [vec![c("JS"), c("5D")], vec![c("QS")], vec![c("3C")], vec![c("4D")]]);
        g.play_jack(HUMAN, 0, 1, Guess::PataQ);
        assert!(!g.players[1].alive);

        // A Joker must be guessed specifically as Joker; other guesses miss it.
        let mut g = table();
        deal(&mut g, [vec![c("JS"), c("5D")], vec![joker(0)], vec![c("3C")], vec![c("4D")]]);
        g.play_jack(HUMAN, 0, 1, Guess::Seven);
        assert!(g.players[1].alive, "guessing Seven must not catch a Joker");
        assert_eq!(Guess::countering(joker(0)), Some(Guess::Joker));

        let mut g = table();
        deal(&mut g, [vec![c("JS"), c("5D")], vec![joker(0)], vec![c("3C")], vec![c("4D")]]);
        g.play_jack(HUMAN, 0, 1, Guess::Joker);
        assert!(!g.players[1].alive, "guessing Joker catches a Joker");

        // A plain Queen guess catches a non-spade Queen.
        let mut g = table();
        deal(&mut g, [vec![c("JS"), c("5D")], vec![c("QH")], vec![c("3C")], vec![c("4D")]]);
        g.play_jack(HUMAN, 0, 1, Guess::Queen);
        assert!(!g.players[1].alive);

        // Wrong guess leaves the target alive and hidden.
        let mut g = table();
        deal(&mut g, [vec![c("JS"), c("5D")], vec![c("QH")], vec![c("3C")], vec![c("4D")]]);
        g.play_jack(HUMAN, 0, 1, Guess::King);
        assert!(g.players[1].alive);
        assert_eq!(g.players[1].hand[0], c("QH"), "original card stays in hand");
        assert_eq!(g.players[1].hand.len(), 2, "plus the normal turn draw");
    }

    #[test]
    fn tulikilpi_deflects_jack() {
        let mut g = table();
        deal(&mut g, [vec![c("JS"), c("5D")], vec![c("QH")], vec![c("3C")], vec![c("4D")]]);
        g.players[1].fire_shield = true;
        g.play_jack(HUMAN, 0, 1, Guess::Queen);
        assert!(!g.players[1].fire_shield, "shield is consumed");
        assert!(g.players[1].alive, "guess was deflected");
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 1);
    }

    #[test]
    fn queen_peek_and_king_swap() {
        // Human peeks an AI hand.
        let mut g = table();
        deal(&mut g, [vec![c("QH"), c("5D")], vec![c("AC")], vec![c("3C")], vec![c("4D")]]);
        g.play_queen(HUMAN, 0, 1);
        match g.awaiting.clone() {
            Some(Await::Reveal { card, .. }) => assert_eq!(card, c("AC")),
            other => panic!("expected reveal, got {:?}", other),
        }
        assert!(g.card_is_known(1, HUMAN).is_none());
        g.ack_reveal();
        assert!(g.phase != Phase::Resolving);
        // The peek leaves the target's card in hand. The next wizard (the
        // target) then takes a normal turn draw, so the hand grows to two.
        assert_eq!(g.players[1].hand[0], c("AC"), "peek does not move the card");
        assert_eq!(g.players[1].hand.len(), 2);

        // AI peeks a human hand and remembers it.
        let mut g = table();
        deal(&mut g, [vec![c("AC"), c("KH")], vec![c("QH"), c("5D")], vec![c("3C")], vec![c("4D")]]);
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_queen(1, 0, HUMAN);
        assert_eq!(g.card_is_known(1, HUMAN), Some(c("AC")), "first card of the hand is remembered");
        assert!(g.awaiting.is_none());
        assert_eq!(g.players[HUMAN].hand, vec![c("AC"), c("KH")]);

        // Human King swaps their remaining card with an AI's card.
        let mut g = table();
        deal(&mut g, [vec![c("KH"), c("5D")], vec![c("AC")], vec![c("3C")], vec![c("4D")]]);
        g.play_king(HUMAN, 0, 1);
        assert_eq!(g.players[HUMAN].hand, vec![c("AC")]);
        assert_eq!(g.players[1].hand[0], c("5D"), "received the human's other card");
        assert_eq!(g.players[1].hand.len(), 2, "plus the target's turn draw");
        assert!(g.discard.contains(&c("KH")));
    }

    #[test]
    fn ten_draws_two_and_bottoms_two() {
        let mut g = table();
        deal(&mut g, [vec![c("10H"), c("5D")], vec![c("AC")], vec![c("3C")], vec![c("4D")]]);
        // Put known cards on top of the deck.
        let top1 = c("2S");
        let top2 = c("7C");
        g.deck.retain(|x| *x != top1 && *x != top2);
        g.deck.push_front(top1);
        g.deck.push_front(top2);
        let deck_before = g.deck.len();
        g.play_ten(HUMAN, 0);
        match g.awaiting {
            Some(Await::Bottom { count: 2 }) => {}
            ref other => panic!("expected bottom choice, got {:?}", other),
        }
        assert_eq!(g.players[HUMAN].hand.len(), 3);
        assert!(g.players[HUMAN].hand.contains(&top1));
        assert!(g.players[HUMAN].hand.contains(&top2));
        // Bottom 5D and 2S; keep 7C.
        let idx_5d = g.players[HUMAN].hand.iter().position(|x| *x == c("5D")).unwrap();
        let idx_2s = g.players[HUMAN].hand.iter().position(|x| *x == top1).unwrap();
        g.submit_bottom(&[idx_5d, idx_2s]);
        // Next wizard's turn draw removes one more card, but the two returned
        // cards are on the bottom of the deck and 7C stays in hand.
        assert_eq!(g.players[HUMAN].hand, vec![top2]);
        // Draw 2 then return 2 leaves the deck size unchanged; only the next
        // wizard's turn draw removes one more card. Both returned cards sit at
        // the bottom of the deck.
        assert_eq!(g.deck.len(), deck_before - 1);
        let bottom_two: Vec<Card> = g.deck.iter().rev().take(2).copied().collect();
        assert!(bottom_two.contains(&top1) && bottom_two.contains(&c("5D")));
        assert!(!g.discard.contains(&top1));
        assert!(g.discard.contains(&c("10H")));
    }

    #[test]
    fn ten_bottoming_pata_q_is_safe() {
        let mut g = table();
        deal(&mut g, [vec![c("10H"), c("QS")], vec![c("AC")], vec![c("3C")], vec![c("4D")]]);
        g.play_ten(HUMAN, 0);
        assert!(matches!(g.awaiting, Some(Await::Bottom { count: 2 })));
        let hand = g.players[HUMAN].hand.clone();
        let i_qs = hand.iter().position(|x| *x == c("QS")).unwrap();
        let i_other = hand.iter().position(|x| *x != c("QS")).unwrap();
        let kept = hand.iter().enumerate().find(|(i, _)| *i != i_qs && *i != i_other).unwrap().1;
        g.submit_bottom(&[i_qs, i_other]);
        assert!(g.players[HUMAN].alive, "returning Pata Q to the bottom is safe");
        assert!(!g.discard.contains(&c("QS")), "Pata Q goes to the deck, not the discard pile");
        assert_eq!(g.deck.back().copied(), Some(c("QS")), "Pata Q is placed on the bottom of the deck");
        assert_eq!(g.players[HUMAN].hand, vec![*kept]);
        assert_eq!(g.pata_q_location(), "Deck");
    }

    #[test]
    fn fireball_vs_number_draws_replacement_and_damages() {
        let mut g = table();
        deal(&mut g, [vec![c("AS"), c("5D")], vec![c("7C")], vec![c("3C")], vec![c("4D")]]);
        let top = c("KH");
        g.deck.retain(|x| *x != top);
        g.deck.push_front(top);
        g.play_ace(HUMAN, 0, 1);
        assert_eq!(g.players[1].hp, MAX_HP - 1);
        assert!(g.players[1].alive);
        assert_eq!(g.players[1].hand[0], top, "target draws a replacement");
        // The target is next in turn order, so they also take their turn draw.
        assert_eq!(g.players[1].hand.len(), 2);
        assert!(g.discard.contains(&c("7C")) && g.discard.contains(&c("AS")));
        assert_eq!(g.players[HUMAN].hand, vec![c("5D")]);
    }

    #[test]
    fn fireball_qs_is_musta_surma() {
        let mut g = table();
        deal(&mut g, [vec![c("AS"), c("5D")], vec![c("QS")], vec![c("3C")], vec![c("4D")]]);
        g.play_ace(HUMAN, 0, 1);
        assert!(!g.players[1].alive);
        assert_eq!(g.players[1].hp, MAX_HP - 2);
        assert_eq!(g.players[1].final_card, Some(c("QS")));
        assert!(g.discard.contains(&c("QS")));
        assert!(g.players[HUMAN].alive);
    }

    #[test]
    fn fireball_vs_jack_revenge_is_automatic_for_ai() {
        // An AI that did not see the attacker's remaining card guesses from
        // public information; the turn always resolves without a human pause.
        let mut g = table();
        deal(&mut g, [vec![c("AS"), c("KH")], vec![c("JC")], vec![c("3C")], vec![c("4D")]]);
        g.play_ace(HUMAN, 0, 1);
        assert_eq!(g.players[1].hp, MAX_HP - 1, "AI victim took the fireball");
        assert!(g.awaiting.is_none());
        // The victim discarded the Jack, drew a replacement, and then took
        // their own turn draw because they are next in order.
        assert_eq!(g.players[1].hand.len(), 2);
        if g.players[1].alive {
            // The AI's random guess missed; both wizards remain.
            assert!(g.players[HUMAN].alive);
        } else {
            // The AI happened to guess the human's King; Narrin kosto killed
            // the attacker. Either way the target got a replacement.
            assert!(!g.players[HUMAN].alive);
        }
        assert!(g.log.iter().any(|e| e.text.contains("Narrin kosto")));
        assert_eq!(total_cards(&g), 54);
    }

    #[test]
    fn fireball_vs_jack_human_gets_revenge_prompt() {
        // AI casts fireball at the human, who holds a Jack and can guess back.
        let mut g = table();
        deal(&mut g, [vec![c("JC")], vec![c("AS"), c("KH")], vec![c("3C")], vec![c("4D")]]);
        g.current = 1;
        g.phase = Phase::AiTurn;
        let top = c("2D");
        g.deck.retain(|x| *x != top);
        g.deck.push_front(top);
        g.play_ace(1, 0, HUMAN);
        match g.awaiting {
            Some(Await::RevengeGuess { attacker }) => assert_eq!(attacker, 1),
            ref other => panic!("expected revenge guess, got {:?}", other),
        }
        g.submit_revenge_guess(Some(Guess::King));
        assert!(!g.players[1].alive, "human guessed the AI's remaining King");
        assert!(g.players[HUMAN].alive);
        // Human drew a replacement after the guess.
        assert!(g.players[HUMAN].hand.contains(&top));
    }

    #[test]
    fn fireball_vs_queen_gazes_and_vs_king_shields() {
        // Queen: AI victim peeks the caster's remaining card and remembers it.
        let mut g = table();
        deal(&mut g, [vec![c("AS"), c("7H")], vec![c("QD")], vec![c("3C")], vec![c("4D")]]);
        g.play_ace(HUMAN, 0, 1);
        assert_eq!(g.players[1].hp, MAX_HP - 1);
        assert_eq!(g.card_is_known(1, HUMAN), Some(c("7H")));
        // Replacement drawn, then the victim's own turn draw adds another.
        assert_eq!(g.players[1].hand.len(), 2);
        assert_ne!(g.players[1].hand[0], c("QD"), "the Queen was discarded");

        // King: the target takes damage, receives the attacker's hand card,
        // and the attacker draws a replacement.
        let mut g = table();
        deal(&mut g, [vec![c("AS"), c("7H")], vec![c("KC")], vec![c("3C")], vec![c("4D")]]);
        let top = c("2D");
        g.deck.retain(|x| *x != top);
        g.deck.push_front(top);
        g.play_ace(HUMAN, 0, 1);
        assert_eq!(g.players[1].hp, MAX_HP - 1);
        assert_eq!(g.players[1].hand[0], c("7H"), "target received the attacker's card");
        assert_eq!(g.players[1].hand.len(), 2, "plus their own turn draw");
        assert!(!g.players[1].hand.contains(&c("KC")));
        assert_eq!(g.players[HUMAN].hand, vec![top]);
    }

    #[test]
    fn fireball_wastapallo_reflects_and_returns_aces() {
        for response in [c("AH"), joker(0)] {
            let mut g = table();
            deal(&mut g, [vec![c("AS"), c("9C")], vec![response], vec![c("3C")], vec![c("4D")]]);
            // Third Ace is already resting in the discard pile.
            let extra_ace = c("AD");
            g.deck.retain(|x| *x != extra_ace);
            g.discard.push(extra_ace);
            g.play_ace(HUMAN, 0, 1);
            assert!(!g.players[HUMAN].alive, "attacker is knocked out by Wastapallo");
            assert_eq!(g.players[HUMAN].hp, MAX_HP - 2);
            assert!(g.players[1].alive, "target survives");
            // Replacement drawn, then the target's own turn draw.
            assert_eq!(g.players[1].hand.len(), 2);
            assert!(!g.players[1].hand.contains(&response), "the response card was given up");
            if response == joker(0) {
                assert!(g.discard.contains(&joker(0)), "Joker is not an Ace and stays discarded");
            }
            // All physical Aces that were discarded are back in the deck (or
            // have just been redrawn as replacements); none remain discarded.
            assert_eq!(g.discard.iter().filter(|x| x.rank == Rank::Ace).count(), 0);
            let aces_in_play = g.deck.iter().filter(|x| x.rank == Rank::Ace).count()
                + g.players.iter().map(|p| p.hand.iter().filter(|x| x.rank == Rank::Ace).count()).sum::<usize>();
            assert_eq!(aces_in_play, 4, "all four physical Aces are out of the discard pile");
            assert_eq!(total_cards(&g), 54);
        }
    }

    #[test]
    fn black_magic_spells() {
        // Kirottu Fireball: 1 self damage, then fireballs at two targets.
        let mut g = table();
        deal(&mut g, [vec![c("3C"), c("5S")], vec![c("9C")], vec![c("4D")], vec![c("6H")]]);
        g.play_black_pair(HUMAN, [0, 1], BlackSpell::KirottuFireball, &[1, 2]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - 1);
        assert_eq!(g.players[1].hp, MAX_HP - 1);
        assert_eq!(g.players[2].hp, MAX_HP - 1);
        assert_eq!(g.players[3].hp, MAX_HP);
        assert_eq!(g.players[HUMAN].hand.len(), 1, "empty hand draws a replacement");

        // Pikkupaha: pip-sum self damage, target discards and redraws.
        let mut g = table();
        deal(&mut g, [vec![c("3C"), c("7S")], vec![c("KH")], vec![c("4D")], vec![c("6H")]]);
        let top = c("2D");
        g.deck.retain(|x| *x != top);
        g.deck.push_front(top);
        g.play_black_pair(HUMAN, [0, 1], BlackSpell::Pikkupaha, &[1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - pip_sum_damage(10));
        // The empty-handed caster drew the prepared top card (2D) as their
        // replacement; the Pikkupaha victim then drew the next card.
        assert_eq!(g.players[HUMAN].hand, vec![top]);
        assert!(!g.players[1].hand.contains(&c("KH")), "victim discarded their card");
        assert_eq!(g.players[1].hand.len(), 2, "fresh replacement + own turn draw");
        assert!(g.discard.contains(&c("KH")));

        // Pikkupaha discarding Pata Q eliminates its holder, no redraw.
        let mut g = table();
        deal(&mut g, [vec![c("3C"), c("7S")], vec![c("QS")], vec![c("QH")], vec![c("4D")]]);
        g.play_black_pair(HUMAN, [0, 1], BlackSpell::Pikkupaha, &[1]);
        assert!(!g.players[1].alive);
        assert!(g.players[1].hand.is_empty());
        assert_eq!(g.players[1].final_card, Some(c("QS")));

        // Veijariheitto: pip-sum self damage, two targets swap hand cards.
        let mut g2 = table();
        deal(&mut g2, [vec![c("4C"), c("6S")], vec![c("KH")], vec![c("3D")], vec![c("2S")]]);
        g2.play_black_pair(HUMAN, [0, 1], BlackSpell::VeijariHeitto, &[1, 2]);
        assert_eq!(g2.players[HUMAN].hp, MAX_HP - pip_sum_damage(10));
        // Player 1 is next, so after receiving 3D they also take their turn draw.
        assert_eq!(g2.players[1].hand[0], c("3D"));
        assert_eq!(g2.players[1].hand.len(), 2);
        assert_eq!(g2.players[2].hand, vec![c("KH")]);
    }

    #[test]
    fn pikkupaha_pip_sum_with_joker_counts_joker_as_three() {
        let mut g = table();
        deal(&mut g, [vec![c("7S"), joker(0)], vec![c("KH")], vec![c("3C")], vec![c("4D")]]);
        g.play_black_pair(HUMAN, [0, 1], BlackSpell::Pikkupaha, &[1]);
        assert_eq!(g.players[HUMAN].hp, MAX_HP - pip_sum_damage(10));
        assert_eq!(pip_sum_damage(7), 1);
        assert_eq!(pip_sum_damage(10), 2);
        assert_eq!(pip_sum_damage(13), 3);
    }

    #[test]
    fn black_magic_self_knockout_still_resolves() {
        let mut g = table();
        deal(&mut g, [vec![c("3C"), c("7S")], vec![c("KH")], vec![c("5D")], vec![c("4D")]]);
        g.players[HUMAN].hp = 2;
        g.play_black_pair(HUMAN, [0, 1], BlackSpell::Pikkupaha, &[1]);
        assert!(!g.players[HUMAN].alive, "10 pips (2 damage) at 2 HP knocks out the caster");
        // The target still discarded their card and drew a replacement; since
        // they are next in order they also drew their turn card.
        assert_eq!(g.players[1].hand.len(), 2);
        assert!(!g.players[1].hand.contains(&c("KH")), "target still discarded and redrew");
    }

    #[test]
    fn protection_magic_statuses() {
        let mut g = table();
        deal(&mut g, [vec![c("3H"), c("5D")], vec![c("9C")], vec![c("4D")], vec![c("6H")]]);
        g.play_red_pair(HUMAN, [0, 1], RedSpell::BubbleShield);
        assert!(g.players[HUMAN].bubble);
        assert_eq!(g.players[HUMAN].hand.len(), 1);
        assert!(g.valid_targets(1, TargetKind::BlackMagic).iter().all(|&t| t != HUMAN));
        assert!(g.valid_targets(1, TargetKind::Fireball).contains(&HUMAN));

        let mut g = table();
        deal(&mut g, [vec![c("3H"), c("5D")], vec![c("9C")], vec![c("4D")], vec![c("6H")]]);
        g.play_red_pair(HUMAN, [0, 1], RedSpell::HovinTurva);
        assert!(g.players[HUMAN].court_ward);
        assert!(g.valid_targets(1, TargetKind::Jack).iter().all(|&t| t != HUMAN));
        assert!(g.valid_targets(1, TargetKind::Queen).iter().all(|&t| t != HUMAN));
        assert!(g.valid_targets(1, TargetKind::King).iter().all(|&t| t != HUMAN));
        assert!(g.valid_targets(1, TargetKind::Fireball).contains(&HUMAN));
        assert!(g.valid_targets(1, TargetKind::BlackMagic).contains(&HUMAN));

        let mut g = table();
        deal(&mut g, [vec![c("3H"), c("5D")], vec![c("9C")], vec![c("4D")], vec![c("6H")]]);
        g.play_red_pair(HUMAN, [0, 1], RedSpell::Tulikilpi);
        assert!(g.players[HUMAN].fire_shield);
        g.players[HUMAN].bubble = true;
        g.players[HUMAN].court_ward = true;
        g.players[HUMAN].shield_8 = true;

        // Round wards expire at the start of the owner's next turn; Tulikilpi
        // waits for its trigger and Bubble Shield lasts the rest of the round.
        g.begin_turn(HUMAN);
        assert!(!g.players[HUMAN].court_ward);
        assert!(!g.players[HUMAN].shield_8);
        assert!(g.players[HUMAN].fire_shield, "Tulikilpi persists until triggered");
        assert!(g.players[HUMAN].bubble, "Bubble Shield is permanent");
    }

    #[test]
    fn eight_blocks_everything_until_next_turn() {
        let mut g = table();
        deal(&mut g, [vec![c("8C"), c("KC")], vec![c("AH")], vec![c("3C")], vec![c("4D")]]);
        g.players[1].shield_8 = true;
        assert!(!g.target_allowed(HUMAN, 1, TargetKind::Compare2));
        assert!(!g.target_allowed(HUMAN, 1, TargetKind::Fireball));
        assert!(!g.target_allowed(HUMAN, 1, TargetKind::Jack));
        assert!(!g.target_allowed(HUMAN, 1, TargetKind::BlackMagic));
        assert!(g.target_allowed(HUMAN, 2, TargetKind::Fireball));
        g.players[1].shield_8 = false;
        g.players[1].hand = vec![c("KH")];
        g.current = 0;
        g.begin_turn(1);
        g.players[1].shield_8 = true;
        g.begin_turn(1);
        assert!(!g.players[1].shield_8, "expires at the start of the owner's next turn");
    }

    #[test]
    fn jacks_recycle_once() {
        let mut g = table();
        // Put three Jacks in the discard; the fourth is played from hand.
        deal(&mut g, [vec![c("JS"), c("KC")], vec![c("AH")], vec![c("3C")], vec![c("4D")]]);
        g.discard = vec![c("JH"), c("JD"), c("JC")];
        g.deck.retain(|x| x.rank != Rank::Jack);
        g.play_plain(HUMAN, 0); // plays the Jack of Spades, triggering the recycle
        assert!(g.jacks_recycled);
        assert_eq!(g.discard.iter().filter(|x| x.rank == Rank::Jack).count(), 0);
        let all_jacks = |g: &Game| {
            g.deck.iter().filter(|x| x.rank == Rank::Jack).count()
                + g.players
                    .iter()
                    .map(|p| p.hand.iter().filter(|x| x.rank == Rank::Jack).count())
                    .sum::<usize>()
        };
        assert_eq!(all_jacks(&g), 4, "all four Jacks are back in the deck (or just drawn)");
        // The used Jacks can appear again, but never recycle a second time.
        let jacks: Vec<Card> = g
            .deck
            .iter()
            .chain(g.players.iter().flat_map(|p| p.hand.iter()))
            .copied()
            .filter(|x| x.rank == Rank::Jack)
            .collect();
        g.deck.retain(|x| x.rank != Rank::Jack);
        for p in &mut g.players {
            p.hand.retain(|x| x.rank != Rank::Jack);
        }
        g.discard.extend(jacks.iter().copied());
        g.recycle_jacks_if_ready();
        assert_eq!(g.discard.iter().filter(|x| x.rank == Rank::Jack).count(), 4);
    }

    #[test]
    fn endgame_highest_hand_wins_and_losers_take_shot_damage() {
        let mut g = table();
        deal(&mut g, [vec![c("8C"), c("KH")], vec![c("AH")], vec![c("3C")], vec![c("4D")]]);
        g.deck.clear(); // playing a non-drawing card leaves the deck empty -> game ends
        g.players[1].hp = 1;
        g.play_plain(HUMAN, 0);
        g.ack_reveal(); // not needed, harmless
        // Human played 8, keeps King (13). Others keep A, 3, 4. Deck is empty.
        assert_eq!(g.phase, Phase::GameOver);
        assert_eq!(g.end_reason, Some(EndReason::DeckExhausted));
        assert_eq!(g.winners, vec![HUMAN]);
        // Player 2 ("Selene") with Ace was at 1 HP and is knocked out by the shot.
        assert_eq!(g.players[1].hp, 0);
        assert!(!g.players[1].alive);
        assert_eq!(g.players[2].hp, MAX_HP - SHOT_DAMAGE);
    }

    #[test]
    fn endgame_tie_counts_as_win_for_both() {
        let mut g = table();
        deal(&mut g, [vec![c("8C"), c("KH")], vec![c("KS")], vec![c("3C")], vec![c("4D")]]);
        g.deck.clear();
        g.play_plain(HUMAN, 0);
        assert_eq!(g.phase, Phase::GameOver);
        assert_eq!(g.winners, vec![HUMAN, 1]);
        assert_eq!(g.players[2].hp, MAX_HP - SHOT_DAMAGE);
    }

    #[test]
    fn endgame_pata_q_beats_joker() {
        let mut g = table();
        deal(&mut g, [vec![c("8C"), c("QS")], vec![joker(0)], vec![c("AC")], vec![c("KD")]]);
        g.deck.clear();
        g.play_plain(HUMAN, 0);
        assert_eq!(g.winners, vec![HUMAN]);
    }

    #[test]
    fn endgame_all_aces_and_jokers_in_discard() {
        let mut g = table();
        // Three Aces and both Jokers already in the discard. Human holds the last Ace.
        deal(&mut g, [vec![c("AS"), c("KH")], vec![c("3C")], vec![c("4D")], vec![c("5H")]]);
        g.discard = vec![c("AH"), c("AD"), c("AC"), joker(0), joker(1)];
        g.players[1].hand = vec![c("6S")];
        deal2_keep_discard(&mut g);
        g.play_ace(HUMAN, 0, 2);
        // Fireball resolved; with all 4 aces + both jokers in discard, the ritual ends.
        assert_eq!(g.phase, Phase::GameOver);
        assert_eq!(g.end_reason, Some(EndReason::RitualComplete));
        assert!(g.winners.contains(&HUMAN));
    }

    fn deal2_keep_discard(g: &mut Game) {
        // Helper used only by the ritual test to restore deck without wiping discard.
        let top = c("7C");
        g.deck.clear();
        g.deck.push_back(top);
        for id in 20..40u8 {
            if !g.discard.contains(&Card::from_id(id))
                && !g.players.iter().any(|p| p.hand.contains(&Card::from_id(id)))
            {
                g.deck.push_back(Card::from_id(id));
            }
        }
    }

    #[test]
    fn sole_survivor_wins_immediately() {
        let mut g = table();
        deal(&mut g, [vec![c("JS"), c("5D")], vec![c("QH")], vec![c("3C")], vec![c("4D")]]);
        g.players[2].alive = false;
        g.players[3].alive = false;
        g.play_jack(HUMAN, 0, 1, Guess::Queen);
        assert_eq!(g.phase, Phase::GameOver);
        assert_eq!(g.end_reason, Some(EndReason::SoleSurvivor));
        assert_eq!(g.winners, vec![HUMAN]);
    }

    #[test]
    fn playing_pata_q_is_suicide() {
        let mut g = table();
        deal(&mut g, [vec![c("QS"), c("5D")], vec![c("7H")], vec![c("3C")], vec![c("4D")]]);
        g.play_plain(HUMAN, 0); // routes through play_pata_q
        assert!(!g.players[HUMAN].alive);
        assert!(g.discard.contains(&c("QS")) && g.discard.contains(&c("5D")));
        assert_eq!(g.players[HUMAN].final_card, Some(c("QS")));
    }

    #[test]
    fn joker_copies_spells() {
        // Joker as Ace casts a fireball and is discarded as a Joker.
        let mut g = table();
        deal(&mut g, [vec![c("QS"), joker(0)], vec![c("7C")], vec![c("3C")], vec![c("4D")]]);
        g.play_joker_copy(HUMAN, 1, CopySpell::Ace, Some(1), None);
        assert_eq!(g.players[1].hp, MAX_HP - 1);
        assert!(g.discard.contains(&joker(0)));
        assert_eq!(g.players[HUMAN].hand, vec![c("QS")], "Pata Q stays in hand");

        // Joker as Jack with a guess.
        let mut g = table();
        deal(&mut g, [vec![c("QS"), joker(0)], vec![c("KH")], vec![c("3C")], vec![c("4D")]]);
        g.play_joker_copy(HUMAN, 1, CopySpell::Jack, Some(1), Some(Guess::King));
        assert!(!g.players[1].alive);

        // Joker as 10: human chooses two cards to bottom, keeps one.
        let mut g = table();
        deal(&mut g, [vec![c("QS"), joker(0)], vec![c("KH")], vec![c("3C")], vec![c("4D")]]);
        g.play_joker_copy(HUMAN, 1, CopySpell::Ten, None, None);
        assert!(matches!(g.awaiting, Some(Await::Bottom { count: 2 })));
        let idx_qs = g.players[HUMAN].hand.iter().position(|x| *x == c("QS")).unwrap();
        let others: Vec<usize> = (0..g.players[HUMAN].hand.len()).filter(|&i| i != idx_qs).collect();
        assert_eq!(others.len(), 2);
        g.submit_bottom(&others); // return both non-Queen cards, keep Pata Q
        assert_eq!(g.players[HUMAN].hand, vec![c("QS")]);
    }

    #[test]
    fn ai_simulations_finish_and_conserve_cards() {
        let mut endings: HashMap<&'static str, usize> = HashMap::new();
        let mut human_wins = 0usize;
        let mut total_turns = 0usize;
        for seed in 1..=250u64 {
            let mut g = Game::new_game(seed * 7919 + 13);
            g.phase = Phase::HumanTurn;
            let mut guard = 0;
            while g.phase != Phase::GameOver && guard < 3000 {
                guard += 1;
                if g.awaiting.is_some() {
                    solver(&mut g);
                    continue;
                }
                if g.phase == Phase::HumanTurn {
                    g.ai_play_best(HUMAN);
                } else if g.phase == Phase::AiTurn {
                    g.ai_take_turn();
                } else {
                    // Resolving with no awaiting should not happen.
                    panic!("stuck in Resolving without awaiting, seed {seed}");
                }
                if g.awaiting.is_some() {
                    solver(&mut g);
                }
            }
            assert_eq!(g.phase, Phase::GameOver, "seed {seed} did not finish");
            assert!(g.log.len() < 5000, "runaway log on seed {seed}");
            assert_eq!(total_cards(&g), 54, "cards lost or duplicated on seed {seed}");
            assert!(!g.winners.is_empty(), "nobody won seed {seed}");
            for &w in &g.winners {
                assert!(g.players[w].alive, "winner {w} not alive on seed {seed}");
            }
            for p in &g.players {
                assert!(p.hp >= 0 && p.hp <= p.max_hp);
                assert!(p.hand.len() <= 4);
                if !p.alive {
                    assert!(p.eliminated_reason.is_some());
                }
            }
            // No eliminated player should hold cards.
            for p in &g.players {
                if !p.alive {
                    assert!(p.hand.is_empty());
                }
            }
            *endings
                .entry(g.end_reason.unwrap().headline())
                .or_insert(0) += 1;
            if g.winners.contains(&HUMAN) {
                human_wins += 1;
            }
            total_turns += g.turn_number as usize;
        }
        println!(
            "AI sims: 250 games, avg turns {:.1}, human/AI0 wins {}, endings {:?}",
            total_turns as f32 / 250.0,
            human_wins,
            endings
        );
        assert!(total_turns as f32 / 250.0 < 120.0, "games should not drag on forever");
    }
}
