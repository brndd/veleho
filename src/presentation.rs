//! Presentation layer: sound effects, animated UI effects, pop-up messages and
//! the beat-by-beat replay of CPU turns.
//!
//! The rules engine stays synchronous and deterministic. Whenever the UI asks
//! it to act, it records a snapshot after every log entry (`begin_log_capture`).
//! For human actions those snapshots are turned into immediate FX; for CPU
//! turns they become a queue of `Beat`s that the board replays one by one, with
//! a short think delay first, pop-ups, sounds, flying cards and floating HP
//! numbers. All effect entities live on a persistent layer above the rebuilt
//! board, so they keep animating while the board underneath changes.

use std::collections::{HashMap, HashSet, VecDeque};

use bevy::audio::{AudioPlayer, PlaybackSettings, Volume};
use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::game::*;
use crate::ui::*;

/// Global presentation tempo. Raising this lengthens every beat and keeps
/// the pop-ups on screen a little longer so CPU turns are easy to follow.
pub const PACE: f32 = 1.42;
/// Quiet pause between two beats of the same turn.
pub const BEAT_GAP: f32 = 0.28;
/// Short breath before the first beat of a replay begins.
pub const OPENING_GAP: f32 = 0.26;

// ===========================================================================
// Sound cues
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SfxCue {
    Click,
    Page,
    CardPlay,
    Draw,
    Spell,
    Ward,
    Fireball,
    Damage,
    Heavy,
    Eliminate,
    Guess,
    GuessHit,
    GuessMiss,
    Shuffle,
    TurnStart,
    YourTurn,
    Victory,
    Defeat,
    Deny,
    Joker,
    Swap,
    Peek,
}

impl SfxCue {
    pub const ALL: [SfxCue; 22] = [
        SfxCue::Click,
        SfxCue::Page,
        SfxCue::CardPlay,
        SfxCue::Draw,
        SfxCue::Spell,
        SfxCue::Ward,
        SfxCue::Fireball,
        SfxCue::Damage,
        SfxCue::Heavy,
        SfxCue::Eliminate,
        SfxCue::Guess,
        SfxCue::GuessHit,
        SfxCue::GuessMiss,
        SfxCue::Shuffle,
        SfxCue::TurnStart,
        SfxCue::YourTurn,
        SfxCue::Victory,
        SfxCue::Defeat,
        SfxCue::Deny,
        SfxCue::Joker,
        SfxCue::Swap,
        SfxCue::Peek,
    ];

    pub fn file(self) -> &'static str {
        match self {
            SfxCue::Click => "click",
            SfxCue::Page => "page",
            SfxCue::CardPlay => "card_play",
            SfxCue::Draw => "draw",
            SfxCue::Spell => "spell",
            SfxCue::Ward => "ward",
            SfxCue::Fireball => "fireball",
            SfxCue::Damage => "damage",
            SfxCue::Heavy => "heavy",
            SfxCue::Eliminate => "eliminate",
            SfxCue::Guess => "guess",
            SfxCue::GuessHit => "guess_hit",
            SfxCue::GuessMiss => "guess_miss",
            SfxCue::Shuffle => "shuffle",
            SfxCue::TurnStart => "turn_start",
            SfxCue::YourTurn => "your_turn",
            SfxCue::Victory => "victory",
            SfxCue::Defeat => "defeat",
            SfxCue::Deny => "deny",
            SfxCue::Joker => "joker",
            SfxCue::Swap => "swap",
            SfxCue::Peek => "peek",
        }
    }

    /// Per-cue mix gain applied on top of the master volume.
    pub fn gain(self) -> f32 {
        match self {
            SfxCue::Click => 0.55,
            SfxCue::Page => 0.62,
            SfxCue::CardPlay => 0.78,
            SfxCue::Draw => 0.62,
            SfxCue::Spell => 0.72,
            SfxCue::Ward => 0.70,
            SfxCue::Fireball => 0.86,
            SfxCue::Damage => 0.80,
            SfxCue::Heavy => 0.86,
            SfxCue::Eliminate => 0.85,
            SfxCue::Guess => 0.72,
            SfxCue::GuessHit => 0.82,
            SfxCue::GuessMiss => 0.66,
            SfxCue::Shuffle => 0.66,
            SfxCue::TurnStart => 0.56,
            SfxCue::YourTurn => 0.68,
            SfxCue::Victory => 0.85,
            SfxCue::Defeat => 0.82,
            SfxCue::Deny => 0.55,
            SfxCue::Joker => 0.75,
            SfxCue::Swap => 0.70,
            SfxCue::Peek => 0.68,
        }
    }
}

/// Loaded handles for every sound effect. Created in `ui::setup`.
#[derive(Resource, Clone)]
pub struct Sfx {
    handles: HashMap<SfxCue, Handle<AudioSource>>,
}

impl Sfx {
    pub fn load(asset_server: &AssetServer) -> Self {
        let mut handles = HashMap::new();
        for cue in SfxCue::ALL {
            handles.insert(
                cue,
                asset_server.load(format!("sounds/{}.wav", cue.file())),
            );
        }
        Sfx { handles }
    }

    pub fn handle(&self, cue: SfxCue) -> Option<Handle<AudioSource>> {
        self.handles.get(&cue).cloned()
    }
}

/// Spawn an `AudioPlayer` for every scheduled cue whose delay has elapsed.
pub fn play_sfx_system(
    time: Res<Time>,
    mut ui: ResMut<UiState>,
    sfx: Option<Res<Sfx>>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    if ui.pending_sounds.is_empty() {
        return;
    }
    let sound_on = ui.sound_on;
    let mut due: Vec<SfxCue> = Vec::new();
    ui.pending_sounds.retain_mut(|(cue, delay)| {
        *delay -= dt;
        if *delay <= 0.0 {
            due.push(*cue);
            false
        } else {
            true
        }
    });
    if !sound_on {
        return;
    }
    let Some(sfx) = sfx else {
        return;
    };
    for cue in due {
        if let Some(handle) = sfx.handle(cue) {
            commands.spawn((
                AudioPlayer::new(handle),
                PlaybackSettings::DESPAWN.with_volume(Volume::Linear(cue.gain())),
            ));
        }
    }
}

// ===========================================================================
// Beat model
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeatTone {
    Neutral,
    Draw,
    Play,
    Arcane,
    Spell,
    Damage,
    Danger,
    Ward,
    Good,
    System,
}

impl BeatTone {
    /// Colour used for the emphasis border, kicker and floating text.
    pub fn accent(self) -> Color {
        match self {
            BeatTone::Neutral => GOLD_BRIGHT,
            BeatTone::Draw => Color::srgb_u8(126, 200, 240),
            BeatTone::Play => GOLD_BRIGHT,
            BeatTone::Arcane => Color::srgb_u8(206, 178, 255),
            BeatTone::Spell => GOLD_BRIGHT,
            BeatTone::Damage => Color::srgb_u8(255, 168, 96),
            BeatTone::Danger => Color::srgb_u8(255, 118, 102),
            BeatTone::Ward => CYAN,
            BeatTone::Good => Color::srgb_u8(152, 236, 166),
            BeatTone::System => Color::srgb_u8(150, 214, 250),
        }
    }

    fn border(self) -> Color {
        match self {
            BeatTone::Danger => Color::srgba_u8(222, 76, 64, 235),
            BeatTone::Damage => Color::srgba_u8(226, 132, 64, 230),
            BeatTone::Ward => Color::srgba_u8(80, 162, 194, 225),
            BeatTone::Good => Color::srgba_u8(84, 170, 102, 225),
            BeatTone::Arcane => Color::srgba_u8(156, 118, 236, 225),
            BeatTone::Draw | BeatTone::System => Color::srgba_u8(86, 136, 170, 220),
            _ => Color::srgba_u8(190, 148, 76, 225),
        }
    }

    fn bg(self) -> Color {
        match self {
            BeatTone::Danger => Color::srgba_u8(32, 11, 13, 246),
            BeatTone::Damage => Color::srgba_u8(34, 18, 9, 246),
            BeatTone::Ward => Color::srgba_u8(9, 24, 32, 246),
            BeatTone::Arcane => Color::srgba_u8(19, 13, 36, 246),
            BeatTone::Good => Color::srgba_u8(10, 27, 18, 246),
            _ => Color::srgba_u8(11, 16, 27, 246),
        }
    }


}

#[derive(Clone, Debug, Default)]
pub struct BeatVisual {
    pub actor: Option<usize>,
    pub target: Option<usize>,
    /// Negative HP deltas that happened in this beat.
    pub damage: Vec<(usize, i32)>,
    /// Positive HP deltas (healing) that happened in this beat.
    pub heal: Vec<(usize, i32)>,
    /// Wizards who went from alive to fallen in this beat.
    pub eliminated: Vec<usize>,
    /// Newly gained status labels, e.g. ("WARD", pid).
    pub gained_status: Vec<(usize, &'static str)>,
    /// Card ids that entered the discard pile in this beat.
    pub played: Vec<u8>,
    /// The same cards tagged with the wizard whose hand they left.
    pub played_by: Vec<(u8, usize)>,
    /// Projectiles this log entry throws at the players its card affects.
    pub projectiles: Vec<CardProjectile>,
    pub guess_roll: bool,
}

#[derive(Clone, Debug)]
pub struct Beat {
    pub text: String,
    pub kind: LogKind,
    pub snapshot: Game,
    pub tone: BeatTone,
    pub kicker: String,
    pub cue: SfxCue,
    pub cue_delay: f32,
    pub hold: f32,
    pub visual: BeatVisual,
}

#[derive(Clone, Debug)]
pub struct ActiveBeat {
    pub beat: Beat,
    pub age: f32,
}

#[derive(Default)]
pub struct PresentationState {
    pub queue: VecDeque<Beat>,
    pub current: Option<ActiveBeat>,
    /// Delay before the next beat starts.
    pub gap: f32,
    /// Total beats in this CPU-turn replay, and the one currently playing.
    pub total: usize,
    pub step: usize,
}

impl PresentationState {
    pub fn is_active(&self) -> bool {
        self.current.is_some() || !self.queue.is_empty()
    }
    pub fn clear(&mut self) {
        self.queue.clear();
        self.current = None;
        self.gap = 0.0;
        self.total = 0;
        self.step = 0;
    }
}

// ===========================================================================
// Log -> Beat classification
// ===========================================================================

fn name_of(pid: usize) -> &'static str {
    PLAYER_SETUP[pid].0
}

fn name_from_prefix(text: &str) -> Option<usize> {
    for pid in 0..4 {
        let n = name_of(pid);
        if let Some(rest) = text.strip_prefix(n) {
            if rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\'') {
                return Some(pid);
            }
        }
    }
    None
}

fn find_name_positions(text: &str) -> Vec<(usize, usize)> {
    let mut hits = Vec::new();
    for pid in 0..4 {
        let n = name_of(pid);
        let mut from = 0;
        while let Some(rel) = text[from..].find(n) {
            let at = from + rel;
            let before_ok = at == 0
                || !text[..at]
                    .chars()
                    .next_back()
                    .map(|c| c.is_alphanumeric())
                    .unwrap_or(false);
            let after = at + n.len();
            let after_ok = after >= text.len()
                || !text[after..]
                    .chars()
                    .next()
                    .map(|c| c.is_alphanumeric())
                    .unwrap_or(false);
            if before_ok && after_ok {
                hits.push((at, pid));
            }
            from = at + n.len();
            if from >= text.len() {
                break;
            }
        }
    }
    hits.sort_by_key(|(at, _)| *at);
    hits
}

fn infer_target(text: &str, actor: Option<usize>) -> Option<usize> {
    let hits = find_name_positions(text);
    hits.into_iter()
        .map(|(_, pid)| pid)
        .find(|&pid| Some(pid) != actor)
}

fn status_labels(prev: &Player, curr: &Player) -> Vec<&'static str> {
    let mut out = Vec::new();
    if curr.ward > prev.ward {
        out.push("WARD");
    }
    if !prev.court_ward && curr.court_ward {
        out.push("COURT WARD");
    }
    if !prev.fire_shield && curr.fire_shield {
        out.push("FIRE SHIELD");
    }
    out
}

fn build_visual(prev: &Game, curr: &Game, text: &str) -> BeatVisual {
    let mut visual = BeatVisual::default();

    // HP losses and heals.
    for pid in 0..4 {
        let delta = curr.players[pid].hp - prev.players[pid].hp;
        if delta < 0 {
            visual.damage.push((pid, delta));
        } else if delta > 0 {
            visual.heal.push((pid, delta));
        }
    }
    // Eliminations (card effects can eliminate without HP loss).
    for pid in 0..4 {
        if prev.players[pid].alive && !curr.players[pid].alive {
            visual.eliminated.push(pid);
        }
    }
    // Newly gained statuses.
    for pid in 0..4 {
        for label in status_labels(&prev.players[pid], &curr.players[pid]) {
            visual.gained_status.push((pid, label));
        }
    }
    // Newly discarded cards (these are public, unlike hidden hands).
    let old_discard: HashSet<u8> = prev.discard.iter().map(|c| c.id).collect();
    for card in &curr.discard {
        if !old_discard.contains(&card.id) {
            visual.played.push(card.id);
        }
    }

    visual.actor = name_from_prefix(text);
    if visual.actor.is_none() {
        // Whose hand lost a card that is now publicly lying in the discard?
        for pid in 0..4 {
            let prev_hand: HashSet<u8> = prev.players[pid].hand.iter().map(|c| c.id).collect();
            let lost = visual
                .played
                .iter()
                .any(|id| prev_hand.contains(id) && !curr.players[pid].hand.iter().any(|c| c.id == *id));
            if lost {
                visual.actor = Some(pid);
                break;
            }
        }
    }
    for card in &curr.discard {
        if old_discard.contains(&card.id) {
            continue;
        }
        let mut owner = visual.actor.unwrap_or(0);
        for pid in 0..4 {
            if prev.players[pid].hand.contains(card) && !curr.players[pid].hand.contains(card) {
                owner = pid;
                break;
            }
        }
        visual.played_by.push((card.id, owner));
    }
    visual.target = visual
        .damage
        .first()
        .map(|(p, _)| *p)
        .or_else(|| visual.eliminated.first().copied())
        .or_else(|| infer_target(text, visual.actor));
    visual.guess_roll = text.contains("guess");
    visual
}

fn actor_kicker(prefix: &str, actor: Option<usize>) -> String {
    match actor {
        Some(pid) => format!("{prefix} · {}", name_of(pid).to_uppercase()),
        None => prefix.to_string(),
    }
}

/// Turn one log entry (+ its snapshot) into a presentation beat.
fn classify_beat(log: &LogEntry, snapshot: Game, visual: BeatVisual) -> Beat {
    let text = log.text.clone();
    let actor = visual.actor;
    let tone;
    let cue;
    let mut cue_delay = 0.0f32;
    let mut hold: f32;
    let kicker: String;

    // Ordered from most specific to most generic.
    if text.contains("the ritual!") || text.starts_with("A tie at the top") {
        kicker = "VICTORY".into();
        tone = BeatTone::Good;
        cue = SfxCue::Victory;
        hold = 1.7;
    } else if text.starts_with("The darkness takes everyone") {
        kicker = "NO SURVIVORS".into();
        tone = BeatTone::Danger;
        cue = SfxCue::Defeat;
        hold = 1.5;
    } else if text.starts_with("The ritual ends") {
        kicker = "THE RITUAL ENDS".into();
        tone = BeatTone::System;
        cue = SfxCue::Heavy;
        hold = 1.15;
    } else if text.contains("reborn from the discard") {
        kicker = "RISING STAKES".into();
        tone = BeatTone::Danger;
        cue = SfxCue::Heavy;
        hold = 1.3;
    } else if text.contains("out of the ritual") {
        kicker = "ELIMINATED".into();
        tone = BeatTone::Danger;
        cue = SfxCue::Eliminate;
        hold = 1.4;
    } else if text.contains(" wagers ") {
        // Wager reveals mention card names (including court cards), so this
        // must be classified before any card-specific branches.
        kicker = "DUEL · WAGERS REVEALED".into();
        tone = BeatTone::Arcane;
        cue = SfxCue::Guess;
        hold = 0.95;
    } else if text.contains("to a duel") {
        kicker = actor_kicker("DUEL CHALLENGE", actor);
        tone = BeatTone::Spell;
        cue = SfxCue::Guess;
        hold = 0.68;
    } else if text.contains("tie the duel") {
        kicker = "DUEL · TIE".into();
        tone = BeatTone::Spell;
        cue = SfxCue::GuessMiss;
        hold = 0.9;
    } else if text.contains("the duel!") {
        kicker = "DUEL · WON".into();
        tone = BeatTone::Danger;
        cue = SfxCue::GuessHit;
        hold = 0.95;
    } else if text.contains("guessed right") {
        kicker = "JACK'S GUESS · HIT".into();
        tone = BeatTone::Danger;
        cue = SfxCue::GuessHit;
        hold = 1.0;
    } else if text.contains("guessed wrong") {
        kicker = "JACK'S GUESS · MISS".into();
        tone = BeatTone::Spell;
        cue = SfxCue::GuessMiss;
        hold = 0.95;
    } else if text.contains("Jack's Guess")
        && (text.contains(" guesses ") || text.contains(" guess "))
    {
        kicker = "JACK'S GUESS".into();
        tone = BeatTone::Spell;
        cue = SfxCue::Guess;
        hold = 0.82;
    } else if text.contains("Jack's Vow") && text.contains("restore") {
        kicker = "JACK'S VOW".into();
        tone = BeatTone::Good;
        cue = SfxCue::Ward;
        hold = 0.98;
    } else if text.contains("Jack's Windfall")
        && (text.contains("draws") || text.contains(" draw "))
    {
        kicker = "JACK'S WINDFALL".into();
        tone = BeatTone::Draw;
        cue = SfxCue::Draw;
        hold = 0.82;
    } else if text.contains("Jack's Shakedown")
        && (text.contains("against")
            || text.contains("gives up")
            || text.contains("give up")
            || text.contains("fire damage"))
    {
        kicker = "JACK'S SHAKEDOWN".into();
        tone = if text.contains("fire damage") {
            BeatTone::Damage
        } else {
            BeatTone::Danger
        };
        cue = if text.contains("fire damage") {
            SfxCue::Damage
        } else {
            SfxCue::GuessHit
        };
        hold = 0.9;
    } else if text.contains("Queen's Mercy") && text.contains("rival restores") {
        kicker = "QUEEN'S MERCY".into();
        tone = BeatTone::Good;
        cue = SfxCue::Ward;
        hold = 0.98;
    } else if text.contains("Queen's Command")
        && (text.contains("orders")
            || text.contains(" order ")
            || text.contains("yields")
            || text.contains("yield")
            || text.contains("defies")
            || text.contains("defy")
            || text.contains("no card to yield")
            || text.contains("fire damage from Queen's Command"))
    {
        kicker = "QUEEN'S COMMAND".into();
        let harm = text.contains("fire damage")
            || text.contains("blow")
            || text.contains("defies")
            || text.contains("defy");
        tone = if harm {
            BeatTone::Danger
        } else {
            BeatTone::Arcane
        };
        cue = if harm { SfxCue::Damage } else { SfxCue::Spell };
        hold = 0.95;
    } else if text.contains("King's Hex")
        && (text.contains("a King's Hex on") || text.contains("fades"))
    {
        if text.contains("fades") {
            kicker = "KING'S HEX FADES".into();
            tone = BeatTone::Neutral;
            cue = SfxCue::TurnStart;
            hold = 0.48;
        } else {
            kicker = "KING'S HEX".into();
            tone = BeatTone::Danger;
            cue = SfxCue::Spell;
            hold = 0.95;
        }
    } else if text.contains("King's Ransom")
        && (text.contains("looks to")
            || text.contains(" look to ")
            || text.contains("under King's Ransom"))
    {
        kicker = "KING'S RANSOM".into();
        tone = BeatTone::Arcane;
        cue = SfxCue::Swap;
        hold = 0.95;
    } else if text.contains("King's Standard")
        && (text.contains("rallies")
            || text.contains("rally")
            || text.contains("Ward from the King's Standard")
            || text.contains("fire damage from King's Standard"))
    {
        kicker = "KING'S STANDARD".into();
        if text.contains(" Ward") {
            tone = BeatTone::Ward;
            cue = SfxCue::Ward;
            hold = 0.88;
        } else if text.contains("fire damage") {
            tone = BeatTone::Damage;
            cue = SfxCue::Damage;
            hold = 0.86;
        } else {
            tone = BeatTone::Damage;
            cue = SfxCue::Spell;
            hold = 0.86;
        }
    } else if text.contains("Fire Shield flares") {
        kicker = "FIRE SHIELD TURNS IT BACK".into();
        tone = BeatTone::Ward;
        cue = SfxCue::Ward;
        hold = 1.0;
    } else if text.contains("invokes BLACK MAGIC") {
        if text.contains("Cursed Fireball") {
            kicker = "BLACK MAGIC · CURSED FIREBALL".into();
            tone = BeatTone::Damage;
            cue = SfxCue::Spell;
            hold = 0.82;
        } else if text.contains("Lesser Evil") {
            kicker = "BLACK MAGIC · LESSER EVIL".into();
            tone = BeatTone::Danger;
            cue = SfxCue::Spell;
            hold = 0.88;
        } else {
            kicker = "BLACK MAGIC · ROGUE'S HEIST".into();
            tone = BeatTone::Arcane;
            cue = SfxCue::Swap;
            hold = 0.88;
        }
    } else if text.contains("invokes PROTECTION MAGIC") {
        kicker = "PROTECTION MAGIC".into();
        tone = BeatTone::Ward;
        cue = SfxCue::Ward;
        hold = 0.95;
    } else if text.contains("casts Fireball at")
        || text.contains("cast Fireball at")
        || text.contains("hurls a Fireball at")
    {
        kicker = if text.contains("Joker") || text.contains("borrowed") {
            actor_kicker("MASTER VELEHO · FIREBALL", actor)
        } else {
            actor_kicker("FIREBALL", actor)
        };
        tone = BeatTone::Damage;
        cue = SfxCue::Fireball;
        hold = 0.66;
    } else if text.contains("Master Veleho") || text.contains("Joker as") {
        kicker = actor_kicker("MASTER VELEHO", actor);
        tone = BeatTone::Arcane;
        cue = SfxCue::Joker;
        hold = 0.95;
    } else if text.contains("Fire Shield") && (text.contains("raises") || text.contains("raise")) {
        kicker = "FIRE SHIELD RAISED".into();
        tone = BeatTone::Ward;
        cue = SfxCue::Ward;
        hold = 0.95;
    } else if text.contains("Octet Ward") {
        kicker = "OCTET WARD".into();
        tone = BeatTone::Ward;
        cue = SfxCue::Ward;
        hold = 0.95;
    } else if text.contains("Court Ward") && (text.contains("raises") || text.contains("raise")) {
        kicker = "COURT WARD".into();
        tone = BeatTone::Ward;
        cue = SfxCue::Ward;
        hold = 0.95;
    } else if text.contains("Mending Bubble")
        && (text.contains("restored") || text.contains("raises"))
    {
        kicker = "MENDING BUBBLE".into();
        tone = if text.contains("restored") {
            BeatTone::Good
        } else {
            BeatTone::Ward
        };
        cue = SfxCue::Ward;
        hold = 0.95;
    } else if text.contains("Ninth Wave") && text.contains("unleash") {
        kicker = actor_kicker("NINTH WAVE", actor);
        tone = BeatTone::Damage;
        cue = SfxCue::Spell;
        hold = 0.8;
    } else if text.contains("Ninth Wave") && text.contains("fire damage") {
        kicker = "NINTH WAVE".into();
        tone = BeatTone::Damage;
        cue = SfxCue::Damage;
        hold = 0.82;
    } else if text.contains("King's Gift")
        && (text.contains("seals a King's Gift")
            || text.contains("seal a King's Gift")
            || text.contains("in the King's Gift")
            || text.contains("under a King's Gift"))
    {
        let sealing = text.contains("seals") || text.contains("seal");
        kicker = "KING'S GIFT".into();
        tone = BeatTone::Arcane;
        cue = if sealing { SfxCue::Spell } else { SfxCue::Swap };
        hold = if sealing { 0.82 } else { 0.95 };
    } else if text.contains("plunder") {
        kicker = actor_kicker("ROGUE'S HEIST", actor);
        tone = BeatTone::Arcane;
        cue = SfxCue::Swap;
        hold = 0.95;
    } else if (text.contains("gives up") || text.contains("give up")) && text.contains("Lesser Evil") {
        kicker = "LESSER EVIL · STRIPPED".into();
        tone = BeatTone::Danger;
        cue = SfxCue::GuessHit;
        hold = 0.9;
    } else if text.contains("secretly studies")
        || text.contains("You study")
        || text.contains("peers at")
        || text.contains("peer at")
    {
        kicker = actor_kicker("QUEEN'S GAZE", actor);
        tone = BeatTone::Arcane;
        cue = SfxCue::Peek;
        hold = 0.95;
    } else if text.contains("Fool's Revenge") && text.contains("fire damage") {
        kicker = "FOOL'S REVENGE".into();
        tone = BeatTone::Damage;
        cue = SfxCue::Damage;
        hold = 0.85;
    } else if text.contains("fire damage") {
        let heavy = visual.damage.iter().any(|(_, d)| -*d >= 3);
        kicker = if text.contains("Fire Shield") {
            "FIRE SHIELD BACKLASH".into()
        } else {
            "FIRE DAMAGE".into()
        };
        tone = if heavy { BeatTone::Danger } else { BeatTone::Damage };
        cue = if heavy { SfxCue::Heavy } else { SfxCue::Damage };
        hold = if heavy { 1.05 } else { 0.9 };
    } else if text.contains("Ward absorbs") {
        kicker = "WARD ABSORBS".into();
        tone = BeatTone::Ward;
        cue = SfxCue::Ward;
        hold = 0.78;
    } else if text.contains("stokes the flames")
        || text.contains("stoke the flames")
        || text.contains("borrowed Stoke")
    {
        kicker = actor_kicker("STOKE", actor);
        tone = BeatTone::Draw;
        cue = SfxCue::Draw;
        hold = 0.72;
    } else if text.contains("Reclaim") || text.contains("reclaim") {
        kicker = actor_kicker("RECLAIM", actor);
        tone = BeatTone::Draw;
        cue = SfxCue::Draw;
        hold = 0.72;
    } else if text.contains("bottom of the deck") {
        kicker = actor_kicker("RECLAIM · RETURN", actor);
        tone = BeatTone::Arcane;
        cue = SfxCue::Shuffle;
        hold = 0.78;
    } else if text.contains("draw a card")
        || text.contains("draws a card")
        || text.contains("draw a replacement")
        || text.contains("draws a replacement")
        || text.contains("draw a fresh card")
    {
        kicker = actor_kicker("DRAW", actor);
        tone = BeatTone::Draw;
        cue = SfxCue::Draw;
        hold = 0.54;
    } else if text.contains("fades") {
        kicker = "WARD FADES".into();
        tone = BeatTone::Neutral;
        cue = SfxCue::TurnStart;
        hold = 0.48;
    } else if text.contains("no legal play") {
        kicker = actor_kicker("PASS", actor);
        tone = BeatTone::Neutral;
        cue = SfxCue::Deny;
        hold = 0.62;
    } else if text.contains("plays ") || text.contains("play ") {
        kicker = actor_kicker("PLAYS", actor);
        tone = BeatTone::Play;
        cue = SfxCue::CardPlay;
        hold = 0.86;
    } else {
        let (k, t, c, h) = match log.kind {
            LogKind::Info => ("OMEN", BeatTone::Draw, SfxCue::Draw, 0.62),
            LogKind::Spell => ("SPELL", BeatTone::Spell, SfxCue::Spell, 0.88),
            LogKind::Damage => ("DAMAGE", BeatTone::Damage, SfxCue::Damage, 0.92),
            LogKind::Elimination => ("ELIMINATED", BeatTone::Danger, SfxCue::Eliminate, 1.2),
            LogKind::Good => ("FORTUNE", BeatTone::Good, SfxCue::Spell, 0.95),
            LogKind::System => ("THE RITUAL", BeatTone::System, SfxCue::TurnStart, 0.8),
        };
        kicker = k.into();
        tone = t;
        cue = c;
        hold = h;
    }

    // Fine-tune timing from what actually happened in this beat.
    if !visual.eliminated.is_empty() && cue != SfxCue::Eliminate && cue != SfxCue::Victory && cue != SfxCue::Defeat {
        hold = hold.max(1.05);
    }
    hold = (hold * PACE).max(0.72);

    let _ = cue_delay;
    cue_delay = 0.0;

    Beat {
        text,
        kind: log.kind,
        snapshot,
        tone,
        kicker,
        cue,
        cue_delay,
        hold,
        visual,
    }
}

/// Pair each new log entry with its captured snapshot and build beats.
pub fn build_beats(before: &Game, logs: &[LogEntry], snapshots: &[Game]) -> Vec<Beat> {
    let mut beats = Vec::new();
    let mut prev = before.clone();
    for (i, log) in logs.iter().enumerate() {
        let Some(snapshot) = snapshots.get(i) else {
            break;
        };
        let mut visual = build_visual(&prev, snapshot, &log.text);
        visual.projectiles = log.projectiles.clone();
        let mut beat = classify_beat(log, snapshot.clone(), visual);
        // Damage beats should use the heavier / redder look when several HP are lost.
        if !beat.visual.damage.is_empty() && beat.kind == LogKind::Damage {
            beat.tone = BeatTone::Damage;
        }
        beats.push(beat);
        prev = snapshot.clone();
    }
    beats
}

// ===========================================================================
// FX requests and persistent layer
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupStyle {
    Banner,
}

#[derive(Clone, Debug)]
pub enum FxRequest {
    Popup {
        delay: f32,
        life: f32,
        kicker: String,
        text: String,
        subtitle: Option<String>,
        tone: BeatTone,
        style: PopupStyle,
    },
    /// A floating toast card in the right-side feed.
    Toast {
        delay: f32,
        kicker: String,
        text: String,
        tone: BeatTone,
    },
    Float {
        delay: f32,
        pid: usize,
        text: String,
        color: Color,
        big: bool,
        life: f32,
    },
    CardFly {
        delay: f32,
        card_id: u8,
        actor: usize,
    },
    Projectile {
        delay: f32,
        from: usize,
        to: usize,
        duration: f32,
        kind: ProjectileKind,
    },
    Burst {
        delay: f32,
        pid: usize,
        color: Color,
        radius: f32,
    },
    /// Soft pulsing ring around a wizard while they are the actor/target of a beat.
    Focus {
        delay: f32,
        pid: usize,
        color: Color,
        life: f32,
    },
    Tint {
        delay: f32,
        color: Color,
        life: f32,
    },
    FadeIn {
        delay: f32,
        life: f32,
    },
}

/// The persistent 1600x1000 FX layer above the rebuilt board.
#[derive(Component)]
pub struct FxLayer;

#[derive(Component)]
pub struct FxAnim {
    pub kind: FxKind,
    pub delay: f32,
    pub age: f32,
    pub life: f32,
}

#[derive(Clone, Debug)]
pub enum FxKind {
    Popup {
        bg: Color,
        border: Color,
    },
    FloatText {
        color: Color,
    },
    CardFly {
        from: Vec2,
        to: Vec2,
        base: Color,
    },
    Projectile {
        from: Vec2,
        to: Vec2,
        duration: f32,
        kind: ProjectileKind,
    },
    Ring {
        center: Vec2,
        color: Color,
        max_radius: f32,
    },
    FocusRing {
        color: Color,
    },
    Tint {
        color: Color,
    },
    FadeIn {
        color: Color,
    },
}

/// Controls opacity of text children inside pop-ups/banners.
#[derive(Component)]
pub struct FxFade {
    pub base: Color,
    pub delay: f32,
    pub age: f32,
    pub life: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub one_shot: bool,
}

/// Anchor points (in 1600x1000 board coordinates) for each wizard.
pub fn anchor(pid: usize) -> Vec2 {
    match pid {
        0 => Vec2::new(248.0, 760.0),
        1 => Vec2::new(98.0, 310.0),
        2 => Vec2::new(702.0, 186.0),
        _ => Vec2::new(98.0, 538.0),
    }
}

/// Centre of each wizard's hand, where a played card's spell is launched from.
fn cast_origin(pid: usize) -> Vec2 {
    match pid {
        0 => Vec2::new(738.0, 834.0), // centre of the human hand fan
        1 => Vec2::new(374.0, 326.0), // Morvan's mini hand
        2 => Vec2::new(902.0, 190.0), // Selene's mini hand
        _ => Vec2::new(374.0, 554.0), // Azrael's mini hand
    }
}

/// Top-left corner of the flying card, starting near the actor's hand area.
fn card_origin(pid: usize) -> Vec2 {
    match pid {
        0 => Vec2::new(690.0, 770.0),
        1 => Vec2::new(300.0, 288.0),
        2 => Vec2::new(902.0, 174.0),
        _ => Vec2::new(300.0, 516.0),
    }
}

const DISCARD_POS: Vec2 = Vec2::new(972.0, 392.0);

/// Flight time for a projectile family. Damage spells take a beat longer so
/// the impact lands just before the following damage beat; self-cast effects
/// are brisker.
fn projectile_duration(kind: ProjectileKind) -> f32 {
    match kind {
        ProjectileKind::Fire => 1.00,
        ProjectileKind::Wave => 0.95,
        ProjectileKind::Shadow => 0.90,
        ProjectileKind::Duel => 0.86,
        ProjectileKind::Arcane => 0.82,
        ProjectileKind::Ward | ProjectileKind::Heal | ProjectileKind::Draw => 0.72,
    }
}

/// Fill, bright rim and diameter for a projectile family.
fn projectile_palette(kind: ProjectileKind) -> (Color, Color, f32) {
    match kind {
        ProjectileKind::Fire => (
            Color::srgb_u8(255, 142, 48),
            Color::srgb_u8(255, 236, 168),
            46.0,
        ),
        ProjectileKind::Wave => (
            Color::srgb_u8(58, 164, 220),
            Color::srgb_u8(204, 244, 255),
            46.0,
        ),
        ProjectileKind::Shadow => (
            Color::srgb_u8(126, 46, 126),
            Color::srgb_u8(244, 164, 255),
            48.0,
        ),
        ProjectileKind::Duel => (
            Color::srgb_u8(206, 142, 54),
            Color::srgb_u8(255, 238, 180),
            44.0,
        ),
        ProjectileKind::Ward => (
            Color::srgb_u8(54, 158, 198),
            Color::srgb_u8(190, 244, 255),
            42.0,
        ),
        ProjectileKind::Heal => (
            Color::srgb_u8(68, 190, 118),
            Color::srgb_u8(204, 255, 220),
            42.0,
        ),
        ProjectileKind::Draw => (
            Color::srgb_u8(78, 126, 230),
            Color::srgb_u8(196, 218, 255),
            40.0,
        ),
        ProjectileKind::Arcane => (
            Color::srgb_u8(142, 96, 232),
            Color::srgb_u8(228, 204, 255),
            42.0,
        ),
    }
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

fn pulse_alpha(t: f32, life: f32, fade_in: f32, fade_out: f32) -> f32 {
    let a_in = (t / fade_in.max(0.001)).clamp(0.0, 1.0);
    let a_out = ((life - t) / fade_out.max(0.001)).clamp(0.0, 1.0);
    a_in.min(a_out).clamp(0.0, 1.0)
}

// ===========================================================================
// Starting / finishing presentations
// ===========================================================================

/// Queue a banner announcing whose turn it is and play its cue.
pub fn announce_turn(ui: &mut UiState, pid: usize, delay: f32) {
    let human = pid == HUMAN;
    let tone = if human { BeatTone::Good } else { BeatTone::Neutral };
    let kicker = if ui.match_state.round_number > 1 || !ui.match_state.history.is_empty() {
        format!(
            "ROUND {} · TURN {}",
            ui.match_state.round_number, ui.game.turn_number
        )
    } else {
        format!("ROUND 1 · TURN {}", ui.game.turn_number)
    };
    let (title, subtitle) = if human {
        (
            "YOUR TURN".to_string(),
            Some("Choose a card from your hand.".to_string()),
        )
    } else {
        (
            format!("{}'S TURN", name_of(pid).to_uppercase()),
            Some(format!(
                "{}, {}, is scheming…",
                name_of(pid),
                ui.game.players[pid].title
            )),
        )
    };
    ui.pending_fx.push(FxRequest::Popup {
        delay,
        life: 2.1,
        kicker,
        text: title,
        subtitle,
        tone,
        style: PopupStyle::Banner,
    });
    ui.pending_sounds.push((
        if human { SfxCue::YourTurn } else { SfxCue::TurnStart },
        delay,
    ));
}

pub fn announce_ai_turn(ui: &mut UiState, pid: usize) {
    announce_turn(ui, pid, 0.0);
}

/// Reset all transient visual state after starting a fresh game or loading a fixture.
pub fn sync_visuals(ui: &mut UiState) {
    ui.shown_game = None;
    ui.presentation.clear();
    ui.pending_fx.clear();
    ui.pending_sounds.clear();
    ui.ai_pending_serial = None;
    ui.ai_timer = 1.0;
    ui.ai_wait_fx = 0.0;
    ui.fx_spawn_guard = false;
    ui.end_screen_ready = false;
    for pid in 0..4 {
        ui.hp_display[pid] = ui.game.players[pid].hp as f32;
    }
    ui.clear_fx = true;
    ui.dirty = true;
}

/// Called when the player starts a fresh ritual.
pub fn start_game_show(ui: &mut UiState) {
    sync_visuals(ui);
    ui.pending_fx.push(FxRequest::FadeIn {
        delay: 0.0,
        life: 0.80,
    });
    ui.pending_sounds.push((SfxCue::Shuffle, 0.0));
    let round = ui.match_state.round_number.max(1);
    let subtitle = if ui.match_state.history.is_empty() {
        "First to three round wins claims the match.".to_string()
    } else {
        format!("{} — first to three wins.", ui.match_state.score_line())
    };
    ui.pending_fx.push(FxRequest::Popup {
        delay: 0.55,
        life: 2.45,
        kicker: "BEST OF FIVE".into(),
        text: format!("ROUND {round}"),
        subtitle: Some(subtitle),
        tone: BeatTone::Good,
        style: PopupStyle::Banner,
    });
    ui.pending_sounds.push((SfxCue::YourTurn, 0.55));
}

/// Apply beats produced by a human action immediately, staggered slightly so
/// multi-step spells read like a quick combo. The board itself already shows
/// the final result (so menus and prompts stay responsive).
pub fn apply_human_beats(ui: &mut UiState, beats: &[Beat]) {
    let mut delay = 0.0f32;
    for beat in beats {
        render_beat_fx(ui, beat, delay, None);
        // Sequence the beats so pop-ups never sit on top of one another.
        delay += beat.hold + BEAT_GAP;
    }
    // If the action handed the turn to a CPU wizard, hold their thinking
    // timer and turn banner until this quick sequence has played out.
    if ui.game.phase == Phase::AiTurn && delay > 0.0 {
        ui.ai_wait_fx = delay;
    }
}

/// Begin a blocking, beat-by-beat replay of a CPU turn.
pub fn begin_ai_presentation(ui: &mut UiState, before: Game, logs: &[LogEntry], snapshots: &[Game]) {
    let beats = build_beats(&before, logs, snapshots);
    if beats.is_empty() {
        ui.dirty = true;
        return;
    }
    ui.presentation.clear();
    ui.shown_game = Some(before);
    ui.presentation.total = beats.len();
    ui.presentation.queue = beats.into();
    ui.presentation.gap = OPENING_GAP;
    ui.ai_pending_serial = None;
    ui.dirty = true;
}

fn finish_ai_presentation(ui: &mut UiState) {
    ui.shown_game = None;
    ui.presentation.clear();
    ui.ai_pending_serial = None;
    ui.ai_timer = 1.0;
    ui.dirty = true;

    if ui.game.phase == Phase::HumanTurn && ui.game.awaiting.is_none() {
        announce_turn(ui, HUMAN, 0.30);
    }
}

/// Advance the AI replay queue. Time is paused while an overlay is open.
pub fn presentation_system(time: Res<Time>, mut ui: ResMut<UiState>) {
    if ui.screen != Screen::Game {
        if ui.shown_game.is_some() || ui.presentation.is_active() {
            ui.shown_game = None;
            ui.presentation.clear();
            ui.dirty = true;
        }
        return;
    }
    if ui.overlay.is_some() {
        return; // paused
    }
    let dt = time.delta_secs();
    if ui.presentation.current.is_none() {
        if ui.presentation.queue.is_empty() {
            return;
        }
        ui.presentation.gap -= dt;
        if ui.presentation.gap > 0.0 {
            return;
        }
        let Some(beat) = ui.presentation.queue.pop_front() else {
            return;
        };
        ui.presentation.step += 1;
        let step = ui.presentation.step;
        let total = ui.presentation.total;
        ui.shown_game = Some(beat.snapshot.clone());
        render_beat_fx(&mut ui, &beat, 0.0, Some((step, total)));
        ui.presentation.current = Some(ActiveBeat { beat, age: 0.0 });
        ui.dirty = true;
        return;
    }

    let mut finished_beat = false;
    if let Some(active) = ui.presentation.current.as_mut() {
        active.age += dt;
        if active.age >= active.beat.hold {
            finished_beat = true;
        }
    }
    if finished_beat {
        ui.presentation.current = None;
        ui.presentation.gap = BEAT_GAP;
        if ui.presentation.queue.is_empty() {
            finish_ai_presentation(&mut ui);
        }
    }
}

/// Push one beat's requests onto the FX and sound queues.
fn render_beat_fx(
    ui: &mut UiState,
    beat: &Beat,
    base_delay: f32,
    step: Option<(usize, usize)>,
) {
    let visual = &beat.visual;
    let accent = beat.tone.accent();

    ui.pending_sounds.push((beat.cue, base_delay + beat.cue_delay));

    // During CPU replays, keep a pulsing focus ring on the acting wizard and
    // (when different) on the wizard being targeted for the whole beat.
    if step.is_some() {
        if let Some(actor) = visual.actor {
            ui.pending_fx.push(FxRequest::Focus {
                delay: base_delay,
                pid: actor,
                color: GOLD_BRIGHT,
                life: beat.hold,
            });
        }
        if let Some(target) = visual.target {
            if Some(target) != visual.actor {
                ui.pending_fx.push(FxRequest::Focus {
                    delay: base_delay,
                    pid: target,
                    color: Color::srgb_u8(255, 138, 118),
                    life: beat.hold,
                });
            }
        }
    }

    // Public cards that were played fly from their owner's hand to the discard pile.
    for (i, (card_id, owner)) in visual.played_by.iter().take(4).enumerate() {
        ui.pending_fx.push(FxRequest::CardFly {
            delay: base_delay + 0.03 + i as f32 * 0.10,
            card_id: *card_id,
            actor: *owner,
        });
    }

    // Every card that affects players throws a colour-coded projectile from
    // the caster's hand to each affected wizard (including the caster for
    // self-cast wards, heals, draws, costs and backfiring guesses).
    for (i, shot) in visual.projectiles.iter().enumerate() {
        ui.pending_fx.push(FxRequest::Projectile {
            delay: base_delay + 0.05 + i as f32 * 0.06,
            from: shot.from,
            to: shot.to,
            duration: projectile_duration(shot.kind),
            kind: shot.kind,
        });
    }

    // Healing numbers and soothing rings.
    for (pid, delta) in &visual.heal {
        ui.pending_fx.push(FxRequest::Float {
            delay: base_delay + 0.06,
            pid: *pid,
            text: format!("+{} HP", delta),
            color: Color::srgb_u8(140, 238, 160),
            big: *delta >= 4,
            life: 1.55,
        });
        ui.pending_fx.push(FxRequest::Burst {
            delay: base_delay + 0.06,
            pid: *pid,
            color: Color::srgb_u8(120, 228, 150),
            radius: 118.0,
        });
    }

    // Floating damage numbers, impact rings and screen tints.
    for (pid, delta) in &visual.damage {
        let amount = -*delta;
        let heavy = amount >= 3;
        let color = if *pid == HUMAN {
            Color::srgb_u8(255, 146, 126)
        } else {
            Color::srgb_u8(255, 178, 108)
        };
        ui.pending_fx.push(FxRequest::Float {
            delay: base_delay + 0.08,
            pid: *pid,
            text: format!("-{amount} HP"),
            color,
            big: heavy,
            life: if heavy { 1.8 } else { 1.5 },
        });
        ui.pending_fx.push(FxRequest::Burst {
            delay: base_delay + 0.08,
            pid: *pid,
            color: if heavy {
                Color::srgb_u8(255, 110, 70)
            } else {
                Color::srgb_u8(255, 172, 92)
            },
            radius: if heavy { 150.0 } else { 112.0 },
        });
        ui.pending_fx.push(FxRequest::Tint {
            delay: base_delay + 0.05,
            color: if heavy {
                Color::srgba_u8(180, 28, 20, 56)
            } else {
                Color::srgba_u8(178, 76, 24, 34)
            },
            life: 1.0,
        });
    }

    for pid in &visual.eliminated {
        ui.pending_fx.push(FxRequest::Float {
            delay: base_delay + 0.17,
            pid: *pid,
            text: "ELIMINATED".into(),
            color: Color::srgb_u8(255, 102, 88),
            big: true,
            life: 1.95,
        });
        ui.pending_fx.push(FxRequest::Burst {
            delay: base_delay + 0.15,
            pid: *pid,
            color: Color::srgb_u8(224, 62, 54),
            radius: 176.0,
        });
        ui.pending_fx.push(FxRequest::Tint {
            delay: base_delay + 0.14,
            color: Color::srgba_u8(150, 12, 18, 62),
            life: 1.1,
        });
    }

    // New wards shimmer around their owner.
    for (pid, label) in &visual.gained_status {
        ui.pending_fx.push(FxRequest::Float {
            delay: base_delay + 0.10,
            pid: *pid,
            text: (*label).to_string(),
            color: CYAN,
            big: false,
            life: 1.65,
        });
        ui.pending_fx.push(FxRequest::Burst {
            delay: base_delay + 0.10,
            pid: *pid,
            color: accent_for_ward(label),
            radius: 138.0,
        });
    }

    // A subtle arcane ring marks peeks, swaps and unknown targets.
    if visual.damage.is_empty()
        && visual.eliminated.is_empty()
        && visual.gained_status.is_empty()
        && beat.tone == BeatTone::Arcane
    {
        if let Some(pid) = visual.target.or(visual.actor) {
            ui.pending_fx.push(FxRequest::Burst {
                delay: base_delay + 0.08,
                pid,
                color: accent,
                radius: 104.0,
            });
        }
    }

    // The message banner is requested last so it is spawned on top of flying
    // cards and projectiles, keeping every word readable.
    let kicker = match step {
        Some((n, total)) => format!("STEP {n}/{total}  ·  {}", beat.kicker),
        None => beat.kicker.clone(),
    };
    ui.pending_fx.push(FxRequest::Toast {
        delay: base_delay,
        kicker,
        text: truncate_chars(&beat.text, 150),
        tone: beat.tone,
    });
}

fn accent_for_ward(label: &str) -> Color {
    match label {
        "FIRE SHIELD" => Color::srgb_u8(255, 146, 76),
        "COURT WARD" => Color::srgb_u8(170, 150, 255),
        _ => Color::srgb_u8(138, 232, 250),
    }
}

// ===========================================================================
// Spawning FX entities
// ===========================================================================

fn fx_text(
    p: &mut ChildSpawnerCommands,
    text: impl Into<String>,
    font: &Handle<Font>,
    size: f32,
    color: Color,
    width: f32,
    justify: Justify,
    fade: FxFade,
) {
    let size = readable_size(size);
    p.spawn((
        Text::new(text.into()),
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        TextLayout::justify(justify),
        Node {
            width: Val::Px(width),
            flex_shrink: 0.0,
            ..default()
        },
        fade,
        Pickable::IGNORE,
    ));
}

fn base_fx_bundle(kind: FxKind, delay: f32, life: f32) -> impl Bundle {
    (
        FxAnim {
            kind,
            delay,
            age: 0.0,
            life,
        },
        UiTransform::IDENTITY,
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
        Visibility::Hidden,
        Pickable::IGNORE,
    )
}

// ===========================================================================
// Scrolling toast feed (vertical cards floating in a dedicated right-side area, newest at the bottom)
// ===========================================================================

pub const TOAST_MAX: usize = 4;
pub const TOAST_W: f32 = 428.0;
pub const TOAST_H: f32 = 120.0;
pub const TOAST_GAP: f32 = 10.0;
pub const TOAST_LEFT: f32 = 1152.0;
pub const TOAST_TOP: f32 = 160.0;
/// How long each toast remains fully readable before fading out on its own.
pub const TOAST_TTL: f32 = 8.5;
const TOAST_IN: f32 = 0.30;
const TOAST_OUT: f32 = 0.45;
const TOAST_SLIDE: f32 = 96.0;

fn toast_row_y(row: usize) -> f32 {
    TOAST_TOP + row as f32 * (TOAST_H + TOAST_GAP)
}

/// A floating toast card in the scrolling feed. Cards are ordered by `seq`,
/// anchored bottom-up in up to four rows (newest at the bottom) in a reserved
/// area on the right, with no backdrop panel behind them. Each card keeps its
/// own opaque background and border and stays legible for several seconds
/// before being pushed up and off the top.
#[derive(Component)]
pub struct ToastCard {
    pub seq: u64,
    pub delay: f32,
    pub age: f32,
    pub ttl: f32,
    pub bg: Color,
    pub border: Color,
    pub cur_y: f32,
    pub exit_from: Option<f32>,
    pub exit_age: f32,
}

/// Text child of a `ToastCard`; stores the full-opacity base colour.
#[derive(Component)]
pub struct ToastText {
    pub base: Color,
}

fn spawn_toast(
    fx: &mut ChildSpawnerCommands,
    delay: f32,
    kicker: &str,
    text: &str,
    tone: BeatTone,
    f: &Fonts,
    seq: u64,
) {
    let bg = tone.bg().with_alpha(1.0);
    let border = tone.border();
    let accent = tone.accent();
    // New toasts enter from just below the bottom row and slide up into it.
    let start_y = toast_row_y(TOAST_MAX) + 8.0;
    let text_w = TOAST_W - 36.0;
    fx.spawn((
        ToastCard {
            seq,
            delay,
            age: 0.0,
            ttl: TOAST_TTL,
            bg,
            border,
            cur_y: start_y,
            exit_from: None,
            exit_age: 0.0,
        },
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(TOAST_LEFT),
            top: Val::Px(start_y),
            width: Val::Px(TOAST_W),
            height: Val::Px(TOAST_H),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(2.0),
            padding: UiRect::px(16.0, 16.0, 7.0, 9.0),
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::all(Val::Px(14.0)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(bg.with_alpha(0.0)),
        BorderColor::all(border.with_alpha(0.0)),
        Visibility::Hidden,
        Pickable::IGNORE,
    ))
    .with_children(|toast| {
        toast.spawn((
            Text::new(truncate_chars(kicker, 44).to_uppercase()),
            TextFont {
                font: f.heading_black.clone().into(),
                font_size: FontSize::Px(readable_size(9.8)),
                ..default()
            },
            TextColor(accent.with_alpha(0.0)),
            TextShadow {
                offset: Vec2::new(0.0, 2.0),
                color: Color::srgba_u8(0, 0, 0, 200),
            },
            TextLayout::default(),
            Node {
                width: Val::Px(text_w),
                max_height: Val::Px(20.0),
                overflow: Overflow::clip(),
                flex_shrink: 0.0,
                ..default()
            },
            ToastText { base: accent },
            Pickable::IGNORE,
        ));
        toast.spawn((
            Text::new(text),
            TextFont {
                font: f.body_semibold.clone().into(),
                font_size: FontSize::Px(readable_size(13.8)),
                ..default()
            },
            TextColor(BONE.with_alpha(0.0)),
            TextShadow {
                offset: Vec2::new(0.0, 2.0),
                color: Color::srgba_u8(0, 0, 0, 210),
            },
            TextLayout::default(),
            Node {
                width: Val::Px(text_w),
                max_height: Val::Px(82.0),
                overflow: Overflow::clip(),
                flex_shrink: 0.0,
                ..default()
            },
            ToastText { base: BONE },
            Pickable::IGNORE,
        ));
    });
}

/// Animate the vertical toast feed. New toasts slide up into the bottom row;
/// older toasts shift one row up and stay fully readable for `TOAST_TTL`
/// (8.5 s) or until four newer toasts push them out. Exiting toasts slide off
/// the top and fade. The cards float directly over the board with no backdrop.
#[allow(clippy::type_complexity)]
pub fn update_toasts_system(
    time: Res<Time>,
    mut commands: Commands,
    mut cards: Query<(
        Entity,
        &mut ToastCard,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Visibility,
        &Children,
    )>,
    mut texts: Query<(&ToastText, &mut TextColor)>,
) {
    let dt = time.delta_secs();
    struct Info {
        entity: Entity,
        seq: u64,
        exiting: bool,
    }
    let mut infos: Vec<Info> = Vec::new();

    // Advance clocks and gather born cards.
    for (entity, mut card, _node, _bg, _border, mut vis, _children) in &mut cards {
        card.age += dt;
        if card.age < card.delay {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        let t = card.age - card.delay;
        if card.exit_from.is_none() && t >= card.ttl {
            card.exit_from = Some(card.cur_y);
            card.exit_age = 0.0;
        }
        infos.push(Info {
            entity,
            seq: card.seq,
            exiting: card.exit_from.is_some(),
        });
    }
    if infos.is_empty() {
        return;
    }
    infos.sort_by_key(|i| i.seq);

    // Keep only the newest four active cards; oldest ones start exiting.
    let active_count = infos.iter().filter(|i| !i.exiting).count();
    let mut excess = active_count.saturating_sub(TOAST_MAX);
    for info in infos.iter_mut() {
        if info.exiting {
            continue;
        }
        if excess == 0 {
            break;
        }
        if let Ok((_, mut card, ..)) = cards.get_mut(info.entity) {
            card.exit_from = Some(card.cur_y);
            card.exit_age = 0.0;
            info.exiting = true;
            excess -= 1;
        }
    }

    // Newest at the bottom: the newest active toast always occupies the
    // bottom row, older ones stack upward from it.
    let active: Vec<Entity> = infos
        .iter()
        .filter(|i| !i.exiting)
        .map(|i| i.entity)
        .collect(); // infos is sorted oldest -> newest
    let n = active.len();
    let mut target_y: HashMap<Entity, f32> = HashMap::new();
    for (rank, &entity) in active.iter().enumerate() {
        let row = TOAST_MAX.saturating_sub(n) + rank;
        target_y.insert(entity, toast_row_y(row));
    }

    for info in &infos {
        let Ok((entity, mut card, mut node, mut bg, mut border, mut vis, children)) =
            cards.get_mut(info.entity)
        else {
            continue;
        };
        let (alpha, y) = if info.exiting {
            card.exit_age += dt;
            let p = (card.exit_age / TOAST_OUT).clamp(0.0, 1.0);
            let e = p * p * p;
            let from = card.exit_from.unwrap_or(card.cur_y);
            // Pushed off the top of the feed.
            (1.0 - p, from - TOAST_SLIDE * 0.95 * e)
        } else {
            let ty = target_y.get(&entity).copied().unwrap_or(card.cur_y);
            let k = 1.0 - (-dt * 11.0).exp();
            card.cur_y += (ty - card.cur_y) * k;
            let t = (card.age - card.delay).max(0.0);
            let alpha = ease_out_cubic((t / TOAST_IN).clamp(0.0, 1.0));
            (alpha, card.cur_y)
        };
        card.cur_y = y;
        node.left = Val::Px(TOAST_LEFT);
        node.top = Val::Px(y);
        *vis = Visibility::Inherited;
        bg.0 = card.bg.with_alpha(card.bg.alpha() * alpha);
        border.set_all(card.border.with_alpha(card.border.alpha() * alpha));
        for child in children.iter() {
            if let Ok((label, mut color)) = texts.get_mut(child) {
                color.0 = label.base.with_alpha(label.base.alpha() * alpha);
            }
        }
        if info.exiting && card.exit_age >= TOAST_OUT {
            commands.entity(entity).despawn();
        }
    }
}

/// Drain `ui.pending_fx` and turn each request into an animated entity.
#[allow(clippy::too_many_arguments)]
pub fn spawn_fx_system(
    mut commands: Commands,
    mut ui: ResMut<UiState>,
    fonts: Option<Res<Fonts>>,
    art: Option<Res<Art>>,
    layer_q: Query<Entity, With<FxLayer>>,
    mut toast_seq: Local<u64>,
) {
    let Ok(layer) = layer_q.single() else {
        return;
    };
    if ui.clear_fx {
        ui.clear_fx = false;
        commands.entity(layer).despawn_children();
    }
    if ui.pending_fx.is_empty() {
        return;
    }
    let (Some(fonts), Some(art)) = (fonts, art) else {
        return;
    };
    let pending = std::mem::take(&mut ui.pending_fx);
    if pending
        .iter()
        .any(|req| !matches!(req, FxRequest::Toast { .. }))
    {
        ui.fx_spawn_guard = true;
    }
    commands.entity(layer).with_children(|fx| {
        for req in pending {
            if let FxRequest::Toast {
                delay,
                kicker,
                text,
                tone,
            } = req
            {
                let seq = *toast_seq;
                *toast_seq += 1;
                spawn_toast(fx, delay, &kicker, &text, tone, &fonts, seq);
            } else {
                spawn_one_fx(fx, req, &fonts, &art);
            }
        }
    });
}

fn spawn_one_fx(fx: &mut ChildSpawnerCommands, req: FxRequest, f: &Fonts, art: &Art) {
    match req {
        FxRequest::Toast { .. } => {}
        FxRequest::Popup {
            delay,
            life,
            kicker,
            text,
            subtitle,
            tone,
            style,
        } => {
            let (top, width) = (10.0, 700.0);
            let node = Node {
                position_type: PositionType::Absolute,
                left: Val::Px((1600.0 - width) * 0.5),
                top: Val::Px(top),
                width: Val::Px(width),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(1.0),
                padding: UiRect::px(26.0, 26.0, 11.0, 13.0),
                border: UiRect::all(Val::Px(2.4)),
                border_radius: BorderRadius::all(Val::Px(22.0)),
                ..default()
            };
            // Banners sit over the busy title/tracker strip, so keep their
            // backdrop fully opaque; otherwise linear-space blending lets the
            // large title ghost through.
            let bg = tone.bg().with_alpha(1.0);
            let border = tone.accent();
            let fade_in = 0.24;
            let fade_out = 0.32;
            let (kicker_size, text_size, sub_size) = (12.2, 31.0, 16.5);
            let _ = style;
            let content_width = width - 56.0;
            fx.spawn((
                node,
                base_fx_bundle(FxKind::Popup { bg, border }, delay, life),
            ))
            .with_children(|pop| {
                fx_text(
                    pop,
                    kicker.to_uppercase(),
                    &f.heading_black,
                    kicker_size,
                    tone.accent(),
                    content_width,
                    Justify::Center,
                    FxFade {
                        base: tone.accent(),
                        delay,
                        age: 0.0,
                        life,
                        fade_in,
                        fade_out,
                        one_shot: false,
                    },
                );
                fx_text(
                    pop,
                    text,
                    &f.title,
                    text_size,
                    tone.accent(),
                    content_width,
                    Justify::Center,
                    FxFade {
                        base: tone.accent(),
                        delay,
                        age: 0.0,
                        life,
                        fade_in,
                        fade_out,
                        one_shot: false,
                    },
                );
                if let Some(sub) = subtitle {
                    fx_text(
                        pop,
                        sub,
                        &f.body_italic,
                        sub_size,
                        MUTED,
                        content_width,
                        Justify::Center,
                        FxFade {
                            base: MUTED,
                            delay,
                            age: 0.0,
                            life,
                            fade_in,
                            fade_out,
                            one_shot: false,
                        },
                    );
                }
            });
        }
        FxRequest::Float {
            delay,
            pid,
            text,
            color,
            big,
            life,
        } => {
            let a = anchor(pid);
            let size = if big { 40.0 } else { 33.0 };
            let width = 380.0;
            fx.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(a.x - width * 0.5),
                    top: Val::Px(a.y - 18.0),
                    width: Val::Px(width),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Text::new(text),
                TextFont {
                    font: f.sans_bold.clone().into(),
                    font_size: FontSize::Px(size),
                    ..default()
                },
                TextColor(color),
                TextLayout::justify(Justify::Center),
                TextShadow {
                    offset: Vec2::new(0.0, 3.0),
                    color: Color::srgba_u8(0, 0, 0, 210),
                },
                base_fx_bundle(FxKind::FloatText { color }, delay, life),
            ));
        }
        FxRequest::CardFly {
            delay,
            card_id,
            actor,
        } => {
            let from = card_origin(actor);
            let to = DISCARD_POS;
            let color = Color::WHITE;
            fx.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(to.x),
                    top: Val::Px(to.y),
                    width: Val::Px(116.0),
                    height: Val::Px(162.0),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(9.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                ImageNode {
                    image: art.cards[card_id as usize].clone(),
                    image_mode: NodeImageMode::Stretch,
                    color,
                    ..default()
                },
                base_fx_bundle(
                    FxKind::CardFly {
                        from,
                        to,
                        base: color,
                    },
                    delay,
                    0.90,
                ),
            ));
        }
        FxRequest::Projectile {
            delay,
            from,
            to,
            duration,
            kind,
        } => {
            let a = cast_origin(from);
            let b = anchor(to);
            let (_, _, size) = projectile_palette(kind);
            fx.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(b.x - size * 0.5),
                    top: Val::Px(b.y - size * 0.5),
                    width: Val::Px(size),
                    height: Val::Px(size),
                    border: UiRect::all(Val::Px(3.0)),
                    border_radius: BorderRadius::all(Val::Percent(50.0)),
                    ..default()
                },
                base_fx_bundle(
                    FxKind::Projectile {
                        from: a,
                        to: b,
                        duration,
                        kind,
                    },
                    delay,
                    duration + 0.03,
                ),
            ));
        }
        FxRequest::Burst {
            delay,
            pid,
            color,
            radius,
        } => {
            let c = anchor(pid);
            fx.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(c.x - 14.0),
                    top: Val::Px(c.y - 14.0),
                    width: Val::Px(28.0),
                    height: Val::Px(28.0),
                    border: UiRect::all(Val::Px(4.0)),
                    border_radius: BorderRadius::all(Val::Percent(50.0)),
                    ..default()
                },
                base_fx_bundle(
                    FxKind::Ring {
                        center: c,
                        color,
                        max_radius: radius,
                    },
                    delay,
                    1.15,
                ),
            ));
        }
        FxRequest::Focus {
            delay,
            pid,
            color,
            life,
        } => {
            let c = anchor(pid);
            let radius = 68.0;
            fx.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(c.x - radius),
                    top: Val::Px(c.y - radius),
                    width: Val::Px(radius * 2.0),
                    height: Val::Px(radius * 2.0),
                    border: UiRect::all(Val::Px(4.0)),
                    border_radius: BorderRadius::all(Val::Percent(50.0)),
                    ..default()
                },
                base_fx_bundle(FxKind::FocusRing { color }, delay, life),
            ));
        }
        FxRequest::Tint { delay, color, life } => {
            fx.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(1600.0),
                    height: Val::Px(1000.0),
                    ..default()
                },
                base_fx_bundle(FxKind::Tint { color }, delay, life),
            ));
        }
        FxRequest::FadeIn { delay, life } => {
            fx.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(1600.0),
                    height: Val::Px(1000.0),
                    ..default()
                },
                base_fx_bundle(
                    FxKind::FadeIn {
                        color: Color::srgba_u8(3, 5, 9, 235),
                    },
                    delay,
                    life,
                ),
            ));
        }
    }
}

// ===========================================================================
// FX animation systems
// ===========================================================================

#[allow(clippy::type_complexity)]
pub fn update_fx_system(
    time: Res<Time>,
    mut commands: Commands,
    mut q: Query<
        (
            Entity,
            &mut FxAnim,
            &mut Node,
            &mut UiTransform,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut Visibility,
            Option<&mut TextColor>,
            Option<&mut ImageNode>,
        ),
        Without<FxFade>,
    >,
) {
    let dt = time.delta_secs();
    for (entity, mut anim, mut node, mut transform, mut bg, mut border, mut vis, text_color, image) in
        &mut q
    {
        anim.age += dt;
        let t = anim.age - anim.delay;
        if t < 0.0 {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        let life = anim.life.max(0.001);
        if t >= life + 0.02 {
            commands.entity(entity).despawn();
            continue;
        }
        let u = (t / life).clamp(0.0, 1.0);
        match &anim.kind {
            FxKind::Popup { bg: base_bg, border: base_border, .. } => {
                let fade_in = 0.24;
                let fade_out = 0.32;
                let alpha = pulse_alpha(t, life, fade_in, fade_out);
                let intro = ease_out_cubic((t / fade_in).clamp(0.0, 1.0));
                let outro = ((t - (life - fade_out)) / fade_out).clamp(0.0, 1.0);
                let y = -22.0 * (1.0 - intro) - 8.0 * outro;
                transform.translation = Val2::px(0.0, y);
                let s = 0.92 + 0.08 * intro - 0.03 * outro;
                transform.scale = Vec2::splat(s);
                bg.0 = base_bg.with_alpha(base_bg.alpha() * alpha);
                border.set_all(base_border.with_alpha(base_border.alpha() * alpha));
            }
            FxKind::FloatText { color } => {
                let intro = ease_out_cubic((t / 0.20).clamp(0.0, 1.0));
                let rise = ease_out_cubic(u) * 64.0;
                transform.translation = Val2::px(0.0, -rise);
                transform.scale = Vec2::splat(1.38 - 0.38 * intro);
                let alpha = (u / 0.12).clamp(0.0, 1.0) * ((1.0 - u) / 0.36).clamp(0.0, 1.0);
                if let Some(mut tc) = text_color {
                    tc.0 = color.with_alpha(color.alpha() * alpha);
                }
                bg.0 = Color::NONE;
            }
            FxKind::CardFly { from, to, base } => {
                let e = ease_in_out(u);
                let dx = from.x - to.x;
                let dy = from.y - to.y;
                let arc = -110.0 * (std::f32::consts::PI * u).sin();
                transform.translation = Val2::px(dx * (1.0 - e), dy * (1.0 - e) + arc);
                let s = 0.56 + 0.46 * (std::f32::consts::PI * u.min(1.0)).sin().max(0.0);
                transform.scale = Vec2::splat(s);
                transform.rotation = Rot2::radians(0.20 * (1.0 - e));
                let alpha = ((1.0 - u) / 0.22).clamp(0.0, 1.0);
                if let Some(mut img) = image {
                    img.color = base.with_alpha(alpha);
                }
                border.set_all(Color::srgba_u8(247, 218, 148, (230.0 * alpha) as u8));
            }
            FxKind::Projectile {
                from,
                to,
                duration,
                kind,
            } => {
                let p = (t / duration.max(0.001)).clamp(0.0, 1.0);
                let e = ease_in_out(p);
                // A gentle arc: long shots bow high, short self-casts hop up.
                let dist = from.distance(*to);
                let arc = (dist * 0.13).clamp(42.0, 96.0);
                let dx = (from.x - to.x) * (1.0 - e);
                let dy = (from.y - to.y) * (1.0 - e) - arc * (std::f32::consts::PI * p).sin();
                transform.translation = Val2::px(dx, dy);
                let s = 0.88 + 0.36 * (std::f32::consts::PI * p).sin();
                transform.scale = Vec2::splat(s);
                let alpha = if p > 0.94 {
                    (1.0 - p) / 0.06
                } else {
                    (p / 0.08).clamp(0.0, 1.0)
                };
                let (fill, rim, _) = projectile_palette(*kind);
                bg.0 = fill.with_alpha(alpha);
                border.set_all(rim.with_alpha(alpha));
            }
            FxKind::Ring {
                center,
                color,
                max_radius,
            } => {
                let e = ease_out_cubic(u);
                let r = 14.0 + (*max_radius - 14.0) * e;
                node.left = Val::Px(center.x - r);
                node.top = Val::Px(center.y - r);
                node.width = Val::Px(r * 2.0);
                node.height = Val::Px(r * 2.0);
                let alpha = (1.0 - u).powf(1.5);
                bg.0 = color.with_alpha(color.alpha() * alpha * 0.28);
                border.set_all(color.with_alpha(color.alpha() * alpha));
            }
            FxKind::FocusRing { color } => {
                let fade = pulse_alpha(t, life, 0.18, 0.24);
                let pulse = 0.62 + 0.38 * (t * 6.5).sin().abs();
                bg.0 = color.with_alpha(color.alpha() * 0.08 * fade * pulse);
                border.set_all(color.with_alpha(color.alpha() * 0.85 * fade * pulse));
            }
            FxKind::Tint { color } => {
                let alpha = (1.0 - u).powi(2);
                bg.0 = color.with_alpha(color.alpha() * alpha);
                transform.translation = Val2::ZERO;
            }
            FxKind::FadeIn { color } => {
                let alpha = (1.0 - ease_out_cubic(u)) * color.alpha();
                bg.0 = color.with_alpha(alpha);
            }
        }
    }
}

pub fn update_fx_fade_system(time: Res<Time>, mut q: Query<(&mut FxFade, &mut TextColor)>) {
    let dt = time.delta_secs();
    for (mut fade, mut color) in &mut q {
        fade.age += dt;
        let t = fade.age - fade.delay;
        if t < 0.0 {
            color.0 = fade.base.with_alpha(0.0);
            continue;
        }
        let alpha = if fade.one_shot {
            (1.0 - (t / fade.life.max(0.001)).clamp(0.0, 1.0)).powi(2)
        } else {
            pulse_alpha(t, fade.life, fade.fade_in, fade.fade_out)
        };
        color.0 = fade.base.with_alpha(fade.base.alpha() * alpha);
    }
}

/// Smoothly animate HP bars and HP labels through the values in `hp_display`.
pub fn animate_hp_system(
    time: Res<Time>,
    mut ui: ResMut<UiState>,
    mut fills: Query<(&HpFill, &mut Node, &mut BackgroundColor)>,
    mut labels: Query<(&HpLabel, &mut Text, &mut TextColor)>,
) {
    let dt = time.delta_secs();
    let k = 1.0 - (-dt * 13.0).exp();
    let view_hp: [i32; 4] = {
        let v = ui.view();
        [
            v.players[0].hp,
            v.players[1].hp,
            v.players[2].hp,
            v.players[3].hp,
        ]
    };
    for pid in 0..4 {
        let target = view_hp[pid] as f32;
        let cur = ui.hp_display[pid];
        if (cur - target).abs() > 0.015 {
            let mut next = cur + (target - cur) * k;
            if (next - target).abs() < 0.03 {
                next = target;
            }
            ui.hp_display[pid] = next;
        } else {
            ui.hp_display[pid] = target;
        }
    }
    for (fill, mut node, mut bg) in &mut fills {
        let pid = fill.0.min(3);
        let frac = (ui.hp_display[pid] / MAX_HP as f32).clamp(0.0, 1.0);
        node.width = Val::Percent(frac * 100.0);
        let rounded = ui.hp_display[pid].round() as i32;
        bg.0 = hp_color(rounded, MAX_HP);
    }
    for (label, mut text, mut color) in &mut labels {
        let pid = label.pid.min(3);
        let shown = ui.hp_display[pid].round().max(0.0) as i32;
        let new_text = if shown > 0 {
            format!("{}/{} HP", shown, label.max_hp)
        } else {
            "0 HP".to_string()
        };
        if text.0 != new_text {
            **text = new_text;
        }
        color.0 = if shown > 0 {
            Color::srgba_u8(236, 224, 200, 235)
        } else {
            CRIMSON
        };
    }
}

/// Gentle pulse for the active-turn dots in opponent panels.
#[derive(Component)]
pub struct PulseDot {
    pub phase: f32,
}

pub fn animate_pulse_dots(
    time: Res<Time>,
    mut q: Query<(&PulseDot, &mut UiTransform, &mut BackgroundColor)>,
) {
    let t = time.elapsed_secs();
    for (dot, mut tr, mut bg) in &mut q {
        let s = 1.0 + 0.35 * (t * 3.2 + dot.phase).sin();
        tr.scale = Vec2::splat(s);
        let a = 0.72 + 0.28 * (t * 3.2 + dot.phase).sin();
        bg.0 = GOLD_BRIGHT.with_alpha(a);
    }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beats_capture_cast_damage_and_elimination() {
        // Morvan: A♠ + 3♣... ; Selene at 2 HP dies to a 2-damage Fireball.
        let mut g = Game::new_game(11);
        for p in &mut g.players {
            p.hand.clear();
            p.alive = true;
            p.hp = MAX_HP;
            p.ward = 0;
            p.fire_shield = false;
            p.fire_shield_bonus = 0;
            p.court_ward = false;
            p.stoked_this_turn = false;
        }
        g.heat = 0;
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.players[1].hand = vec![Card::from_id(0), Card::from_id(41), Card::from_id(4), Card::from_id(18)]; // A♠, 3♣...
        g.players[2].hand = vec![Card::from_id(29), Card::from_id(28), Card::from_id(16)]; // 4♦...
        g.players[2].hp = 2;
        g.discard.clear();
        g.awaiting = None;
        g.log.clear();
        let before = g.clone();
        let start = before.log.len();
        g.begin_log_capture();
        g.play_ace(1, 0, 2);
        let snaps = g.take_log_capture();
        let logs = g.log[start..].to_vec();
        assert_eq!(snaps.len(), logs.len());
        let beats = build_beats(&before, &logs, &snaps);
        assert!(!beats.is_empty());
        let cast = beats
            .iter()
            .find(|b| b.text.contains("casts Fireball at"))
            .expect("fireball cast beat");
        assert_eq!(
            cast.visual.projectiles,
            vec![CardProjectile::new(1, 2, ProjectileKind::Fire)],
            "casting Fireball throws one fire projectile at the chosen rival"
        );
        assert_eq!(cast.visual.actor, Some(1));
        assert_eq!(cast.visual.target, Some(2));
        assert_eq!(cast.visual.played, vec![0]);
        assert_eq!(cast.cue, SfxCue::Fireball);

        let dmg = beats
            .iter()
            .find(|b| b.text.contains("fire damage"))
            .expect("damage beat");
        assert_eq!(dmg.visual.damage, vec![(2, -2)]);
        assert!(dmg.visual.eliminated.is_empty(), "the knockout is its own beat");

        let out = beats
            .iter()
            .find(|b| b.text.contains("out of the ritual"))
            .expect("elimination beat");
        assert_eq!(out.visual.eliminated, vec![2]);
        assert_eq!(out.cue, SfxCue::Eliminate);
        assert_eq!(out.tone, BeatTone::Danger);
    }

    #[test]
    fn duel_and_heal_beats_classify() {
        // Human 2♥ + K♠ vs Morvan 3♣: duel reveal, win, damage, then Morvan's
        // turn draw beat; and separately a Mending Bubble heal beat.
        let mut ui = UiState::default();
        ui.start_new_game();
        ui.game.players[HUMAN].hand = vec![Card::from_id(14), Card::from_id(12), Card::from_id(29), Card::from_id(5)];
        ui.game.players[1].hand = vec![Card::from_id(41), Card::from_id(16), Card::from_id(18), Card::from_id(19)];
        ui.game.players[2].hand = vec![Card::from_id(33), Card::from_id(34)];
        ui.game.players[3].hand = vec![Card::from_id(48), Card::from_id(49)];
        ui.game.discard.clear();
        ui.game.awaiting = None;
        ui.selected_card = Some(0);
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(matches!(ui.game.awaiting, Some(Await::Wager { .. })));
        assert!(ui.pending_sounds.iter().any(|(c, _)| *c == SfxCue::Guess), "duel challenge sound");
        assert!(ui.pending_fx.iter().any(|f| matches!(
            f,
            FxRequest::Projectile { from: 0, to: 1, kind: ProjectileKind::Duel, .. }
        )));
        let hand: Vec<Card> = ui.game.players[HUMAN].hand.clone();
        let k_idx = hand.iter().position(|c| c.id == 12).unwrap();
        ui.pending_sounds.clear();
        ui.pending_fx.clear();
        dispatch_action(&mut ui, Action::ChooseWager(k_idx));
        assert_eq!(ui.game.players[1].hp, MAX_HP - 2);
        assert!(ui.pending_sounds.iter().any(|(c, _)| *c == SfxCue::GuessHit), "duel win sound");
        assert!(ui.pending_sounds.iter().any(|(c, _)| *c == SfxCue::Damage), "duel damage sound");
        assert!(ui.pending_fx.iter().any(|f| matches!(
            f,
            FxRequest::Projectile { from: 0, to: 1, kind: ProjectileKind::Duel, .. }
        )), "winning the duel throws a projectile at the loser");
        let toast_texts: Vec<String> = ui
            .pending_fx
            .iter()
            .filter_map(|f| match f {
                FxRequest::Toast { kicker, .. } => Some(kicker.clone()),
                _ => None,
            })
            .collect();
        assert!(toast_texts.iter().any(|k| k.contains("WAGERS REVEALED")), "{toast_texts:?}");
        assert!(toast_texts.iter().any(|k| k.contains("DUEL · WON")), "{toast_texts:?}");
        assert!(toast_texts.iter().any(|k| k.contains("FIRE DAMAGE")), "{toast_texts:?}");
        assert!(!ui.is_presenting());
        assert!(ui.game.log_snapshots.is_none(), "capture buffer must not leak");
    }

    #[test]
    fn court_card_beats_use_unique_kickers() {
        let before = Game::new_game(5);
        let cases: [(&str, &str); 10] = [
            (
                "You play Jack's Vow (Jack of Hearts) and restore 2 HP and raise 2 Ward. (9/10 HP, 2 Ward)",
                "JACK'S VOW",
            ),
            (
                "You play Jack's Windfall (Jack of Diamonds) and draw 2 cards from the deck. (30 left in the deck.)",
                "JACK'S WINDFALL",
            ),
            (
                "Morvan plays Jack's Shakedown (Jack of Clubs) against You!",
                "JACK'S SHAKEDOWN",
            ),
            (
                "You play Queen's Mercy (Queen of Hearts) and restore 5 HP; every rival restores 1 HP. (10/10 HP)",
                "QUEEN'S MERCY",
            ),
            (
                "Morvan plays Queen's Command (Queen of Clubs) and orders You to submit!",
                "QUEEN'S COMMAND",
            ),
            (
                "You play King's Hex (King of Spades) and lay a King's Hex on Morvan!",
                "KING'S HEX",
            ),
            (
                "You take King's Gift (King of Hearts) from Morvan's hand under King's Ransom! Morvan draws a replacement.",
                "KING'S RANSOM",
            ),
            (
                "Morvan plays King's Standard (King of Clubs) and rallies the court!",
                "KING'S STANDARD",
            ),
            (
                "You wager King's Hex (King of Spades); Morvan wagers Four of Hearts.",
                "DUEL · WAGERS REVEALED",
            ),
            (
                "You place Jack's Vow (Jack of Hearts) on the bottom of the deck.",
                "RECLAIM · RETURN · YOU",
            ),
        ];
        let logs: Vec<LogEntry> = cases
            .iter()
            .map(|(text, _)| LogEntry {
                turn: 2,
                text: (*text).to_string(),
                kind: LogKind::Spell,
                projectiles: Vec::new(),
            })
            .collect();
        let snaps = vec![before.clone(); logs.len()];
        let beats = build_beats(&before, &logs, &snaps);
        for (i, (text, expected)) in cases.iter().enumerate() {
            assert_eq!(
                beats[i].kicker, *expected,
                "wrong kicker for {text}: got {}",
                beats[i].kicker
            );
        }
    }

    #[test]
    fn human_dispatch_schedules_sounds_and_leaves_no_snapshot_buffers() {
        let mut ui = UiState::default();
        ui.start_new_game();
        ui.game.players[HUMAN].hand = vec![Card::from_id(0), Card::from_id(41), Card::from_id(29), Card::from_id(4)];
        ui.game.players[1].hand = vec![Card::from_id(25), Card::from_id(19), Card::from_id(16)];
        ui.game.players[2].hand = vec![Card::from_id(33), Card::from_id(34)];
        ui.game.players[3].hand = vec![Card::from_id(48), Card::from_id(49)];
        ui.game.discard.clear();
        ui.game.awaiting = None;
        ui.overlay = None;
        ui.selected_card = Some(0);
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(ui.game.log_snapshots.is_none());
        assert!(ui.pending_sounds.iter().any(|(c, _)| *c == SfxCue::Fireball));
        assert!(ui.pending_sounds.iter().any(|(c, _)| *c == SfxCue::Damage));
        assert!(ui.pending_fx.iter().any(|f| matches!(
            f,
            FxRequest::Projectile { from: 0, to: 1, kind: ProjectileKind::Fire, .. }
        )), "playing Fireball schedules a fire projectile at the chosen rival");
        assert!(!ui.is_presenting());
        assert!(ui.game.players[1].hp == MAX_HP - 2);
    }

    #[test]
    fn ai_presentation_replays_every_log_and_finishes() {
        let mut ui = UiState::default();
        ui.start_new_game();
        ui.screen = Screen::Game;
        // Make sure Morvan has a simple playable hand.
        ui.game.players[1].hand = vec![Card::from_id(41), Card::from_id(4), Card::from_id(33), Card::from_id(20)];
        ui.game.current = 1;
        ui.game.phase = Phase::AiTurn;
        ui.game.awaiting = None;
        let before = ui.game.clone();
        let start = before.log.len();
        let before_log_len = before.log.len();
        ui.game.begin_log_capture();
        ui.game.ai_take_turn();
        let snaps = ui.game.take_log_capture();
        let logs = ui.game.log[start..].to_vec();
        assert!(!logs.is_empty());
        assert_eq!(logs.len(), snaps.len());
        begin_ai_presentation(&mut ui, before, &logs, &snaps);
        assert!(ui.is_presenting());
        assert_eq!(ui.shown_game.as_ref().unwrap().log.len(), before_log_len);
        assert_eq!(ui.presentation.queue.len(), logs.len());
        // Simulate a long period of time in small steps without Bevy.
        let mut guard = 0;
        while ui.is_presenting() && guard < 2000 {
            guard += 1;
            step_presentation_for_test(&mut ui, 0.05);
        }
        assert!(!ui.is_presenting(), "presentation must finish");
        assert!(ui.shown_game.is_none());
    }

    #[test]
    fn input_is_blocked_during_cpu_replay() {
        let mut ui = UiState::default();
        ui.start_new_game();
        ui.screen = Screen::Game;
        ui.game.players[1].hand = vec![Card::from_id(41), Card::from_id(4), Card::from_id(33), Card::from_id(20)];
        ui.game.current = 1;
        ui.game.phase = Phase::AiTurn;
        ui.game.awaiting = None;
        let before = ui.game.clone();
        let start = before.log.len();
        ui.game.begin_log_capture();
        ui.game.ai_take_turn();
        let snaps = ui.game.take_log_capture();
        let logs = ui.game.log[start..].to_vec();
        begin_ai_presentation(&mut ui, before, &logs, &snaps);
        assert!(ui.is_presenting());
        ui.pending_sounds.clear();
        // Selecting a card or passing is refused while the CPU acts.
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::PassTurn);
        assert_eq!(ui.selected_card, None);
        assert!(ui.shown_game.is_some(), "the replay snapshot must stay in control");
        assert_eq!(
            ui.pending_sounds
                .iter()
                .filter(|(c, _)| *c == SfxCue::Deny)
                .count(),
            2
        );
        // Opening the pause menu is allowed and freezes the replay clock.
        dispatch_action(&mut ui, Action::OpenGameMenu);
        assert!(matches!(ui.overlay, Some(Overlay::GameMenu)));
    }

    /// Mirrors `presentation_system` without Bevy's `Time` resource.
    fn step_presentation_for_test(ui: &mut UiState, dt: f32) {
        if ui.presentation.current.is_none() {
            if ui.presentation.queue.is_empty() {
                return;
            }
            ui.presentation.gap -= dt;
            if ui.presentation.gap > 0.0 {
                return;
            }
            if let Some(beat) = ui.presentation.queue.pop_front() {
                ui.presentation.step += 1;
                let step = ui.presentation.step;
                let total = ui.presentation.total.max(step);
                ui.shown_game = Some(beat.snapshot.clone());
                render_beat_fx(ui, &beat, 0.0, Some((step, total)));
                ui.presentation.current = Some(ActiveBeat { beat, age: 0.0 });
            }
            return;
        }
        let mut finished = false;
        if let Some(active) = ui.presentation.current.as_mut() {
            active.age += dt;
            if active.age >= active.beat.hold {
                finished = true;
            }
        }
        if finished {
            ui.presentation.current = None;
            ui.presentation.gap = BEAT_GAP;
            if ui.presentation.queue.is_empty() {
                finish_ai_presentation(ui);
            }
        }
    }
}
