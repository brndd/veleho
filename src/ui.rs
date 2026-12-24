//! Bevy UI: state, input handling, animation timers, and the board/menu views.
//! Everything is drawn with ordinary Bevy UI nodes and generated PNGs so it
//! runs on desktop, WebGL2 browsers and mobile targets alike.

use web_time::{SystemTime, UNIX_EPOCH};

use bevy::input::ButtonInput;
use bevy::picking::hover::Hovered;
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::UiScale;
use bevy::ui_widgets::{Activate, Button};
use bevy::window::PrimaryWindow;

use crate::game::*;
use crate::overlays;
use crate::presentation::{self, FxRequest, PresentationState, Sfx, SfxCue};

// ---------------------------------------------------------------------------
// Colours and styles
// ---------------------------------------------------------------------------
pub const INK: Color = Color::srgb_u8(43, 25, 13);
pub const GOLD: Color = Color::srgb_u8(205, 163, 82);
pub const GOLD_BRIGHT: Color = Color::srgb_u8(247, 218, 148);
pub const GOLD_DIM: Color = Color::srgb_u8(145, 106, 54);
pub const BONE: Color = Color::srgb_u8(242, 230, 204);
pub const MUTED: Color = Color::srgb_u8(176, 162, 138);
pub const MUTED_DIM: Color = Color::srgb_u8(130, 120, 108);
pub const CYAN: Color = Color::srgb_u8(126, 226, 255);
pub const CYAN_DIM: Color = Color::srgb_u8(66, 138, 168);
pub const CRIMSON: Color = Color::srgb_u8(206, 68, 58);
pub const GREEN: Color = Color::srgb_u8(124, 202, 138);
pub const AMBER: Color = Color::srgb_u8(236, 186, 84);
pub const PANEL_BG: Color = Color::srgba_u8(11, 19, 32, 242);
pub const PANEL_BG_ACTIVE: Color = Color::srgba_u8(17, 29, 47, 247);
pub const PANEL_BG_DEAD: Color = Color::srgba_u8(10, 12, 18, 215);


// ---------------------------------------------------------------------------
// Assets
// ---------------------------------------------------------------------------
#[derive(Resource, Clone)]
pub struct Fonts {
    pub title: Handle<Font>,        // Cinzel Decorative Bold
    pub title_black: Handle<Font>,  // Cinzel Decorative Black
    pub heading_bold: Handle<Font>, // Cinzel Bold
    pub heading_black: Handle<Font>,
    pub body: Handle<Font>,         // Cormorant Garamond Medium
    pub body_semibold: Handle<Font>,
    pub body_italic: Handle<Font>,  // Cormorant Medium Italic
    pub sans: Handle<Font>,         // Alegreya Sans Regular
    pub sans_medium: Handle<Font>,
    pub sans_bold: Handle<Font>,
}

#[derive(Resource, Clone)]
pub struct Art {
    pub board: Handle<Image>,
    pub card_back: Handle<Image>,
    pub cards: Vec<Handle<Image>>,
    pub portraits: Vec<Handle<Image>>,
}

// ---------------------------------------------------------------------------
// Actions, overlays and UI state
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulesFrom {
    MainMenu,
    Game,
    GameMenu,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Game,
}

#[derive(Clone, Debug)]
pub enum PlaySource {
    Card(usize),
    JokerCopy { idx: usize, copy: CopySpell },
    BlackPair { indices: [usize; 2], spell: BlackSpell },
}

#[derive(Clone, Debug)]
pub enum GuessMode {
    Own { source: PlaySource, target: usize },
    Revenge { attacker: usize },
}

#[derive(Clone, Debug)]
pub enum Overlay {
    Rules { page: usize, from: RulesFrom },
    GameMenu,
    Log { page: usize },
    DiscardPile { page: usize },
    BlackSpells { indices: [usize; 2] },
    RedSpells { indices: [usize; 2] },
    JokerSpells { idx: usize },
    Guess { mode: GuessMode },
    ConfirmPataQ { idx: usize },
}

#[derive(Clone, Debug)]
pub enum Action {
    StartGame,
    Restart,
    NextRound,
    MainMenu,
    Quit,
    OpenRules { from: RulesFrom },
    RulesNav(i32),
    CloseRules,
    OpenGameMenu,
    Resume,
    ToggleSound,
    OpenLog,
    OpenDiscard,
    CloseOverlay,
    LogNewer,
    LogOlder,
    DiscardNewer,
    DiscardOlder,
    // Hand & turn
    HandCard(usize),
    CancelSelection,
    PlayPlain(usize),
    PlayTen(usize),
    OpenPairChooser,
    OpenJokerChooser(usize),
    TargetPlayer(usize),
    ChooseBlackSpell(BlackSpell),
    ChooseRedSpell(RedSpell),
    ChooseJokerCopy(CopySpell),
    Guess(Guess),
    CancelGuess,
    SkipRevenge,
    AckReveal,
    ConfirmBottom,
    OpenConfirmPataQ(usize),
    ConfirmPataQ(usize),
    PassTurn,
}

#[derive(Clone, Debug)]
pub struct TargetPlan {
    pub source: PlaySource,
    pub kind: TargetKind,
    pub need: usize,
    pub chosen: Vec<usize>,
}

/// Round wins needed to claim a best-of-five match.
pub const ROUNDS_TO_WIN: u32 = 3;
/// Maximum number of rounds in a match.
pub const MAX_ROUNDS: u32 = 5;

#[derive(Clone, Debug)]
pub struct RoundRecord {
    pub round: u32,
    pub winners: Vec<usize>,
}

/// Best-of-five match state: each `Game` is one round; this survives between rounds.
#[derive(Clone, Debug)]
pub struct MatchState {
    /// Current round, 1-based.
    pub round_number: u32,
    /// Round wins per wizard.
    pub round_wins: [u32; 4],
    /// One entry per finished round.
    pub history: Vec<RoundRecord>,
    pub decided: bool,
    pub match_winners: Vec<usize>,
}

impl Default for MatchState {
    fn default() -> Self {
        MatchState {
            round_number: 1,
            round_wins: [0; 4],
            history: Vec::new(),
            decided: false,
            match_winners: Vec::new(),
        }
    }
}

impl MatchState {
    /// Compact score line used in banners: "You 1 · Morvan 0 · Selene 1 · Azrael 0".
    pub fn score_line(&self) -> String {
        format!(
            "You {} · {} {} · {} {} · {} {}",
            self.round_wins[0],
            PLAYER_SETUP[1].0,
            self.round_wins[1],
            PLAYER_SETUP[2].0,
            self.round_wins[2],
            PLAYER_SETUP[3].0,
            self.round_wins[3]
        )
    }

    pub fn wins_needed(&self, pid: usize) -> u32 {
        ROUNDS_TO_WIN.saturating_sub(self.round_wins[pid])
    }
}

#[derive(Resource)]
pub struct UiState {
    pub screen: Screen,
    pub game: Game,
    pub match_state: MatchState,
    pub overlay: Option<Overlay>,
    pub selected_card: Option<usize>,
    pub plan: Option<TargetPlan>,
    pub bottom_selected: Vec<usize>,
    pub dirty: bool,
    pub ai_timer: f32,
    pub ai_pending_serial: Option<u32>,
    /// Countdown of human-action FX still playing before a CPU turn may start.
    pub ai_wait_fx: f32,
    /// Snapshot of the board currently being replayed during a CPU turn.
    /// `None` means the board renders the live `game` directly.
    pub shown_game: Option<Game>,
    pub presentation: PresentationState,
    pub pending_fx: Vec<FxRequest>,
    pub pending_sounds: Vec<(SfxCue, f32)>,
    pub sound_on: bool,
    pub clear_fx: bool,
    /// Smoothed HP values used by the animated HP bars.
    pub hp_display: [f32; 4],
    seed_counter: u64,
}

impl Default for UiState {
    fn default() -> Self {
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x5EED_CAFE);
        UiState {
            screen: Screen::Menu,
            game: Game::new_game(t | 1),
            match_state: MatchState::default(),
            overlay: None,
            selected_card: None,
            plan: None,
            bottom_selected: Vec::new(),
            dirty: true,
            ai_timer: 1.2,
            ai_pending_serial: None,
            ai_wait_fx: 0.0,
            shown_game: None,
            presentation: PresentationState::default(),
            pending_fx: Vec::new(),
            pending_sounds: Vec::new(),
            sound_on: true,
            clear_fx: false,
            hp_display: [MAX_HP as f32; 4],
            seed_counter: 1,
        }
    }
}

impl UiState {
    pub fn next_seed(&mut self) -> u64 {
        self.seed_counter = self.seed_counter.wrapping_add(1);
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xABCD_1234);
        let mut s = t ^ self.seed_counter.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5EED_0F_57A7;
        if s == 0 {
            s = 42;
        }
        s
    }

    /// Begin a brand-new best-of-five match (Round 1 of up to 5).
    pub fn start_new_game(&mut self) {
        self.match_state = MatchState::default();
        self.begin_round_game();
    }

    /// Deal the next round, keeping the match score. Does nothing once the
    /// match is decided or all five rounds have been played.
    pub fn start_next_round(&mut self) {
        if self.match_state.decided || self.match_state.round_number >= MAX_ROUNDS {
            return;
        }
        self.match_state.round_number += 1;
        self.begin_round_game();
    }

    fn begin_round_game(&mut self) {
        let seed = self.next_seed();
        self.game = Game::new_game(seed);
        self.screen = Screen::Game;
        self.overlay = None;
        self.clear_selection();
        self.bottom_selected.clear();
        presentation::sync_visuals(self);
    }

    /// Fold the finished round into the match score exactly once. First wizard
    /// to 3 round wins takes the match; if five rounds pass without a triple
    /// winner, the highest round-win total wins (ties share the match).
    pub fn record_round_if_needed(&mut self) {
        if self.game.phase != Phase::GameOver {
            return;
        }
        if self.match_state.history.len() as u32 >= self.match_state.round_number {
            return;
        }
        let round = self.match_state.round_number;
        let winners = self.game.winners.clone();
        for &w in &winners {
            if w < 4 {
                self.match_state.round_wins[w] += 1;
            }
        }
        self.match_state.history.push(RoundRecord { round, winners });

        let max_w = *self.match_state.round_wins.iter().max().unwrap_or(&0);
        let reached_target = self
            .match_state
            .round_wins
            .iter()
            .any(|&w| w >= ROUNDS_TO_WIN);
        let final_round = round >= MAX_ROUNDS;
        if reached_target || final_round {
            self.match_state.decided = true;
            self.match_state.match_winners = if max_w > 0 {
                (0..4)
                    .filter(|&p| self.match_state.round_wins[p] == max_w)
                    .collect()
            } else {
                Vec::new()
            };
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected_card = None;
        self.plan = None;
    }

    /// The game state the board should paint: the AI replay snapshot while a
    /// CPU turn is being presented, otherwise the live game.
    pub fn view(&self) -> &Game {
        self.shown_game.as_ref().unwrap_or(&self.game)
    }

    /// True while a CPU turn replay owns the board.
    pub fn is_presenting(&self) -> bool {
        self.shown_game.is_some() || self.presentation.is_active()
    }

    /// Drop all transient visuals and snap HP bars to the live game. Used by
    /// the screenshot harness when loading curated scenes.
    pub fn sync_visuals_to_game(&mut self) {
        presentation::sync_visuals(self);
    }
}

// ---------------------------------------------------------------------------
// Marker components
// ---------------------------------------------------------------------------
#[derive(Component)]
pub struct UiRoot;

/// Background board image on the persistent shell.
#[derive(Component)]
pub struct BoardTint;

/// Persistent container whose children are rebuilt whenever `UiState::dirty`.
#[derive(Component)]
pub struct RebuildLayer;

#[derive(Component, Clone)]
pub struct ActionButton(pub Action);

#[derive(Component, Clone)]
pub struct HoverStyle {
    pub normal_bg: Color,
    pub hover_bg: Color,
    pub normal_border: Color,
    pub hover_border: Color,
}

#[derive(Component)]
pub struct ThinkingDots {
    pub base: String,
    pub dots: usize,
    pub timer: f32,
}

/// Animated fill of a wizard's HP bar (index = player id).
#[derive(Component)]
pub struct HpFill(pub usize);

/// Text label that mirrors the animated HP value.
#[derive(Component)]
pub struct HpLabel {
    pub pid: usize,
    pub max_hp: i32,
}

// ---------------------------------------------------------------------------
// Layout & spawning helpers
// ---------------------------------------------------------------------------
pub fn abs(left: f32, top: f32, width: f32, height: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        top: Val::Px(top),
        width: Val::Px(width),
        height: Val::Px(height),
        ..default()
    }
}

pub fn fill() -> Node {
    Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        ..default()
    }
}

/// Scale small/medium UI copy up for HiDPI screens and mobile.
///
/// Layout sizes are authored against the 1600×1000 board, but anything below
/// ~17 px became too small once scaled into a 1440×900 window (and would be
/// tiny on a phone). This mapping lifts micro-labels, body text and button
/// copy while leaving large display titles unchanged. Panels were re-laid out
/// and copy shortened to match.
pub fn readable_size(size: f32) -> f32 {
    if size <= 11.8 {
        size + 4.4
    } else if size <= 14.0 {
        size + 4.0
    } else if size <= 17.0 {
        size + 3.2
    } else if size <= 23.0 {
        size + 2.4
    } else if size <= 34.0 {
        size * 1.10
    } else {
        size
    }
}

/// Single-line label (never shrinks in a flex row).
pub fn label(p: &mut ChildSpawnerCommands, text: impl AsRef<str>, font: &Handle<Font>, size: f32, color: Color) {
    let size = readable_size(size);
    p.spawn((
        Text::new(text.as_ref().to_owned()),
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        TextLayout::default(),
        Node {
            flex_shrink: 0.0,
            ..default()
        },
    ));
}

/// Wrapping label constrained to `width` pixels.
pub fn label_w(
    p: &mut ChildSpawnerCommands,
    text: impl AsRef<str>,
    font: &Handle<Font>,
    size: f32,
    color: Color,
    width: f32,
    justify: Justify,
) {
    let size = readable_size(size);
    p.spawn((
        Text::new(text.as_ref().to_owned()),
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
    ));
}

#[derive(Clone)]
pub struct ButtonLook {
    pub bg: Color,
    pub hover_bg: Color,
    pub border: Color,
    pub hover_border: Color,
    pub text: Color,
    pub radius: f32,
    pub border_w: f32,
}

impl ButtonLook {
    pub fn primary() -> Self {
        ButtonLook {
            bg: Color::srgb_u8(223, 181, 97),
            hover_bg: Color::srgb_u8(247, 218, 148),
            border: Color::srgb_u8(250, 230, 178),
            hover_border: Color::srgb_u8(255, 248, 225),
            text: Color::srgb_u8(35, 21, 10),
            radius: 10.0,
            border_w: 2.0,
        }
    }
    pub fn secondary() -> Self {
        ButtonLook {
            bg: Color::srgba_u8(13, 23, 39, 242),
            hover_bg: Color::srgba_u8(27, 46, 74, 250),
            border: GOLD_DIM,
            hover_border: GOLD_BRIGHT,
            text: BONE,
            radius: 10.0,
            border_w: 2.0,
        }
    }
    pub fn ghost() -> Self {
        ButtonLook {
            bg: Color::srgba_u8(13, 23, 39, 120),
            hover_bg: Color::srgba_u8(27, 46, 74, 220),
            border: Color::srgba_u8(145, 106, 54, 140),
            hover_border: GOLD_BRIGHT,
            text: Color::srgba_u8(242, 230, 204, 220),
            radius: 9.0,
            border_w: 1.5,
        }
    }
    pub fn danger() -> Self {
        ButtonLook {
            bg: Color::srgb_u8(122, 32, 34),
            hover_bg: Color::srgb_u8(166, 46, 44),
            border: Color::srgb_u8(226, 150, 88),
            hover_border: Color::srgb_u8(255, 214, 160),
            text: Color::srgb_u8(255, 238, 212),
            radius: 10.0,
            border_w: 2.0,
        }
    }
    pub fn cyan() -> Self {
        ButtonLook {
            bg: Color::srgb_u8(24, 68, 88),
            hover_bg: Color::srgb_u8(35, 104, 130),
            border: CYAN_DIM,
            hover_border: CYAN,
            text: Color::srgb_u8(224, 248, 255),
            radius: 10.0,
            border_w: 2.0,
        }
    }
    pub fn hover_style(&self) -> HoverStyle {
        HoverStyle {
            normal_bg: self.bg,
            hover_bg: self.hover_bg,
            normal_border: self.border,
            hover_border: self.hover_border,
        }
    }
}

/// Spawn a button whose content is built by `build`.
pub fn spawn_button<F>(
    p: &mut ChildSpawnerCommands,
    action: Action,
    look: &ButtonLook,
    mut node: Node,
    build: F,
) where
    F: FnOnce(&mut ChildSpawnerCommands),
{
    node.border = UiRect::all(Val::Px(look.border_w));
    node.border_radius = BorderRadius::all(Val::Px(look.radius));
    p.spawn((
        Button,
        Hovered::default(),
        ActionButton(action),
        BackgroundColor(look.bg),
        BorderColor::all(look.border),
        look.hover_style(),
        node,
    ))
    .with_children(build);
}

/// A simple single-label button.
pub fn text_button(
    p: &mut ChildSpawnerCommands,
    action: Action,
    look: &ButtonLook,
    mut node: Node,
    text: impl Into<String>,
    font: &Handle<Font>,
    size: f32,
) {
    node.align_items = AlignItems::Center;
    node.justify_content = JustifyContent::Center;
    let color = look.text;
    let font = font.clone();
    let content = text.into();
    spawn_button(p, action, look, node, move |b| {
        label(b, content, &font, size, color);
    });
}

/// A disabled look-alike button (no interaction).
pub fn disabled_button(
    p: &mut ChildSpawnerCommands,
    mut node: Node,
    text: impl AsRef<str>,
    font: &Handle<Font>,
    size: f32,
) {
    node.border = UiRect::all(Val::Px(1.5));
    node.border_radius = BorderRadius::all(Val::Px(9.0));
    node.align_items = AlignItems::Center;
    node.justify_content = JustifyContent::Center;
    p.spawn((
        node,
        BackgroundColor(Color::srgba_u8(10, 14, 22, 160)),
        BorderColor::all(Color::srgba_u8(90, 80, 68, 140)),
    ))
    .with_children(|b| {
        label(b, text, font, size, Color::srgba_u8(150, 138, 120, 150));
    });
}

pub fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn hp_color(hp: i32, max_hp: i32) -> Color {
    let frac = hp as f32 / max_hp.max(1) as f32;
    if frac > 0.6 {
        GREEN
    } else if frac > 0.3 {
        AMBER
    } else {
        Color::srgb_u8(228, 92, 80)
    }
}

pub fn status_chips(player: &Player) -> Vec<(&'static str, Color, Color)> {
    let mut chips = Vec::new();
    if !player.alive {
        chips.push(("ELIMINATED", Color::srgba_u8(150, 34, 38, 230), Color::srgb_u8(255, 190, 170)));
        return chips;
    }
    if player.shield_8 {
        chips.push(("8 WARD", Color::srgba_u8(26, 92, 118, 230), CYAN));
    }
    if player.court_ward {
        chips.push(("COURT WARD", Color::srgba_u8(74, 46, 128, 230), Color::srgb_u8(216, 190, 255)));
    }
    if player.fire_shield {
        chips.push(("FIRE SHIELD", Color::srgba_u8(126, 58, 22, 235), Color::srgb_u8(255, 206, 138)));
    }
    if player.bubble {
        chips.push(("BUBBLE", Color::srgba_u8(18, 96, 94, 230), Color::srgb_u8(152, 246, 226)));
    }
    chips
}

pub fn spawn_chips(p: &mut ChildSpawnerCommands, player: &Player, show_none: bool, font: &Handle<Font>) {
    let chips = status_chips(player);
    if chips.is_empty() {
        if show_none && player.alive {
            p.spawn((
                Node {
                    padding: UiRect::px(6.0, 6.0, 2.0, 2.0),
                    border: UiRect::all(Val::Px(1.0)),
                    
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(255, 255, 255, 0)),
                BorderColor::all(Color::srgba_u8(255, 255, 255, 0)),
            ));
        }
        return;
    }
    for (name, bg, fg) in chips {
        p.spawn((
            Node {
                padding: UiRect::px(6.0, 6.0, 2.0, 2.0),
                border: UiRect::all(Val::Px(1.0)),
                
                margin: UiRect::px(0.0, 4.0, 0.0, 2.0),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(Color::srgba_u8(255, 255, 255, 50)),
        ))
        .with_children(|c| {
            label(c, name, font, 11.5, fg);
        });
    }
}

// ---------------------------------------------------------------------------
// Card text helpers
// ---------------------------------------------------------------------------
pub fn card_title(card: Card) -> String {
    if card.is_pata_q() {
        "PATA Q".to_string()
    } else if card.is_joker() {
        "JOKER".to_string()
    } else {
        card.name().to_uppercase()
    }
}

pub fn card_tagline(card: Card) -> String {
    if card.is_pata_q() {
        return "Highest card — playing it kills you".to_string();
    }
    match card.rank {
        Rank::Ace => "Fireball · 1 HP".to_string(),
        Rank::Two => "Compare hidden cards".to_string(),
        Rank::Three | Rank::Four | Rank::Five | Rank::Six | Rank::Seven => {
            if card.is_black() {
                "Black magic · pair with a black 3–7".to_string()
            } else {
                "Protection · pair with a red 3–7".to_string()
            }
        }
        Rank::Eight => "Octet Ward · blocks all spells".to_string(),
        Rank::Nine => "Forced if you hold a 3–7".to_string(),
        Rank::Ten => "Draw 2 · return 2 to bottom".to_string(),
        Rank::Jack => "Guess a hidden hand".to_string(),
        Rank::Queen => "Peek at a hidden hand".to_string(),
        Rank::King => "Swap your remaining card".to_string(),
        Rank::Joker => "Copy a spell, or pair with a 3–7".to_string(),
    }
}

pub fn card_description(card: Card) -> &'static str {
    if card.is_pata_q() {
        return "Beats every card. Playing it eliminates you; Pikkupaha or Musta surma can force it out. Unlocks a Joker.";
    }
    match card.rank {
        Rank::Ace => "Pick a target. They discard, suffer their Fireball response, and redraw if alive.",
        Rank::Two => "Compare your other card with the target's. Lower card is out; ties and Jokers are safe.",
        Rank::Three | Rank::Four | Rank::Five | Rank::Six | Rank::Seven => {
            if card.is_black() {
                "Pair with a black 3–7 or Joker: Kirottu, Pikkupaha or Veijariheitto."
            } else {
                "Pair with a red 3–7 or Joker: Tulikilpi, Bubble Shield or Hovin turva."
            }
        }
        Rank::Eight => "No opponent spell can target you until your next turn.",
        Rank::Nine => "Must be played if you also hold a literal 3–7. Otherwise a plain discard.",
        Rank::Ten => "Draw 2, then put 2 from your hand on the bottom of the deck. Pata Q is safe there.",
        Rank::Jack => "Guess the target's hand card. No Jacks. Guess Pata Q, Joker or a rank exactly. A right guess eliminates.",
        Rank::Queen => "Secretly view the target's hand card. Blocked by 8 and Court Ward.",
        Rank::King => "Swap your remaining card with the target's. Pata Q received is safe. Blocked by 8 and Court Ward.",
        Rank::Joker => "Copy a spell with 2 Aces discarded or Pata Q held. Also pairs with a 3–7.",
    }
}

pub fn copy_blurb(copy: CopySpell) -> &'static str {
    match copy {
        CopySpell::Two => "Compare your other card with the target's. Lower drops; ties and Jokers are safe.",
        CopySpell::Eight => "Gain Octet Ward until your next turn.",
        CopySpell::Ten => "Draw 2, then return 2 to the bottom of the deck.",
        CopySpell::Jack => "Guess the target's hand. Guess Pata Q or Joker exactly.",
        CopySpell::Queen => "Secretly view the target's hand card and mark it SEEN.",
        CopySpell::King => "Swap your other card with the target's.",
        CopySpell::Ace => "Cast Fireball at a target and trigger their hand card's response.",
    }
}

// ---------------------------------------------------------------------------
// Startup & systems
// ---------------------------------------------------------------------------
fn load_font(asset_server: &AssetServer, name: &str) -> Handle<Font> {
    asset_server.load(format!("fonts/{name}"))
}

pub fn setup(mut commands: Commands, asset_server: Res<AssetServer>, mut ui: ResMut<UiState>) {
    commands.spawn(Camera2d);

    let fonts = Fonts {
        title: load_font(&asset_server, "CinzelDecorative-Bold.ttf"),
        title_black: load_font(&asset_server, "CinzelDecorative-Black.ttf"),
        heading_bold: load_font(&asset_server, "Cinzel-Bold.ttf"),
        heading_black: load_font(&asset_server, "Cinzel-Black.ttf"),
        body: load_font(&asset_server, "CormorantGaramond-Medium.ttf"),
        body_semibold: load_font(&asset_server, "CormorantGaramond-SemiBold.ttf"),
        body_italic: load_font(&asset_server, "CormorantGaramond-MediumItalic.ttf"),
        sans: load_font(&asset_server, "AlegreyaSans-Regular.ttf"),
        sans_medium: load_font(&asset_server, "AlegreyaSans-Medium.ttf"),
        sans_bold: load_font(&asset_server, "AlegreyaSans-Bold.ttf"),
    };

    let cards = (0..54)
        .map(|id| asset_server.load(format!("generated/cards/card_{id:02}.png")))
        .collect();
    let portraits = (0..4)
        .map(|id| asset_server.load(format!("generated/portraits/player_{id}.png")))
        .collect();
    let art = Art {
        board: asset_server.load("generated/ui/board_bg.png"),
        card_back: asset_server.load("generated/ui/card_back.png"),
        cards,
        portraits,
    };
    let board_img = art.board.clone();
    commands.insert_resource(fonts);
    commands.insert_resource(art);
    commands.insert_resource(Sfx::load(&asset_server));
    ui.sync_visuals_to_game();
    ui.clear_fx = false;

    // Persistent shell: board image, rebuilt screen layer and persistent FX layer.
    commands
        .spawn((
            UiRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(3, 5, 9)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(1600.0),
                    height: Val::Px(1000.0),
                    position_type: PositionType::Relative,
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgb_u8(6, 10, 18)),
            ))
            .with_children(|board| {
                board.spawn((
                    BoardTint,
                    ImageNode {
                        image: board_img,
                        color: Color::WHITE,
                        image_mode: NodeImageMode::Stretch,
                        ..default()
                    },
                    abs(0.0, 0.0, 1600.0, 1000.0),
                    Pickable::IGNORE,
                ));
                board.spawn((
                    RebuildLayer,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Px(1600.0),
                        height: Val::Px(1000.0),
                        ..default()
                    },
                ));
                board.spawn((
                    presentation::FxLayer,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Px(1600.0),
                        height: Val::Px(1000.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            });
        });
}

pub fn update_ui_scale(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut scale: ResMut<UiScale>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let sx = window.width() / 1600.0;
    let sy = window.height() / 1000.0;
    let target = sx.min(sy).clamp(0.2, 6.0);
    if (scale.0 - target).abs() > 0.002 {
        scale.0 = target;
    }
}

pub fn hover_buttons(
    mut q: Query<(&Hovered, &HoverStyle, &mut BackgroundColor, &mut BorderColor), With<Button>>,
) {
    for (hovered, style, mut bg, mut border) in &mut q {
        let active = hovered.get();
        bg.0 = if active { style.hover_bg } else { style.normal_bg };
        border.set_all(if active { style.hover_border } else { style.normal_border });
    }
}

fn target_kind_for_card(card: Card) -> Option<TargetKind> {
    match card.rank {
        Rank::Two => Some(TargetKind::Compare2),
        Rank::Jack => Some(TargetKind::Jack),
        Rank::Queen if !card.is_pata_q() => Some(TargetKind::Queen),
        Rank::King => Some(TargetKind::King),
        Rank::Ace => Some(TargetKind::Fireball),
        _ => None,
    }
}

/// What targets are currently selectable from the human's selections?
#[derive(Clone, Default)]
pub struct TargetView {
    pub candidates: Vec<usize>,
    pub chosen: Vec<usize>,
    pub need: usize,
}

pub fn compute_target_view(ui: &UiState) -> TargetView {
    if ui.is_presenting() {
        return TargetView::default();
    }
    let game = ui.view();
    if game.phase == Phase::GameOver
        || game.awaiting.is_some()
        || ui.overlay.is_some()
        || game.current != HUMAN
        || game.phase != Phase::HumanTurn
    {
        return TargetView::default();
    }
    if let Some(plan) = &ui.plan {
        let candidates: Vec<usize> = game
            .valid_targets(HUMAN, plan.kind)
            .into_iter()
            .filter(|p| !plan.chosen.contains(p))
            .collect();
        return TargetView {
            candidates,
            chosen: plan.chosen.clone(),
            need: plan.need,
        };
    }
    if let Some(idx) = ui.selected_card {
        if let Some(card) = ui.game.players[HUMAN].hand.get(idx).copied() {
            if let Some(kind) = target_kind_for_card(card) {
                return TargetView {
                    candidates: game.valid_targets(HUMAN, kind),
                    chosen: Vec::new(),
                    need: 1,
                };
            }
        }
    }
    TargetView::default()
}

fn after_engine(ui: &mut UiState) {
    ui.selected_card = None;
    ui.plan = None;
    ui.bottom_selected.clear();
    ui.overlay = None;
    ui.ai_pending_serial = None;
    ui.dirty = true;
}

fn open_guess_for_target(ui: &mut UiState, source: PlaySource, target: usize) {
    ui.overlay = Some(Overlay::Guess {
        mode: GuessMode::Own { source, target },
    });
    ui.dirty = true;
}

fn execute_plan(ui: &mut UiState, plan: TargetPlan) {
    match plan.source {
        PlaySource::BlackPair { indices, spell } => {
            ui.game
                .play_black_pair(HUMAN, indices, spell, &plan.chosen);
            after_engine(ui);
        }
        PlaySource::JokerCopy { idx, copy } => {
            if copy == CopySpell::Jack {
                if let Some(&target) = plan.chosen.first() {
                    open_guess_for_target(ui, PlaySource::JokerCopy { idx, copy }, target);
                }
            } else if let Some(&target) = plan.chosen.first() {
                ui.game
                    .play_joker_copy(HUMAN, idx, copy, Some(target), None);
                after_engine(ui);
            }
        }
        PlaySource::Card(_) => {}
    }
}

fn selected_target_click(ui: &mut UiState, idx: usize, target: usize) {
    let Some(card) = ui.game.players[HUMAN].hand.get(idx).copied() else {
        return;
    };
    match card.rank {
        Rank::Two => {
            ui.game.play_two(HUMAN, idx, target);
            after_engine(ui);
        }
        Rank::Jack => {
            open_guess_for_target(ui, PlaySource::Card(idx), target);
        }
        Rank::Queen if !card.is_pata_q() => {
            ui.game.play_queen(HUMAN, idx, target);
            after_engine(ui);
        }
        Rank::King => {
            ui.game.play_king(HUMAN, idx, target);
            after_engine(ui);
        }
        Rank::Ace => {
            ui.game.play_ace(HUMAN, idx, target);
            after_engine(ui);
        }
        _ => {}
    }
}

fn action_allowed_while_presenting(action: &Action) -> bool {
    matches!(
        action,
        Action::OpenGameMenu
            | Action::Resume
            | Action::OpenRules { .. }
            | Action::RulesNav(_)
            | Action::CloseRules
            | Action::OpenLog
            | Action::OpenDiscard
            | Action::LogNewer
            | Action::LogOlder
            | Action::DiscardNewer
            | Action::DiscardOlder
            | Action::CloseOverlay
            | Action::ToggleSound
            | Action::Restart
            | Action::MainMenu
            | Action::Quit
    )
}

/// Public entry point for every UI action. Wraps the pure state transition
/// with log capture so the presentation layer can turn engine changes into
/// pop-ups, sounds and animations.
pub(crate) fn dispatch_action(ui: &mut UiState, action: Action) {
    if ui.is_presenting() && !action_allowed_while_presenting(&action) {
        ui.pending_sounds.push((SfxCue::Deny, 0.0));
        return;
    }
    match &action {
        Action::StartGame | Action::Restart => {
            dispatch_inner(ui, action);
            presentation::start_game_show(ui);
            return;
        }
        Action::NextRound => {
            let before_round = ui.match_state.round_number;
            dispatch_inner(ui, action);
            if ui.match_state.round_number != before_round && ui.screen == Screen::Game {
                presentation::start_game_show(ui);
            }
            return;
        }
        Action::MainMenu => {
            dispatch_inner(ui, action);
            ui.shown_game = None;
            ui.presentation.clear();
            ui.pending_fx.clear();
            ui.pending_sounds.clear();
            ui.ai_pending_serial = None;
            ui.clear_fx = true;
            ui.pending_sounds.push((SfxCue::Click, 0.0));
            return;
        }
        _ => {}
    }

    let before = ui.game.clone();
    let start_log = before.log.len();
    ui.game.begin_log_capture();
    dispatch_inner(ui, action.clone());
    let snaps = ui.game.take_log_capture();
    // If that action finished the round, bank the round win and see whether
    // the match has been decided.
    ui.record_round_if_needed();

    if matches!(action, Action::ToggleSound) {
        if ui.sound_on {
            ui.pending_sounds.push((SfxCue::Click, 0.0));
        }
        return;
    }

    let new_logs: Vec<LogEntry> = if ui.game.log.len() > start_log {
        ui.game.log[start_log..].to_vec()
    } else {
        Vec::new()
    };
    if !new_logs.is_empty() {
        let beats = presentation::build_beats(&before, &new_logs, &snaps);
        presentation::apply_human_beats(ui, &beats);
    } else {
        let cue = match action {
            Action::OpenRules { .. }
            | Action::RulesNav(_)
            | Action::CloseRules
            | Action::OpenLog
            | Action::OpenDiscard
            | Action::LogNewer
            | Action::LogOlder
            | Action::DiscardNewer
            | Action::DiscardOlder => SfxCue::Page,
            Action::Guess(_) => SfxCue::Guess,
            Action::ChooseJokerCopy(_) | Action::OpenJokerChooser(_) => SfxCue::Joker,
            Action::ChooseBlackSpell(_) | Action::ChooseRedSpell(_) => SfxCue::Spell,
            _ => SfxCue::Click,
        };
        ui.pending_sounds.push((cue, 0.0));
    }
}

fn dispatch_inner(ui: &mut UiState, action: Action) {
    match action {
        Action::StartGame | Action::Restart => {
            ui.start_new_game();
        }
        Action::NextRound => {
            if ui.game.phase == Phase::GameOver && !ui.match_state.decided {
                ui.start_next_round();
            }
        }
        Action::MainMenu => {
            ui.screen = Screen::Menu;
            ui.overlay = None;
            ui.clear_selection();
            ui.bottom_selected.clear();
            ui.ai_pending_serial = None;
            ui.dirty = true;
        }
        Action::Quit => {
            // Quit is handled by the button system, which owns an EventWriter.
        }
        Action::OpenRules { from } => {
            ui.overlay = Some(Overlay::Rules { page: 0, from });
            ui.dirty = true;
        }
        Action::RulesNav(delta) => {
            if let Some(Overlay::Rules { page, from }) = ui.overlay.clone() {
                let p = (page as i32 + delta)
                    .clamp(0, crate::rules::RULES.len() as i32 - 1) as usize;
                ui.overlay = Some(Overlay::Rules { page: p, from });
                ui.dirty = true;
            }
        }
        Action::CloseRules => {
            if let Some(Overlay::Rules { from, .. }) = ui.overlay.clone() {
                ui.overlay = match from {
                    RulesFrom::GameMenu => Some(Overlay::GameMenu),
                    _ => None,
                };
                ui.dirty = true;
            }
        }
        Action::OpenGameMenu => {
            if ui.screen == Screen::Game && ui.overlay.is_none() {
                ui.overlay = Some(Overlay::GameMenu);
                ui.dirty = true;
            }
        }
        Action::Resume => {
            if matches!(&ui.overlay, Some(Overlay::GameMenu)) {
                ui.overlay = None;
                ui.dirty = true;
            }
        }
        Action::ToggleSound => {
            ui.sound_on = !ui.sound_on;
            ui.dirty = true;
        }
        Action::OpenLog => {
            if ui.screen == Screen::Game {
                ui.overlay = Some(Overlay::Log { page: 0 });
                ui.dirty = true;
            }
        }
        Action::OpenDiscard => {
            if ui.screen == Screen::Game && ui.overlay.is_none() {
                ui.overlay = Some(Overlay::DiscardPile { page: 0 });
                ui.dirty = true;
            }
        }
        Action::DiscardNewer => {
            if let Some(Overlay::DiscardPile { page }) = ui.overlay.clone() {
                ui.overlay = Some(Overlay::DiscardPile {
                    page: page.saturating_sub(1),
                });
                ui.dirty = true;
            }
        }
        Action::DiscardOlder => {
            if let Some(Overlay::DiscardPile { page }) = ui.overlay.clone() {
                let total = ui.view().discard.len();
                let per = overlays::DISCARD_PER_PAGE;
                let max_page = (total.saturating_sub(1)) / per;
                let next = (page + 1).min(max_page);
                ui.overlay = Some(Overlay::DiscardPile { page: next });
                ui.dirty = true;
            }
        }
        Action::CloseOverlay => {
            ui.overlay = None;
            ui.dirty = true;
        }
        Action::LogNewer => {
            if let Some(Overlay::Log { page }) = ui.overlay.clone() {
                ui.overlay = Some(Overlay::Log {
                    page: page.saturating_sub(1),
                });
                ui.dirty = true;
            }
        }
        Action::LogOlder => {
            if let Some(Overlay::Log { page }) = ui.overlay.clone() {
                let total = ui.game.log.len();
                let max_page = (total.saturating_sub(1)) / overlays::LOG_PER_PAGE;
                let next = (page + 1).min(max_page);
                ui.overlay = Some(Overlay::Log { page: next });
                ui.dirty = true;
            }
        }
        Action::HandCard(idx) => {
            if let Some(Await::Bottom { count }) = ui.game.awaiting.clone() {
                if let Some(pos) = ui.bottom_selected.iter().position(|&i| i == idx) {
                    ui.bottom_selected.remove(pos);
                } else if ui.bottom_selected.len() < count {
                    ui.bottom_selected.push(idx);
                }
                ui.dirty = true;
                return;
            }
            if ui.screen != Screen::Game
                || ui.overlay.is_some()
                || ui.plan.is_some()
                || ui.game.awaiting.is_some()
                || ui.game.phase != Phase::HumanTurn
                || ui.game.current != HUMAN
            {
                return;
            }
            if ui.selected_card == Some(idx) {
                ui.selected_card = None;
                ui.dirty = true;
                return;
            }
            if idx < ui.game.players[HUMAN].hand.len() && ui.game.card_action_available(HUMAN, idx) {
                ui.selected_card = Some(idx);
                ui.dirty = true;
            }
        }
        Action::CancelSelection => {
            if matches!(&ui.game.awaiting, Some(Await::Bottom { .. })) {
                ui.bottom_selected.clear();
            } else {
                ui.clear_selection();
            }
            ui.dirty = true;
        }
        Action::PlayPlain(idx) => {
            if ui.selected_card == Some(idx)
                && ui.game.phase == Phase::HumanTurn
                && ui.game.current == HUMAN
                && ui.game.awaiting.is_none()
                && idx < ui.game.players[HUMAN].hand.len()
            {
                let card = ui.game.players[HUMAN].hand[idx];
                // Only plain-play cards go through this path.
                let plain = card.is_low_magic()
                    || matches!(card.rank, Rank::Eight | Rank::Nine);
                if plain && ui.game.card_playable_basic(HUMAN, idx) {
                    ui.game.play_plain(HUMAN, idx);
                    after_engine(ui);
                }
            }
        }
        Action::PlayTen(idx) => {
            if ui.selected_card == Some(idx)
                && ui.game.phase == Phase::HumanTurn
                && ui.game.current == HUMAN
                && ui.game.awaiting.is_none()
                && ui.game.players[HUMAN]
                    .hand
                    .get(idx)
                    .map(|c| c.rank == Rank::Ten)
                    .unwrap_or(false)
                && ui.game.card_playable_basic(HUMAN, idx)
            {
                ui.game.play_ten(HUMAN, idx);
                after_engine(ui);
            }
        }
        Action::OpenPairChooser => {
            if ui.game.phase == Phase::HumanTurn && ui.overlay.is_none() {
                if let Some(info) = ui.game.pair_info(HUMAN) {
                    ui.overlay = Some(match info.color {
                        PairColor::Black => Overlay::BlackSpells {
                            indices: info.indices,
                        },
                        PairColor::Red => Overlay::RedSpells {
                            indices: info.indices,
                        },
                    });
                    ui.dirty = true;
                }
            }
        }
        Action::OpenJokerChooser(idx) => {
            if ui.selected_card == Some(idx)
                && ui.game.phase == Phase::HumanTurn
                && ui.game.joker_can_copy_spell(HUMAN, idx)
            {
                ui.overlay = Some(Overlay::JokerSpells { idx });
                ui.dirty = true;
            }
        }
        Action::TargetPlayer(pid) => {
            if ui.screen != Screen::Game
                || ui.overlay.is_some()
                || ui.game.awaiting.is_some()
                || ui.game.phase != Phase::HumanTurn
                || ui.game.current != HUMAN
            {
                return;
            }
            if let Some(mut plan) = ui.plan.clone() {
                if let Some(pos) = plan.chosen.iter().position(|&p| p == pid) {
                    plan.chosen.remove(pos);
                    ui.plan = Some(plan);
                    ui.dirty = true;
                    return;
                }
                if !ui.game.valid_targets(HUMAN, plan.kind).contains(&pid) {
                    return;
                }
                if let PlaySource::JokerCopy {
                    copy: CopySpell::Jack,
                    ..
                } = &plan.source
                {
                    if plan.chosen.is_empty() {
                        // Plan stays alive so that cancelling the guess modal
                        // returns to target selection.
                        open_guess_for_target(ui, plan.source.clone(), pid);
                    }
                    return;
                }
                plan.chosen.push(pid);
                if plan.chosen.len() >= plan.need {
                    ui.plan = None;
                    execute_plan(ui, plan);
                } else {
                    ui.plan = Some(plan);
                    ui.dirty = true;
                }
            } else if let Some(idx) = ui.selected_card {
                if let Some(card) = ui.game.players[HUMAN].hand.get(idx).copied() {
                    if let Some(kind) = target_kind_for_card(card) {
                        if ui.game.valid_targets(HUMAN, kind).contains(&pid) {
                            selected_target_click(ui, idx, pid);
                        }
                    }
                }
            }
        }
        Action::ChooseBlackSpell(spell) => {
            if let Some(Overlay::BlackSpells { indices }) = ui.overlay.clone() {
                if ui.game.black_spell_targets_available(HUMAN, spell) {
                    ui.overlay = None;
                    ui.plan = Some(TargetPlan {
                        source: PlaySource::BlackPair { indices, spell },
                        kind: TargetKind::BlackMagic,
                        need: spell.target_count(),
                        chosen: Vec::new(),
                    });
                    ui.selected_card = None;
                    ui.dirty = true;
                }
            }
        }
        Action::ChooseRedSpell(spell) => {
            if let Some(Overlay::RedSpells { indices }) = ui.overlay.clone() {
                if ui.game.red_spell_available(HUMAN, spell) {
                    ui.overlay = None;
                    ui.game.play_red_pair(HUMAN, indices, spell);
                    after_engine(ui);
                }
            }
        }
        Action::ChooseJokerCopy(copy) => {
            if let Some(Overlay::JokerSpells { idx }) = ui.overlay.clone() {
                if !ui.game.joker_can_copy_spell(HUMAN, idx) {
                    return;
                }
                ui.overlay = None;
                match copy.target_kind() {
                    None => {
                        ui.game.play_joker_copy(HUMAN, idx, copy, None, None);
                        after_engine(ui);
                    }
                    Some(kind) => {
                        if !ui.game.valid_targets(HUMAN, kind).is_empty() {
                            ui.plan = Some(TargetPlan {
                                source: PlaySource::JokerCopy { idx, copy },
                                kind,
                                need: 1,
                                chosen: Vec::new(),
                            });
                            ui.selected_card = None;
                            ui.dirty = true;
                        }
                    }
                }
            }
        }
        Action::Guess(guess) => {
            if let Some(Overlay::Guess { mode }) = ui.overlay.clone() {
                ui.overlay = None;
                match mode {
                    GuessMode::Own { source, target } => match source {
                        PlaySource::Card(idx) => {
                            ui.game.play_jack(HUMAN, idx, target, guess);
                            after_engine(ui);
                        }
                        PlaySource::JokerCopy { idx, .. } => {
                            ui.game.play_joker_copy(
                                HUMAN,
                                idx,
                                CopySpell::Jack,
                                Some(target),
                                Some(guess),
                            );
                            after_engine(ui);
                        }
                        PlaySource::BlackPair { .. } => {}
                    },
                    GuessMode::Revenge { .. } => {
                        ui.game.submit_revenge_guess(Some(guess));
                        after_engine(ui);
                    }
                }
            } else if matches!(&ui.game.awaiting, Some(Await::RevengeGuess { .. })) {
                // The Revenge guess modal is driven directly by the engine's
                // awaiting state, not by a UI overlay.
                ui.game.submit_revenge_guess(Some(guess));
                after_engine(ui);
            }
        }
        Action::CancelGuess => {
            if matches!(
                &ui.overlay,
                Some(Overlay::Guess {
                    mode: GuessMode::Own { .. }
                })
            ) {
                ui.overlay = None;
                ui.dirty = true;
            }
        }
        Action::SkipRevenge => {
            if matches!(&ui.game.awaiting, Some(Await::RevengeGuess { .. })) {
                ui.game.submit_revenge_guess(None);
                after_engine(ui);
            } else if matches!(
                &ui.overlay,
                Some(Overlay::Guess {
                    mode: GuessMode::Revenge { .. }
                })
            ) {
                ui.overlay = None;
                ui.game.submit_revenge_guess(None);
                after_engine(ui);
            }
        }
        Action::AckReveal => {
            if matches!(&ui.game.awaiting, Some(Await::Reveal { .. })) {
                ui.game.ack_reveal();
                after_engine(ui);
            }
        }
        Action::ConfirmBottom => {
            if let Some(Await::Bottom { count }) = ui.game.awaiting.clone() {
                let mut picks = ui.bottom_selected.clone();
                picks.sort_unstable();
                picks.dedup();
                if picks.len() == count {
                    ui.bottom_selected.clear();
                    ui.game.submit_bottom(&picks);
                    after_engine(ui);
                }
            }
        }
        Action::OpenConfirmPataQ(idx) => {
            if ui.game.phase == Phase::HumanTurn && ui.selected_card == Some(idx) {
                ui.overlay = Some(Overlay::ConfirmPataQ { idx });
                ui.dirty = true;
            }
        }
        Action::ConfirmPataQ(idx) => {
            ui.overlay = None;
            if ui.game.phase == Phase::HumanTurn
                && ui.game.players[HUMAN]
                    .hand
                    .get(idx)
                    .map(|c| c.is_pata_q())
                    .unwrap_or(false)
            {
                ui.game.play_pata_q(HUMAN, idx);
                after_engine(ui);
            }
        }
        Action::PassTurn => {
            if ui.game.phase == Phase::HumanTurn
                && ui.game.current == HUMAN
                && ui.game.awaiting.is_none()
                && ui.game.can_pass(HUMAN)
            {
                ui.game.pass_turn(HUMAN);
                after_engine(ui);
            }
        }
    }
}

pub fn on_button_activate(
    activate: On<Activate>,
    buttons: Query<&ActionButton>,
    mut ui: ResMut<UiState>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    let action = button.0.clone();
    if matches!(action, Action::Quit) {
        exit.write(AppExit::Success);
    } else {
        dispatch_action(&mut ui, action);
    }
}

pub fn handle_escape(keys: Res<ButtonInput<KeyCode>>, mut ui: ResMut<UiState>) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    if ui.screen != Screen::Game {
        if matches!(&ui.overlay, Some(Overlay::Rules { .. })) {
            ui.overlay = None;
            ui.dirty = true;
        }
        return;
    }
    match ui.overlay.clone() {
        Some(Overlay::Rules { from, .. }) => {
            ui.overlay = if from == RulesFrom::GameMenu {
                Some(Overlay::GameMenu)
            } else {
                None
            };
            ui.pending_sounds.push((SfxCue::Page, 0.0));
            ui.dirty = true;
        }
        Some(Overlay::GameMenu) | Some(Overlay::Log { .. }) | Some(Overlay::DiscardPile { .. }) => {
            ui.overlay = None;
            ui.pending_sounds.push((SfxCue::Page, 0.0));
            ui.dirty = true;
        }
        Some(Overlay::BlackSpells { .. })
        | Some(Overlay::RedSpells { .. })
        | Some(Overlay::JokerSpells { .. })
        | Some(Overlay::ConfirmPataQ { .. })
        | Some(Overlay::Guess {
            mode: GuessMode::Own { .. },
        }) => {
            ui.overlay = None;
            ui.dirty = true;
        }
        Some(Overlay::Guess {
            mode: GuessMode::Revenge { .. },
        }) => {}
        None => {
            if ui.plan.is_some() || ui.selected_card.is_some() {
                ui.clear_selection();
                ui.dirty = true;
            } else if (ui.game.awaiting.is_none() || ui.is_presenting())
                && ui.game.phase != Phase::GameOver
            {
                ui.overlay = Some(Overlay::GameMenu);
                ui.pending_sounds.push((SfxCue::Page, 0.0));
                ui.dirty = true;
            }
        }
    }
}

pub fn ai_timer_system(time: Res<Time>, mut ui: ResMut<UiState>) {
    if ui.screen != Screen::Game || ui.is_presenting() {
        return;
    }
    if ui.overlay.is_some() {
        return; // paused
    }
    // Let the pop-ups and sounds of the human's action finish before the next
    // rival starts scheming, so two sequences never talk over each other.
    if ui.ai_wait_fx > 0.0 {
        ui.ai_wait_fx -= time.delta_secs();
        return;
    }
    if ui.game.phase != Phase::AiTurn || ui.game.current == HUMAN {
        ui.ai_pending_serial = None;
        return;
    }
    if ui.ai_pending_serial != Some(ui.game.turn_serial) {
        ui.ai_pending_serial = Some(ui.game.turn_serial);
        let pid = ui.game.current;
        // Distinct thinking times give each rival a little personality.
        ui.ai_timer = match pid {
            1 => 2.20, // Morvan: bold, quick to act
            2 => 2.60, // Selene: patient
            _ => 2.00, // Azrael: unpredictable
        };
        presentation::announce_ai_turn(&mut ui, pid);
    }
    ui.ai_timer -= time.delta_secs();
    if ui.ai_timer <= 0.0 {
        ui.ai_pending_serial = None;
        let before = ui.game.clone();
        let start_log = before.log.len();
        ui.game.begin_log_capture();
        ui.game.ai_take_turn();
        let snaps = ui.game.take_log_capture();
        ui.record_round_if_needed();
        let logs: Vec<LogEntry> = if ui.game.log.len() > start_log {
            ui.game.log[start_log..].to_vec()
        } else {
            Vec::new()
        };
        ui.selected_card = None;
        ui.plan = None;
        ui.bottom_selected.clear();
        presentation::begin_ai_presentation(&mut ui, before, &logs, &snaps);
    }
}

pub fn animate_thinking(time: Res<Time>, mut q: Query<(&mut ThinkingDots, &mut Text)>) {
    for (mut dots, mut text) in &mut q {
        dots.timer -= time.delta_secs();
        if dots.timer <= 0.0 {
            dots.timer = 0.32;
            dots.dots = (dots.dots + 1) % 4;
            **text = format!("{}{}", dots.base, ".".repeat(dots.dots));
        }
    }
}

// ---------------------------------------------------------------------------
// Root rebuild
// ---------------------------------------------------------------------------
pub fn rebuild_ui(
    mut commands: Commands,
    layers: Query<Entity, With<RebuildLayer>>,
    mut tints: Query<&mut ImageNode, With<BoardTint>>,
    fonts: Option<Res<Fonts>>,
    art: Option<Res<Art>>,
    mut ui: ResMut<UiState>,
) {
    if !ui.dirty {
        return;
    }
    let Ok(layer) = layers.single() else {
        return;
    };
    let (Some(fonts), Some(art)) = (fonts, art) else {
        return;
    };
    ui.dirty = false;

    let ui_ref: &UiState = &ui;
    let fonts_ref: &Fonts = &fonts;
    let art_ref: &Art = &art;
    let screen = ui_ref.screen;

    // Tint the background board down on the main menu.
    let tint = match screen {
        Screen::Game => Color::WHITE,
        Screen::Menu => Color::srgba(0.42, 0.46, 0.56, 1.0),
    };
    for mut img in &mut tints {
        img.color = tint;
    }

    commands.entity(layer).despawn_children();
    commands.entity(layer).with_children(|board| {
        match screen {
            Screen::Menu => {
                spawn_menu(board, fonts_ref, art_ref, ui_ref);
            }
            Screen::Game => {
                spawn_game(board, fonts_ref, art_ref, ui_ref);
            }
        }
        overlays::spawn_overlays(board, fonts_ref, art_ref, ui_ref);
    });
}

// ---------------------------------------------------------------------------
// MAIN MENU
// ---------------------------------------------------------------------------
fn spawn_menu(p: &mut ChildSpawnerCommands, f: &Fonts, art: &Art, _ui: &UiState) {
    // Dark veil for contrast.
    p.spawn((
        abs(0.0, 0.0, 1600.0, 1000.0),
        BackgroundColor(Color::srgba_u8(3, 6, 12, 148)),
    ));

    // Warm halo behind the title.
    p.spawn((
        Node {
            border_radius: BorderRadius::all(Val::Px(140.0)),
            ..abs(280.0, 48.0, 1040.0, 260.0)
        },
        BackgroundColor(Color::srgba_u8(10, 14, 24, 120)),
    ));

    // Title block: a shadow copy sits just behind the bright gold wordmark.
    p.spawn(Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(66.0),
        width: Val::Px(1600.0),
        height: Val::Px(158.0),
        ..default()
    })
    .with_children(|t| {
        t.spawn((
            Text::new("VELEHO 2.0"),
            TextFont {
                font: f.title_black.clone().into(),
                font_size: FontSize::Px(120.0),
                ..default()
            },
            TextColor(Color::srgba_u8(0, 0, 0, 170)),
            TextLayout::justify(Justify::Center),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(5.0),
                top: Val::Px(8.0),
                width: Val::Px(1600.0),
                flex_shrink: 0.0,
                ..default()
            },
        ));
        t.spawn((
            Text::new("VELEHO 2.0"),
            TextFont {
                font: f.title_black.clone().into(),
                font_size: FontSize::Px(120.0),
                ..default()
            },
            TextColor(GOLD_BRIGHT),
            TextLayout::justify(Justify::Center),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(1600.0),
                flex_shrink: 0.0,
                ..default()
            },
        ));
    });

    p.spawn(Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(218.0),
        width: Val::Px(1600.0),
        height: Val::Px(42.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|s| {
        label(
            s,
            "A GAME OF ARCANE CARDS  ·  FIREBALLS  ·  SHIFTING FORTUNE",
            &f.heading_bold,
            19.0,
            Color::srgba_u8(236, 214, 166, 235),
        );
    });

    // Showcase the four iconic pieces of the ritual.
    let showcase = [
        (10usize, "THE JACKS", "Guess a hidden hand"),
        (0usize, "THE ACES", "Unleash a Fireball"),
        (52usize, "THE JOKERS", "Master Veleho"),
        (11usize, "PATA Q", "Highest — and deadliest"),
    ];
    p.spawn(Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(292.0),
        width: Val::Px(1600.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::FlexStart,
        column_gap: Val::Px(26.0),
        ..default()
    })
    .with_children(|cards| {
        for (id, cap, sub) in showcase {
            cards
                .spawn(Node {
                    width: Val::Px(182.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn((
                        Node {
                            width: Val::Px(168.0),
                            height: Val::Px(235.0),
                            border: UiRect::all(Val::Px(2.0)),
                            
                            overflow: Overflow::clip(),
                            border_radius: BorderRadius::all(Val::Px(14.0)),
                            ..default()
                        },
                        BorderColor::all(Color::srgba_u8(247, 218, 148, 220)),
                        BackgroundColor(Color::srgba_u8(8, 12, 20, 200)),
                        ImageNode {
                            image: art.cards[id].clone(),
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                    ));
                    label(col, cap, &f.heading_bold, 16.0, GOLD_BRIGHT);
                    label_w(col, sub, &f.body_italic, 16.5, MUTED, 182.0, Justify::Center);
                });
        }
    });

    // Main buttons.
    p.spawn(Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(650.0),
        width: Val::Px(1600.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        column_gap: Val::Px(18.0),
        ..default()
    })
    .with_children(|row| {
        text_button(
            row,
            Action::StartGame,
            &ButtonLook::primary(),
            Node {
                width: Val::Px(400.0),
                height: Val::Px(68.0),
                ..default()
            },
            "BEGIN THE RITUAL",
            &f.heading_black,
            23.0,
        );
        text_button(
            row,
            Action::OpenRules {
                from: RulesFrom::MainMenu,
            },
            &ButtonLook::secondary(),
            Node {
                width: Val::Px(252.0),
                height: Val::Px(68.0),
                ..default()
            },
            "RULES OF PLAY",
            &f.heading_bold,
            19.0,
        );
        text_button(
            row,
            Action::Quit,
            &ButtonLook::ghost(),
            Node {
                width: Val::Px(138.0),
                height: Val::Px(68.0),
                ..default()
            },
            "QUIT",
            &f.heading_bold,
            17.0,
        );
    });

    p.spawn(Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(730.0),
        width: Val::Px(1600.0),
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|r| {
        label(
            r,
            "SINGLE PLAYER  ·  BEST OF FIVE  ·  YOU + THREE CPU WIZARDS  ·  5 HP EACH",
            &f.heading_bold,
            14.5,
            Color::srgba_u8(210, 192, 156, 225),
        );
    });

    p.spawn(Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(842.0),
        width: Val::Px(1600.0),
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|r| {
        label_w(
            r,
            "Best-of-five duels. Fireballs cost HP. First to three round wins takes the match.",
            &f.body_italic,
            20.0,
            Color::srgba_u8(240, 226, 196, 235),
            1050.0,
            Justify::Center,
        );
    });
}

// ---------------------------------------------------------------------------
// GAME SCREEN
// ---------------------------------------------------------------------------
fn spawn_top_pill(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    action: Action,
    left: f32,
    top: f32,
    width: f32,
    text: &str,
) {
    text_button(
        p,
        action,
        &ButtonLook::secondary(),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(left),
            top: Val::Px(top),
            width: Val::Px(width),
            height: Val::Px(38.0),
            ..default()
        },
        text,
        &f.heading_bold,
        12.5,
    );
}

fn spawn_game(p: &mut ChildSpawnerCommands, f: &Fonts, art: &Art, ui: &UiState) {
    let game = ui.view();

    // Title.
    p.spawn((
        Text::new("VELEHO 2.0"),
        TextFont {
            font: f.title_black.clone().into(),
            font_size: FontSize::Px(55.0),
            ..default()
        },
        TextColor(Color::srgba_u8(20, 9, 3, 70)),
        TextLayout::justify(Justify::Center),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(-3.0),
            top: Val::Px(32.0),
            width: Val::Px(1600.0),
            height: Val::Px(64.0),
            flex_shrink: 0.0,
            ..default()
        },
    ));
    p.spawn((
        Text::new("VELEHO 2.0"),
        TextFont {
            font: f.title_black.clone().into(),
            font_size: FontSize::Px(55.0),
            ..default()
        },
        TextColor(Color::srgb_u8(48, 25, 11)),
        TextLayout::justify(Justify::Center),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(28.0),
            width: Val::Px(1600.0),
            height: Val::Px(64.0),
            flex_shrink: 0.0,
            ..default()
        },
    ));

    // Top navigation pills.
    spawn_top_pill(
        p,
        f,
        Action::OpenRules { from: RulesFrom::Game },
        180.0,
        40.0,
        92.0,
        "RULES",
    );
    spawn_top_pill(p, f, Action::OpenGameMenu, 280.0, 40.0, 88.0, "MENU");
    spawn_top_pill(p, f, Action::OpenLog, 1296.0, 40.0, 128.0, "CHRONICLE");

    // Tracker strip.
    spawn_tracker(p, f, game, &ui.match_state);

    // Opponent panels: Selene presides at the top; Morvan and Azrael flank
    // the arena on the left, opposite the action feed.
    let tv = compute_target_view(ui);
    spawn_opponent_panel(p, f, art, ui, 1, 52.0, 264.0, 332.0, 128.0, &tv);
    spawn_opponent_panel(p, f, art, ui, 2, 636.0, 134.0, 328.0, 124.0, &tv);
    spawn_opponent_panel(p, f, art, ui, 3, 52.0, 492.0, 332.0, 128.0, &tv);

    // Center ritual medallion, piles and ticker.
    spawn_center(p, f, art, ui);

    // Bottom dock.
    spawn_human_panel(p, f, art, ui);
    spawn_hand(p, f, art, ui, &tv);
    spawn_action_panel(p, f, ui, &tv);
}

fn spawn_tracker(p: &mut ChildSpawnerCommands, f: &Fonts, game: &Game, match_state: &MatchState) {
    p.spawn(Node {
        position_type: PositionType::Absolute,
        left: Val::Px(110.0),
        top: Val::Px(93.0),
        width: Val::Px(1380.0),
        height: Val::Px(31.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        column_gap: Val::Px(8.0),
        ..default()
    })
    .with_children(|strip| {
        // Match score pill: round number and round wins for all four wizards.
        let human_best = match_state.round_wins[0] == *match_state.round_wins.iter().max().unwrap_or(&0)
            && match_state.round_wins[0] > 0;
        let score_text = format!(
            "ROUND {}/{}  ·  YOU {}  ·  MORVAN {}  ·  SELENE {}  ·  AZRAEL {}",
            match_state.round_number,
            MAX_ROUNDS,
            match_state.round_wins[0],
            match_state.round_wins[1],
            match_state.round_wins[2],
            match_state.round_wins[3]
        );
        strip
            .spawn((
                Node {
                    height: Val::Px(29.0),
                    padding: UiRect::px(12.0, 12.0, 3.0, 3.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(15.0)),
                    ..default()
                },
                BackgroundColor(if human_best {
                    Color::srgba_u8(160, 116, 42, 74)
                } else {
                    Color::srgba_u8(70, 42, 20, 34)
                }),
                BorderColor::all(if human_best {
                    Color::srgba_u8(122, 80, 28, 185)
                } else {
                    Color::srgba_u8(70, 42, 20, 70)
                }),
            ))
            .with_children(|pill| {
                label(pill, score_text, &f.heading_bold, 11.8, INK);
            });

        let jacks = if game.jacks_recycled {
            "JACKS · RECYCLED".to_string()
        } else {
            format!("JACKS  {}/4", game.jacks_in_discard())
        };
        let aces = format!("ACES  {}/4", game.aces_in_discard());
        let jokers = format!("JOKERS  {}/2", game.jokers_in_discard());
        let pata = format!("PATA Q  ·  {}", game.pata_q_location());
        let items = [
            (jacks, false, false),
            (aces, game.aces_in_discard() == 4, game.aces_in_discard() == 4),
            (jokers, game.jokers_in_discard() == 2, game.jokers_in_discard() == 2),
            (pata, false, game.pata_q_location() == "Discard"),
        ];
        for (text, done, danger) in items {
            let (bg, border, fg) = if danger {
                (
                    Color::srgba_u8(120, 28, 32, 62),
                    Color::srgba_u8(128, 38, 34, 160),
                    Color::srgb_u8(105, 25, 24),
                )
            } else if done {
                (
                    Color::srgba_u8(146, 102, 38, 58),
                    Color::srgba_u8(112, 72, 26, 165),
                    Color::srgb_u8(74, 42, 16),
                )
            } else {
                (
                    Color::srgba_u8(70, 42, 20, 24),
                    Color::srgba_u8(70, 42, 20, 55),
                    INK,
                )
            };
            strip
                .spawn((
                    Node {
                        height: Val::Px(29.0),
                        padding: UiRect::px(10.0, 10.0, 2.0, 2.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        
                        border_radius: BorderRadius::all(Val::Px(15.0)),
                        ..default()
                    },
                    BackgroundColor(bg),
                    BorderColor::all(border),
                ))
                .with_children(|pill| {
                    label(pill, text, &f.heading_bold, 11.8, fg);
                });
        }
    });
}

fn spawn_hp_bar(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    pid: usize,
    display_hp: f32,
    max_hp: i32,
    width: f32,
) {
    let frac = (display_hp / max_hp.max(1) as f32).clamp(0.0, 1.0);
    let shown = display_hp.round().max(0.0) as i32;
    p.spawn(Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(6.0),
        ..default()
    })
    .with_children(|r| {
        r.spawn((
            Node {
                width: Val::Px(width),
                height: Val::Px(9.0),
                overflow: Overflow::clip(),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(255, 255, 255, 16)),
            BorderColor::all(Color::srgba_u8(255, 255, 255, 28)),
        ))
        .with_children(|bar| {
            bar.spawn((
                Node {
                    width: Val::Percent(frac * 100.0),
                    height: Val::Percent(100.0),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    ..default()
                },
                BackgroundColor(hp_color(shown, max_hp)),
                HpFill(pid),
            ));
        });
        let (text, color) = if shown > 0 {
            (
                format!("{}/{} HP", shown, max_hp),
                Color::srgba_u8(236, 224, 200, 235),
            )
        } else {
            ("0 HP".to_string(), CRIMSON)
        };
        r.spawn((
            Text::new(text),
            TextFont {
                font: f.sans_bold.clone().into(),
                font_size: FontSize::Px(readable_size(12.3)),
                ..default()
            },
            TextColor(color),
            TextLayout::default(),
            Node {
                flex_shrink: 0.0,
                ..default()
            },
            HpLabel { pid, max_hp },
        ));
    });
}

#[allow(clippy::too_many_arguments)]
fn spawn_opponent_panel(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    pid: usize,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    tv: &TargetView,
) {
    let game = ui.view();
    let player = &game.players[pid];
    let alive = player.alive;
    let active = game.current == pid && game.phase != Phase::GameOver && alive;
    let candidate = tv.candidates.contains(&pid) && alive;
    let chosen = tv.chosen.contains(&pid);
    let clickable = (candidate || chosen) && !ui.is_presenting() && ui.view().awaiting.is_none();

    let bg = if !alive {
        PANEL_BG_DEAD
    } else if active || candidate || chosen {
        PANEL_BG_ACTIVE
    } else {
        PANEL_BG
    };
    let border = if !alive {
        Color::srgba_u8(112, 96, 80, 150)
    } else if chosen {
        CYAN
    } else if candidate {
        GOLD_BRIGHT
    } else if active {
        GOLD_BRIGHT
    } else {
        Color::srgba_u8(170, 128, 64, 190)
    };
    let bw = if active || candidate || chosen { 2.8 } else { 1.8 };
    let hover_bg = if alive {
        Color::srgba_u8(25, 42, 68, 248)
    } else {
        bg
    };
    let hover_border = if chosen { Color::srgb_u8(200, 245, 255) } else { GOLD_BRIGHT };

    let node = Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        top: Val::Px(top),
        width: Val::Px(width),
        height: Val::Auto,
        min_height: Val::Px(height),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(8.0),
        padding: UiRect::px(9.0, 9.0, 7.0, 7.0),
        border: UiRect::all(Val::Px(bw)),
        border_radius: BorderRadius::all(Val::Px(14.0)),
        ..default()
    };

    let hover_style = HoverStyle {
        normal_bg: bg,
        hover_bg,
        normal_border: border,
        hover_border,
    };

    let mut e = p.spawn((
        node,
        BackgroundColor(bg),
        BorderColor::all(border),
    ));
    if clickable {
        e.insert((
            Button,
            Hovered::default(),
            ActionButton(Action::TargetPlayer(pid)),
            hover_style,
        ));
    }
    e.with_children(|panel| {
        // Optional target ribbon poking above the panel border.
        if candidate || chosen {
            panel
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(-13.0),
                        right: Val::Px(12.0),
                        height: Val::Px(26.0),
                        padding: UiRect::px(9.0, 9.0, 2.0, 2.0),
                        align_items: AlignItems::Center,
                        
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(9.0)),
                        ..default()
                    },
                    BackgroundColor(if chosen {
                        Color::srgba_u8(24, 86, 108, 250)
                    } else {
                        Color::srgba_u8(230, 188, 100, 252)
                    }),
                    BorderColor::all(if chosen { CYAN } else { GOLD_BRIGHT }),
                ))
                .with_children(|r| {
                    let (t, c) = if chosen {
                        ("SELECTED", Color::srgb_u8(228, 250, 255))
                    } else if tv.need > 1 {
                        ("CHOOSE TARGET", Color::srgb_u8(28, 16, 8))
                    } else {
                        ("CHOOSE", Color::srgb_u8(28, 16, 8))
                    };
                    label(r, t, &f.heading_bold, 10.0, c);
                });
        }

        // Portrait.
        let tint = if alive {
            Color::WHITE
        } else {
            Color::srgba(0.38, 0.4, 0.46, 0.9)
        };
        panel.spawn((
            ImageNode {
                image: art.portraits[pid].clone(),
                color: tint,
                image_mode: NodeImageMode::Stretch,
                ..default()
            },
            Node {
                width: Val::Px(74.0),
                height: Val::Px(74.0),
                flex_shrink: 0.0,
                ..default()
            },
        ));

        // Middle column.
        let mid_w = width - 18.0 - 6.0 - 74.0 - 16.0 - 48.0;
        panel
            .spawn(Node {
                width: Val::Px(mid_w),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|mid| {
                // Name row.
                mid.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|nr| {
                    if active && alive {
                        nr.spawn((
                            Node {
                                width: Val::Px(8.0),
                                height: Val::Px(8.0),
                                flex_shrink: 0.0,
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(GOLD_BRIGHT),
                            UiTransform::IDENTITY,
                            crate::presentation::PulseDot {
                                phase: pid as f32 * 1.37,
                            },
                        ));
                    }
                    label(
                        nr,
                        player.name.to_uppercase(),
                        &f.heading_bold,
                        19.5,
                        if !alive {
                            Color::srgba_u8(180, 168, 150, 190)
                        } else if active {
                            GOLD_BRIGHT
                        } else {
                            BONE
                        },
                    );
                });
                label(
                    mid,
                    &player.title,
                    &f.body_italic,
                    14.5,
                    if alive {
                        Color::srgba_u8(190, 170, 136, 225)
                    } else {
                        Color::srgba_u8(140, 130, 116, 170)
                    },
                );
                mid.spawn(Node {
                    margin: UiRect::px(0.0, 0.0, 1.0, 1.0),
                    ..default()
                })
                .with_children(|hp| {
                    spawn_hp_bar(hp, f, pid, ui.hp_display[pid], player.max_hp, 92.0);
                });
                mid.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|chips| {
                    spawn_chips(chips, player, true, &f.sans_bold);
                });
            });

        // Hand card (or the card the human has SEEN there).
        if alive {
            let seen = game.human_notes.get(&pid).copied();
            let (img, border, tint, label_txt) = if let Some(card) = seen {
                (
                    art.cards[card.id as usize].clone(),
                    CYAN,
                    Color::WHITE,
                    Some("SEEN"),
                )
            } else if !player.hand.is_empty() {
                (
                    art.card_back.clone(),
                    Color::srgba_u8(170, 128, 64, 200),
                    Color::WHITE,
                    None,
                )
            } else {
                (art.card_back.clone(), Color::srgba_u8(80, 70, 60, 100), Color::srgba(0.2, 0.2, 0.2, 0.2), None)
            };
            panel
                .spawn((
                    Node {
                        width: Val::Px(48.0),
                        height: Val::Px(67.0),
                        flex_shrink: 0.0,
                        border: UiRect::all(Val::Px(if seen.is_some() { 2.0 } else { 1.2 })),
                        
                        overflow: Overflow::clip(),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BorderColor::all(border),
                    BackgroundColor(Color::srgba_u8(8, 12, 20, 200)),
                ))
                .with_children(|card| {
                    card.spawn((
                        ImageNode {
                            image: img,
                            color: tint,
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                        fill(),
                    ));
                    if let Some(t) = label_txt {
                        card.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(2.0),
                                left: Val::Px(2.0),
                                padding: UiRect::px(4.0, 4.0, 1.0, 1.0),
                                
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba_u8(8, 34, 46, 240)),
                        ))
                        .with_children(|chip| {
                            label(chip, t, &f.sans_bold, 8.8, CYAN);
                        });
                    }
                });
        } else {
            panel
                .spawn((
                    Node {
                        width: Val::Px(48.0),
                        height: Val::Px(67.0),
                        flex_shrink: 0.0,
                        border: UiRect::all(Val::Px(1.0)),
                        
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba_u8(0, 0, 0, 60)),
                    BorderColor::all(Color::srgba_u8(110, 94, 78, 100)),
                ))
                .with_children(|slot| {
                    label(slot, "—", &f.sans_bold, 16.0, MUTED_DIM);
                });
        }
    });
}

fn spawn_center(p: &mut ChildSpawnerCommands, f: &Fonts, art: &Art, ui: &UiState) {
    let game = ui.view();

    // Draw pile stack.
    for (dx, dy, tint) in [
        (5.0, 5.0, Color::srgba(0.42, 0.46, 0.58, 1.0)),
        (2.5, 2.5, Color::srgba(0.68, 0.72, 0.82, 1.0)),
        (0.0, 0.0, Color::WHITE),
    ] {
        p.spawn((
            ImageNode {
                image: art.card_back.clone(),
                color: tint,
                image_mode: NodeImageMode::Stretch,
                ..default()
            },
            abs(521.0 + dx, 389.0 + dy, 112.0, 157.0),
        ));
    }
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(508.0),
            top: Val::Px(554.0),
            width: Val::Px(138.0),
            height: Val::Px(44.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(1.0),
            border: UiRect::all(Val::Px(1.0)),
            
            border_radius: BorderRadius::all(Val::Px(9.0)),
            ..default()
        },
        BackgroundColor(Color::srgba_u8(11, 19, 32, 205)),
        BorderColor::all(Color::srgba_u8(170, 128, 64, 170)),
    ))
    .with_children(|pile| {
        label(pile, "DRAW PILE", &f.heading_bold, 11.5, GOLD);
        label(
            pile,
            format!("{} CARDS", game.deck.len()),
            &f.sans_bold,
            14.5,
            BONE,
        );
    });

    // Discard pile — a clickable button that opens the full discard list.
    let discard_look = HoverStyle {
        normal_bg: Color::NONE,
        hover_bg: Color::srgba_u8(247, 218, 148, 26),
        normal_border: Color::NONE,
        hover_border: Color::srgba_u8(247, 218, 148, 150),
    };
    p.spawn((
        Button,
        Hovered::default(),
        ActionButton(Action::OpenDiscard),
        discard_look,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(946.0),
            top: Val::Px(378.0),
            width: Val::Px(160.0),
            height: Val::Px(230.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(7.0),
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::all(Val::Px(14.0)),
            ..default()
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
    ))
    .with_children(|pile_btn| {
        let top = game.discard.last().copied();
        if let Some(top) = top {
            pile_btn
                .spawn((
                    Node {
                        width: Val::Px(112.0),
                        height: Val::Px(157.0),
                        border: UiRect::all(Val::Px(2.2)),
                        overflow: Overflow::clip(),
                        border_radius: BorderRadius::all(Val::Px(9.0)),
                        ..default()
                    },
                    BorderColor::all(GOLD_BRIGHT),
                    BackgroundColor(Color::srgba_u8(8, 12, 20, 200)),
                ))
                .with_children(|card| {
                    card.spawn((
                        ImageNode {
                            image: art.cards[top.id as usize].clone(),
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                        fill(),
                    ));
                });
        } else {
            pile_btn
                .spawn((
                    Node {
                        width: Val::Px(112.0),
                        height: Val::Px(157.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.25, 0.16, 0.09, 0.28)),
                    BorderColor::all(Color::srgba_u8(90, 58, 30, 110)),
                ))
                .with_children(|empty| {
                    label(empty, "EMPTY", &f.heading_bold, 13.0, Color::srgba_u8(90, 58, 30, 170));
                });
        }
        pile_btn
            .spawn((
                Node {
                    width: Val::Px(138.0),
                    height: Val::Px(46.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    row_gap: Val::Px(0.0),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(9.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(11, 19, 32, 214)),
                BorderColor::all(Color::srgba_u8(170, 128, 64, 185)),
            ))
            .with_children(|pile| {
                label(pile, "DISCARD · VIEW", &f.heading_bold, 9.8, GOLD);
                label(
                    pile,
                    format!("{} CARDS", game.discard.len()),
                    &f.sans_bold,
                    13.0,
                    BONE,
                );
            });
    });

    // Central turn medallion.
    let (kicker, main, sub, main_col, thinking): (String, String, String, Color, Option<String>) =
        match game.phase {
            Phase::GameOver => (
                format!("TURN {}", game.turn_number),
                "ROUND OVER".to_string(),
                "The circle falls silent".to_string(),
                GOLD_BRIGHT,
                None,
            ),
            Phase::Resolving => (
                format!("TURN {}", game.turn_number),
                "RESOLVING".to_string(),
                "Resolve the effect".to_string(),
                CYAN,
                None,
            ),
            Phase::HumanTurn => (
                format!("TURN {}", game.turn_number),
                "YOUR TURN".to_string(),
                "Pick a card to play".to_string(),
                GOLD_BRIGHT,
                None,
            ),
            Phase::AiTurn => {
                let name = game.players[game.current].name.to_uppercase();
                (
                    format!("TURN {}", game.turn_number),
                    format!("{}'S TURN", name),
                    String::new(),
                    BONE,
                    Some("Scheming".to_string()),
                )
            }
        };
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(645.0),
            top: Val::Px(398.0),
            width: Val::Px(310.0),
            height: Val::Px(130.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(3.0),
            border: UiRect::all(Val::Px(2.0)),
            
            padding: UiRect::px(12.0, 12.0, 8.0, 8.0),
            border_radius: BorderRadius::all(Val::Px(60.0)),
            ..default()
        },
        BackgroundColor(Color::srgba_u8(10, 17, 29, 236)),
        BorderColor::all(if game.phase == Phase::HumanTurn {
            GOLD_BRIGHT
        } else {
            GOLD_DIM
        }),
    ))
    .with_children(|med| {
        label(med, kicker, &f.heading_bold, 12.0, GOLD);
        label(med, main, &f.heading_black, 21.5, main_col);
        if let Some(base) = thinking {
            med.spawn((
                Text::new(format!("{base}...")),
                TextFont {
                    font: f.body_italic.clone().into(),
                    font_size: FontSize::Px(readable_size(14.4)),
                    ..default()
                },
                TextColor(Color::srgba_u8(200, 186, 160, 235)),
                TextLayout::justify(Justify::Center),
                ThinkingDots {
                    base,
                    dots: 3,
                    timer: 0.32,
                },
            ));
        } else {
            label_w(
                med,
                sub,
                &f.body_italic,
                15.5,
                Color::srgba_u8(200, 186, 160, 235),
                218.0,
                Justify::Center,
            );
        }
    });

}

pub fn log_kind_color(kind: LogKind) -> Color {
    match kind {
        LogKind::Info => Color::srgba_u8(218, 206, 184, 235),
        LogKind::Spell => Color::srgba_u8(244, 214, 146, 248),
        LogKind::Damage => Color::srgba_u8(255, 156, 108, 245),
        LogKind::Elimination => Color::srgba_u8(255, 120, 106, 250),
        LogKind::Good => Color::srgba_u8(160, 238, 172, 248),
        LogKind::System => Color::srgba_u8(160, 214, 255, 242),
    }
}

fn spawn_human_panel(p: &mut ChildSpawnerCommands, f: &Fonts, art: &Art, ui: &UiState) {
    let game = ui.view();
    let player = &game.players[HUMAN];
    let alive = player.alive;
    let active = game.phase == Phase::HumanTurn && alive;
    let border = if !alive {
        Color::srgba_u8(112, 96, 80, 150)
    } else if active {
        GOLD_BRIGHT
    } else {
        Color::srgba_u8(170, 128, 64, 195)
    };
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(186.0),
            top: Val::Px(722.0),
            width: Val::Px(288.0),
            height: Val::Px(238.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            padding: UiRect::px(11.0, 11.0, 9.0, 8.0),
            border: UiRect::all(Val::Px(if active { 2.6 } else { 1.8 })),
            
            border_radius: BorderRadius::all(Val::Px(14.0)),
            ..default()
        },
        BackgroundColor(if alive { PANEL_BG } else { PANEL_BG_DEAD }),
        BorderColor::all(border),
    ))
    .with_children(|panel| {
        // Top row: portrait + identity + HP.
        panel
            .spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(9.0),
                ..default()
            })
            .with_children(|top| {
                top.spawn((
                    ImageNode {
                        image: art.portraits[0].clone(),
                        color: if alive {
                            Color::WHITE
                        } else {
                            Color::srgba(0.38, 0.4, 0.46, 0.9)
                        },
                        image_mode: NodeImageMode::Stretch,
                        ..default()
                    },
                    Node {
                        width: Val::Px(78.0),
                        height: Val::Px(78.0),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
                top.spawn(Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: Val::Px(2.0),
                    ..default()
                })
                .with_children(|info| {
                    label(
                        info,
                        "YOU",
                        &f.heading_black,
                        25.0,
                        if alive { GOLD_BRIGHT } else { MUTED },
                    );
                    label(info, &player.title, &f.body_italic, 16.0, Color::srgba_u8(196, 176, 142, 228));
                    info.spawn(Node {
                        margin: UiRect::px(0.0, 0.0, 3.0, 0.0),
                        ..default()
                    })
                    .with_children(|hp| {
                        spawn_hp_bar(hp, f, HUMAN, ui.hp_display[HUMAN], player.max_hp, 118.0);
                    });
                });
            });

        // Status chips.
        panel
            .spawn(Node {
                width: Val::Percent(100.0),
                min_height: Val::Px(25.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|chips| {
                if status_chips(player).is_empty() && alive {
                    label(
                        chips,
                        "No active wards",
                        &f.body_italic,
                        15.0,
                        Color::srgba_u8(154, 142, 124, 185),
                    );
                } else {
                    spawn_chips(chips, player, true, &f.sans_bold);
                }
            });

        panel.spawn(Node {
            flex_grow: 1.0,
            ..default()
        });

        // Flavour line / elimination note.
        let note = if alive {
            "The oldest and wisest.".to_string()
        } else {
            truncate_chars(
                &format!(
                    "Out: {}",
                    player
                        .eliminated_reason
                        .clone()
                        .unwrap_or_else(|| "the ritual claimed you".to_string())
                ),
                58,
            )
        };
        label_w(
            panel,
            note,
            &f.body_italic,
            15.0,
            if alive {
                Color::srgba_u8(178, 162, 136, 205)
            } else {
                Color::srgba_u8(220, 132, 118, 225)
            },
            260.0,
            Justify::Center,
        );
        panel
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(1.0),
                    margin: UiRect::px(0.0, 0.0, 3.0, 3.0),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(170, 130, 70, 70)),
            ));
        label(
            panel,
            "FIREBALL -1 HP  ·  SHOT -2 HP",
            &f.heading_bold,
            10.2,
            Color::srgba_u8(170, 142, 92, 205),
        );
    });
}

fn spawn_hand(p: &mut ChildSpawnerCommands, f: &Fonts, art: &Art, ui: &UiState, tv: &TargetView) {
    let game = ui.view();
    let hand = &game.players[HUMAN].hand;
    let bottoming = matches!(game.awaiting, Some(Await::Bottom { .. }));
    let bottom_count = match game.awaiting {
        Some(Await::Bottom { count }) => count,
        _ => 0,
    };
    let human_can_act = game.phase == Phase::HumanTurn
        && game.current == HUMAN
        && ui.overlay.is_none()
        && !ui.is_presenting();
    let forced = game.forced_nine_index(HUMAN);
    let pair = game.pair_info(HUMAN);

    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(486.0),
            top: Val::Px(716.0),
            width: Val::Px(504.0),
            height: Val::Px(246.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::px(10.0, 10.0, 7.0, 6.0),
            row_gap: Val::Px(4.0),
            border: UiRect::all(Val::Px(1.2)),
            
            border_radius: BorderRadius::all(Val::Px(16.0)),
            ..default()
        },
        BackgroundColor(Color::srgba_u8(38, 23, 12, 26)),
        BorderColor::all(Color::srgba_u8(76, 48, 24, 70)),
    ))
    .with_children(|zone| {
        // Header strip.
        zone.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Px(28.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            padding: UiRect::px(4.0, 4.0, 0.0, 0.0),
            ..default()
        })
        .with_children(|head| {
            label(head, "YOUR HAND", &f.heading_bold, 12.6, INK);
            let (hint, col) = if bottoming {
                (
                    format!(
                        "RETURN {} · CHOSEN {}/{}",
                        bottom_count,
                        ui.bottom_selected.len(),
                        bottom_count
                    ),
                    Color::srgb_u8(122, 32, 28),
                )
            } else if forced.is_some() {
                ("FORCED: PLAY THE 9".to_string(), Color::srgb_u8(122, 32, 28))
            } else if let Some(info) = pair {
                match info.color {
                    PairColor::Black => ("BLACK PAIR READY".to_string(), INK),
                    PairColor::Red => ("PROTECTION PAIR READY".to_string(), INK),
                }
            } else if let Some(idx) = ui.selected_card {
                if let Some(c) = hand.get(idx) {
                    (format!("SELECTED · {}", card_title(*c)), INK)
                } else {
                    (String::new(), INK)
                }
            } else if game.phase == Phase::GameOver {
                ("ROUND OVER".to_string(), INK)
            } else {
                ("PICK A CARD".to_string(), Color::srgba_u8(70, 44, 22, 190))
            };
            label(head, hint, &f.heading_bold, 11.0, col);
        });

        // Cards row.
        let card_w = if bottoming || hand.len() > 2 { 132.0 } else { 152.0 };
        let card_h = card_w * 1.4;
        zone.spawn(Node {
            width: Val::Percent(100.0),
            flex_grow: 1.0,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::FlexEnd,
            justify_content: JustifyContent::Center,
            column_gap: Val::Px(if hand.len() > 2 { 12.0 } else { 22.0 }),
            padding: UiRect::px(0.0, 0.0, 0.0, 4.0),
            ..default()
        })
        .with_children(|row| {
            for (idx, card) in hand.iter().copied().enumerate() {
                let selected = ui.selected_card == Some(idx);
                let going_bottom = ui.bottom_selected.contains(&idx);
                let forced_blocks = forced.is_some_and(|f| f != idx);
                let available = bottoming
                    || (human_can_act
                        && ui.plan.is_none()
                        && !forced_blocks
                        && game.card_action_available(HUMAN, idx));
                let can_click = available;
                let lift = if selected && !bottoming { -10.0 } else { 0.0 };
                let border = if going_bottom {
                    Color::srgb_u8(232, 86, 66)
                } else if selected {
                    CYAN
                } else if can_click {
                    Color::srgba_u8(186, 146, 82, 225)
                } else {
                    Color::srgba_u8(96, 78, 58, 130)
                };
                let node = Node {
                    position_type: PositionType::Relative,
                    top: Val::Px(lift),
                    width: Val::Px(card_w),
                    height: Val::Px(card_h),
                    flex_shrink: 0.0,
                    overflow: Overflow::clip(),
                    border_radius: BorderRadius::all(Val::Px(13.0)),
                    ..default()
                };
                let img_col = if can_click {
                    Color::WHITE
                } else {
                    Color::srgba(0.42, 0.42, 0.48, 0.86)
                };
                let border_w = if selected || going_bottom { 3.2 } else { 2.2 };
                if can_click {
                    let look = ButtonLook {
                        bg: Color::srgba_u8(12, 8, 5, 25),
                        hover_bg: Color::srgba_u8(255, 228, 170, 38),
                        border,
                        hover_border: if going_bottom {
                            Color::srgb_u8(255, 176, 150)
                        } else if selected {
                            Color::srgb_u8(215, 248, 255)
                        } else {
                            GOLD_BRIGHT
                        },
                        text: BONE,
                        radius: 13.0,
                        border_w,
                    };
                    let card_handle = art.cards[card.id as usize].clone();
                    let badge: Option<&'static str> = if going_bottom {
                        Some("TO BOTTOM")
                    } else if selected {
                        Some("SELECTED")
                    } else {
                        None
                    };
                    row.spawn((
                        Button,
                        Hovered::default(),
                        ActionButton(Action::HandCard(idx)),
                        BackgroundColor(look.bg),
                        BorderColor::all(look.border),
                        look.hover_style(),
                        node,
                    ))
                    .with_children(|b| {
                        b.spawn((
                            ImageNode {
                                image: card_handle,
                                color: img_col,
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                            fill(),
                        ));
                        if let Some(txt) = badge {
                            let (bg, fg) = if going_bottom {
                                (Color::srgb_u8(166, 42, 34), Color::srgb_u8(255, 238, 224))
                            } else {
                                (Color::srgba_u8(18, 60, 80, 246), CYAN)
                            };
                            b.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    top: Val::Px(6.0),
                                    right: Val::Px(6.0),
                                    padding: UiRect::px(6.0, 6.0, 2.0, 2.0),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(7.0)),
                                    ..default()
                                },
                                BackgroundColor(bg),
                                BorderColor::all(Color::srgba_u8(255, 240, 220, 170)),
                            ))
                            .with_children(|chip| {
                                label(chip, txt, &f.heading_bold, 9.0, fg);
                            });
                        }
                    });
                } else {
                    row.spawn((
                        node,
                        BackgroundColor(Color::srgba_u8(8, 10, 16, 180)),
                        BorderColor::all(border),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            ImageNode {
                                image: art.cards[card.id as usize].clone(),
                                color: img_col,
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                            fill(),
                        ));
                    });
                }
            }
        });

        // Footer hint (bottoming guidance / controls).
        if bottoming {
            let qs_chosen = ui
                .bottom_selected
                .iter()
                .any(|&i| hand.get(i).map(|c| c.is_pata_q()).unwrap_or(false));
            label(
                zone,
                if qs_chosen {
                    "Pata Q is safe on the bottom."
                } else {
                    "Mark cards, then confirm on the right."
                },
                &f.sans_medium,
                11.0,
                if qs_chosen {
                    Color::srgb_u8(160, 232, 255)
                } else {
                    Color::srgba_u8(236, 218, 184, 238)
                },
            );
        } else {
            let _ = tv;
        }
    });
}

fn action_panel_shell(bg: Color, border: Color) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(1000.0),
        top: Val::Px(722.0),
        width: Val::Px(414.0),
        height: Val::Px(238.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(5.0),
        padding: UiRect::px(13.0, 13.0, 10.0, 10.0),
        border: UiRect::all(Val::Px(2.0)),
        border_radius: BorderRadius::all(Val::Px(14.0)),
        overflow: Overflow::clip(),
        ..default()
    }
    .with_bg(bg)
    .with_border(border)
}

trait NodeExt {
    fn with_bg(self, c: Color) -> Self;
    fn with_border(self, c: Color) -> Self;
}
impl NodeExt for Node {
    fn with_bg(self, _c: Color) -> Self {
        self
    }
    fn with_border(self, _c: Color) -> Self {
        self
    }
}

fn panel_shell(p: &mut ChildSpawnerCommands, border: Color, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((
        action_panel_shell(PANEL_BG, border),
        BackgroundColor(PANEL_BG),
        BorderColor::all(border),
    ))
    .with_children(build);
}

fn header_row(p: &mut ChildSpawnerCommands, f: &Fonts, title: &str, title_color: Color, cancel: Option<Action>) {
    p.spawn(Node {
        width: Val::Percent(100.0),
        height: Val::Px(27.0),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    })
    .with_children(|row| {
        label(row, title, &f.heading_bold, 20.0, title_color);
        if let Some(action) = cancel {
            let mut node = Node {
                height: Val::Px(24.0),
                padding: UiRect::px(10.0, 10.0, 2.0, 2.0),
                ..default()
            };
            node.align_items = AlignItems::Center;
            node.justify_content = JustifyContent::Center;
            let look = ButtonLook {
                radius: 11.0,
                border_w: 1.2,
                ..ButtonLook::ghost()
            };
            text_button(row, action, &look, node, "CANCEL", &f.heading_bold, 11.5);
        }
    });
}

fn spawn_action_panel(p: &mut ChildSpawnerCommands, f: &Fonts, ui: &UiState, tv: &TargetView) {
    let game = ui.view();
    let human_border = if game.phase == Phase::HumanTurn {
        GOLD_BRIGHT
    } else {
        GOLD_DIM
    };

    // 0. CPU turn replay: step tracker, latest beat and progress pips.
    if ui.is_presenting() {
        let step = ui.presentation.step.max(1);
        let total = ui.presentation.total.max(step);
        panel_shell(p, GOLD_BRIGHT, |panel| {
            header_row(
                panel,
                f,
                &format!("CPU TURN · STEP {step} OF {total}"),
                GOLD_BRIGHT,
                None,
            );
            let (kicker, line) = if let Some(active) = &ui.presentation.current {
                (active.beat.kicker.clone(), active.beat.text.clone())
            } else {
                (
                    "NEXT STEP".to_string(),
                    "Settling the board before the next beat…".to_string(),
                )
            };
            label(panel, kicker, &f.sans_bold, 11.8, CYAN);
            label_w(
                panel,
                truncate_chars(&line, 112),
                &f.body_semibold,
                15.5,
                BONE,
                386.0,
                Justify::Left,
            );
            // One pip per beat: past = dim gold, current = bright gold, future = dark.
            if total <= 14 {
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(12.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(4.0),
                        ..default()
                    })
                    .with_children(|pips| {
                        for i in 1..=total {
                            let is_current = i == step && ui.presentation.current.is_some();
                            let is_past = i < step || (i == step && !is_current);
                            let (w, bg) = if is_current {
                                (30.0, GOLD_BRIGHT)
                            } else if is_past {
                                (16.0, Color::srgba_u8(170, 132, 70, 220))
                            } else {
                                (16.0, Color::srgba_u8(255, 255, 255, 24))
                            };
                            pips.spawn((
                                Node {
                                    width: Val::Px(w),
                                    height: Val::Px(8.0),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(bg),
                            ));
                        }
                    });
            }
            panel.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            label_w(
                panel,
                "Gold ring = actor · red ring = target · Esc pauses.",
                &f.body_italic,
                13.2,
                Color::srgba_u8(190, 174, 144, 230),
                386.0,
                Justify::Left,
            );
        });
        return;
    }

    // 1. Ten's return selection.
    if let Some(Await::Bottom { count }) = game.awaiting.clone() {
        panel_shell(p, CYAN_DIM, |panel| {
            header_row(panel, f, "TEN'S RETURN", CYAN, None);
            label_w(
                panel,
                format!(
                    "Pick {} card{} for the bottom of the deck.",
                    count,
                    if count == 1 { "" } else { "s" }
                ),
                &f.body_semibold,
                17.0,
                BONE,
                386.0,
                Justify::Left,
            );
            let hand = &game.players[HUMAN].hand;
            let qs = ui
                .bottom_selected
                .iter()
                .filter_map(|&i| hand.get(i))
                .any(|c| c.is_pata_q());
            if qs {
                label_w(
                    panel,
                    "Pata Q is safe on the bottom of the deck.",
                    &f.sans_bold,
                    13.0,
                    CYAN,
                    386.0,
                    Justify::Left,
                );
            }
            panel.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|r| {
                    label(
                        r,
                        format!("CHOSEN {}/{}", ui.bottom_selected.len(), count),
                        &f.heading_bold,
                        13.0,
                        if ui.bottom_selected.len() == count { CYAN } else { MUTED },
                    );
                    let look = ButtonLook {
                        radius: 9.0,
                        border_w: 1.5,
                        ..ButtonLook::ghost()
                    };
                    text_button(
                        r,
                        Action::CancelSelection,
                        &look,
                        Node {
                            height: Val::Px(40.0),
                            padding: UiRect::px(13.0, 13.0, 2.0, 2.0),
                            ..default()
                        },
                        "CLEAR",
                        &f.heading_bold,
                        11.8,
                    );
                    if ui.bottom_selected.len() == count {
                        text_button(
                            r,
                            Action::ConfirmBottom,
                            &ButtonLook {
                                radius: 9.0,
                                ..ButtonLook::primary()
                            },
                            Node {
                                height: Val::Px(42.0),
                                flex_grow: 1.0,
                                padding: UiRect::px(12.0, 12.0, 2.0, 2.0),
                                ..default()
                            },
                            "CONFIRM",
                            &f.heading_black,
                            14.0,
                        );
                    } else {
                        disabled_button(
                            r,
                            Node {
                                height: Val::Px(42.0),
                                flex_grow: 1.0,
                                ..default()
                            },
                            "CONFIRM",
                            &f.heading_bold,
                            13.0,
                        );
                    }
                });
        });
        return;
    }

    // 2. Human's turn.
    if game.phase == Phase::HumanTurn && game.current == HUMAN {
        // Targeting plan in progress (pair spell / Joker copy).
        if let Some(plan) = &ui.plan {
            panel_shell(p, CYAN_DIM, |panel| {
                let (title, subtitle, desc) = match &plan.source {
                    PlaySource::BlackPair { spell, .. } => (
                        spell.name().to_uppercase(),
                        format!("Pick {} targets", spell.target_count()),
                        format!(
                            "{}{}",
                            spell.description(),
                            if matches!(spell, BlackSpell::Pikkupaha | BlackSpell::VeijariHeitto) {
                                " Joker = 3 pips."
                            } else {
                                ""
                            }
                        ),
                    ),
                    PlaySource::JokerCopy { copy, .. } => (
                        format!("JOKER AS {}", copy.name().to_uppercase()),
                        "Pick a target".to_string(),
                        copy_blurb(*copy).to_string(),
                    ),
                    PlaySource::Card(_) => (String::new(), String::new(), String::new()),
                };
                header_row(panel, f, &title, GOLD_BRIGHT, Some(Action::CancelSelection));
                label(panel, subtitle, &f.sans_bold, 11.8, CYAN);
                label_w(
                    panel,
                    desc,
                    &f.body_semibold,
                    16.0,
                    BONE,
                    386.0,
                    Justify::Left,
                );
                if plan.need > 1 {
                    let mut chosen_names = Vec::new();
                    for &c in &plan.chosen {
                        chosen_names.push(game.players[c].name.clone());
                    }
                    label(
                        panel,
                        format!(
                            "PICKED {}/{}: {}",
                            plan.chosen.len(),
                            plan.need,
                            if chosen_names.is_empty() {
                                "—".to_string()
                            } else {
                                chosen_names.join(" + ")
                            }
                        ),
                        &f.heading_bold,
                        11.8,
                        if plan.chosen.is_empty() { MUTED } else { CYAN },
                    );
                }
                panel.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|row| {
                        for &t in &tv.candidates {
                            let name = game.players[t].name.clone();
                            text_button(
                                row,
                                Action::TargetPlayer(t),
                                &ButtonLook {
                                    radius: 9.0,
                                    ..ButtonLook::secondary()
                                },
                                Node {
                                    height: Val::Px(44.0),
                                    flex_grow: 1.0,
                                    ..default()
                                },
                                name,
                                &f.heading_bold,
                                14.0,
                            );
                        }
                    });
                label(
                    panel,
                    "Or click a glowing wizard in the arena.",
                    &f.sans,
                    11.0,
                    Color::srgba_u8(170, 156, 134, 200),
                );
            });
            return;
        }

        // A selected card.
        if let Some(idx) = ui.selected_card {
            if let Some(card) = game.players[HUMAN].hand.get(idx).copied() {
                let pair = game.pair_info(HUMAN);
                let title = card_title(card);
                let title_col = if card.is_pata_q() {
                    Color::srgb_u8(255, 122, 108)
                } else {
                    GOLD_BRIGHT
                };
                panel_shell(p, human_border, |panel| {
                    header_row(panel, f, &title, title_col, Some(Action::CancelSelection));
                    label_w(
                        panel,
                        card_tagline(card),
                        &f.body_italic,
                        14.6,
                        CYAN,
                        386.0,
                        Justify::Left,
                    );
                    label_w(
                        panel,
                        card_description(card),
                        &f.body_semibold,
                        15.7,
                        BONE,
                        386.0,
                        Justify::Left,
                    );
                    panel.spawn(Node {
                        flex_grow: 1.0,
                        ..default()
                    });

                    if card.is_pata_q() {
                        let look = ButtonLook {
                            radius: 9.0,
                            ..ButtonLook::danger()
                        };
                        text_button(
                            panel,
                            Action::OpenConfirmPataQ(idx),
                            &look,
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(44.0),
                                ..default()
                            },
                            "PLAY PATA Q · ELIMINATES YOU",
                            &f.heading_black,
                            13.5,
                        );
                        return;
                    }

                    if card.is_joker() {
                        let mut buttons = 0;
                        if pair.is_some() {
                            let label_txt = match pair.unwrap().color {
                                PairColor::Black => "USE IN BLACK PAIR",
                                PairColor::Red => "USE IN PROTECTION PAIR",
                            };
                            text_button(
                                panel,
                                Action::OpenPairChooser,
                                &ButtonLook {
                                    radius: 9.0,
                                    ..ButtonLook::primary()
                                },
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(40.0),
                                    ..default()
                                },
                                label_txt,
                                &f.heading_black,
                                13.5,
                            );
                            buttons += 1;
                        }
                        if game.joker_can_copy_spell(HUMAN, idx) {
                            let look = if buttons == 0 {
                                ButtonLook {
                                    radius: 9.0,
                                    ..ButtonLook::primary()
                                }
                            } else {
                                ButtonLook {
                                    radius: 9.0,
                                    ..ButtonLook::cyan()
                                }
                            };
                            text_button(
                                panel,
                                Action::OpenJokerChooser(idx),
                                &look,
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(40.0),
                                    ..default()
                                },
                                "COPY A SPELL · 2 8 10 J Q K A",
                                &f.heading_black,
                                13.0,
                            );
                            buttons += 1;
                        }
                        if buttons == 0 {
                            label_w(
                                panel,
                                "Dormant: needs 2 discarded Aces or Pata Q in hand.",
                                &f.sans_bold,
                                12.5,
                                Color::srgb_u8(255, 150, 128),
                                386.0,
                                Justify::Left,
                            );
                        }
                        return;
                    }

                    if card.is_low_magic() {
                        if let Some(info) = pair {
                            let (label_txt, look) = match info.color {
                                PairColor::Black => (
                                    "INVOKE BLACK MAGIC",
                                    ButtonLook {
                                        radius: 9.0,
                                        bg: Color::srgb_u8(63, 52, 104),
                                        hover_bg: Color::srgb_u8(92, 74, 150),
                                        border: Color::srgb_u8(174, 152, 236),
                                        hover_border: Color::srgb_u8(226, 214, 255),
                                        text: Color::srgb_u8(242, 234, 255),
                                        border_w: 2.0,
                                    },
                                ),
                                PairColor::Red => (
                                    "INVOKE PROTECTION",
                                    ButtonLook {
                                        radius: 9.0,
                                        bg: Color::srgb_u8(132, 36, 34),
                                        hover_bg: Color::srgb_u8(172, 52, 46),
                                        border: Color::srgb_u8(240, 170, 110),
                                        hover_border: Color::srgb_u8(255, 224, 180),
                                        text: Color::srgb_u8(255, 240, 220),
                                        border_w: 2.0,
                                    },
                                ),
                            };
                            text_button(
                                panel,
                                Action::OpenPairChooser,
                                &look,
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(42.0),
                                    ..default()
                                },
                                label_txt,
                                &f.heading_black,
                                13.5,
                            );
                            text_button(
                                panel,
                                Action::PlayPlain(idx),
                                &ButtonLook {
                                    radius: 9.0,
                                    ..ButtonLook::ghost()
                                },
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(34.0),
                                    ..default()
                                },
                                "PLAY SINGLY",
                                &f.heading_bold,
                                11.8,
                            );
                        } else {
                            text_button(
                                panel,
                                Action::PlayPlain(idx),
                                &ButtonLook {
                                    radius: 9.0,
                                    ..ButtonLook::secondary()
                                },
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(42.0),
                                    ..default()
                                },
                                "PLAY · NO SPELL",
                                &f.heading_black,
                                13.5,
                            );
                        }
                        return;
                    }

                    match card.rank {
                        Rank::Eight => {
                            text_button(
                                panel,
                                Action::PlayPlain(idx),
                                &ButtonLook {
                                    radius: 9.0,
                                    ..ButtonLook::primary()
                                },
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(44.0),
                                    ..default()
                                },
                                "RAISE OCTET WARD",
                                &f.heading_black,
                                13.5,
                            );
                        }
                        Rank::Nine => {
                            let forced = game.forced_nine_index(HUMAN) == Some(idx);
                            text_button(
                                panel,
                                Action::PlayPlain(idx),
                                &ButtonLook {
                                    radius: 9.0,
                                    ..ButtonLook::primary()
                                },
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(44.0),
                                    ..default()
                                },
                                if forced { "PLAY FORCED 9" } else { "PLAY 9" },
                                &f.heading_black,
                                13.5,
                            );
                        }
                        Rank::Ten => {
                            text_button(
                                panel,
                                Action::PlayTen(idx),
                                &ButtonLook {
                                    radius: 9.0,
                                    ..ButtonLook::primary()
                                },
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(44.0),
                                    ..default()
                                },
                                "DRAW 2 · RETURN 2",
                                &f.heading_black,
                                13.5,
                            );
                        }
                        Rank::Two | Rank::Jack | Rank::Queen | Rank::King | Rank::Ace => {
                            let kind = target_kind_for_card(card).unwrap_or(TargetKind::Fireball);
                            let cands = game.valid_targets(HUMAN, kind);
                            if cands.is_empty() {
                                label_w(
                                    panel,
                                    "No legal targets.",
                                    &f.sans_bold,
                                    12.5,
                                    Color::srgb_u8(255, 150, 128),
                                    386.0,
                                    Justify::Left,
                                );
                            } else {
                                let verb = match card.rank {
                                    Rank::Two => "COMPARE WITH",
                                    Rank::Jack => "GUESS",
                                    Rank::Queen => "PEEK AT",
                                    Rank::King => "SWAP WITH",
                                    Rank::Ace => "FIREBALL AT",
                                    _ => "TARGET",
                                };
                                label(
                                    panel,
                                    format!("{} · PICK A TARGET:", verb),
                                    &f.heading_bold,
                                    11.5,
                                    GOLD,
                                );
                                panel
                                    .spawn(Node {
                                        width: Val::Percent(100.0),
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(6.0),
                                        ..default()
                                    })
                                    .with_children(|row| {
                                        for t in cands {
                                            let nm = game.players[t].name.clone();
                                            let look = if card.rank == Rank::Ace {
                                                ButtonLook {
                                                    radius: 9.0,
                                                    bg: Color::srgb_u8(126, 54, 24),
                                                    hover_bg: Color::srgb_u8(178, 82, 34),
                                                    border: Color::srgb_u8(236, 162, 84),
                                                    hover_border: Color::srgb_u8(255, 226, 170),
                                                    text: Color::srgb_u8(255, 240, 212),
                                                    border_w: 2.0,
                                                }
                                            } else {
                                                ButtonLook {
                                                    radius: 9.0,
                                                    ..ButtonLook::secondary()
                                                }
                                            };
                                            text_button(
                                                row,
                                                Action::TargetPlayer(t),
                                                &look,
                                                Node {
                                                    height: Val::Px(44.0),
                                                    flex_grow: 1.0,
                                                    ..default()
                                                },
                                                nm,
                                                &f.heading_bold,
                                                14.0,
                                            );
                                        }
                                    });
                            }
                        }
                        _ => {}
                    }
                });
                return;
            }
        }

        // No selection yet: friendly briefing.
        panel_shell(p, human_border, |panel| {
            header_row(panel, f, "YOUR TURN", GOLD_BRIGHT, None);
            label_w(
                panel,
                "Pick a card to play. Keep the other.",
                &f.body_semibold,
                16.5,
                BONE,
                386.0,
                Justify::Left,
            );
            let tips = if game.forced_nine_index(HUMAN).is_some() {
                "The 9 is forced while you hold a 3–7.".to_string()
            } else if let Some(info) = game.pair_info(HUMAN) {
                match info.color {
                    PairColor::Black => format!(
                        "Black pair ready — pip sum {} costs {} HP.",
                        info.pip_sum,
                        pip_sum_damage(info.pip_sum)
                    ),
                    PairColor::Red => "Protection pair ready — raise a ward.".to_string(),
                }
            } else {
                "3–7s need a matching-colour partner. Pata Q is mighty — and cursed.".to_string()
            };
            label_w(
                panel,
                tips,
                &f.sans_bold,
                13.0,
                Color::srgba_u8(220, 204, 174, 238),
                386.0,
                Justify::Left,
            );
            panel.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            if game.can_pass(HUMAN) {
                text_button(
                    panel,
                    Action::PassTurn,
                    &ButtonLook {
                        radius: 9.0,
                        ..ButtonLook::secondary()
                    },
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(42.0),
                        ..default()
                    },
                    "PASS · NO SAFE PLAY",
                    &f.heading_black,
                    13.5,
                );
            } else {
                label(
                    panel,
                    format!(
                        "TURN {}  ·  DECK {}  ·  {} RIVALS",
                        game.turn_number,
                        game.deck.len(),
                        game.players.iter().filter(|p| p.alive && p.id != HUMAN).count()
                    ),
                    &f.heading_bold,
                    11.0,
                    GOLD_DIM,
                );
            }
        });
        return;
    }

    // 3. AI turn / resolving / game over.
    match game.phase {
        Phase::AiTurn => {
            let cur = &game.players[game.current];
            panel_shell(p, GOLD_DIM, |panel| {
                header_row(panel, f, &format!("{} IS SCHEMING", cur.name.to_uppercase()), GOLD, None);
                label(panel, &cur.title, &f.body_italic, 15.0, MUTED);
                label(panel, "Weighing two cards…", &f.body_semibold, 16.0, BONE);
                panel.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                let status = if cur.shield_8 {
                    "Octet Ward: immune to spells."
                } else if cur.bubble {
                    "Bubble Shield: immune to black magic."
                } else if cur.court_ward {
                    "Court Ward: blocks J, Q and K."
                } else if cur.fire_shield {
                    "Tulikilpi: burns the next Jack."
                } else {
                    "No active wards."
                };
                label_w(panel, status, &f.sans_bold, 12.5, Color::srgba_u8(200, 186, 160, 228), 386.0, Justify::Left);
                label(panel, format!("TURN {}  ·  DECK {}", game.turn_number, game.deck.len()), &f.heading_bold, 11.0, GOLD_DIM);
            });
        }
        Phase::Resolving => {
            panel_shell(p, CYAN_DIM, |panel| {
                header_row(panel, f, "THE SPELL UNFOLDS", CYAN, None);
                label_w(
                    panel,
                    "Follow the prompt on screen to continue.",
                    &f.body_semibold,
                    16.5,
                    BONE,
                    386.0,
                    Justify::Left,
                );
            });
        }
        Phase::GameOver => {
            panel_shell(p, GOLD_DIM, |panel| {
                header_row(panel, f, "ROUND OVER", GOLD_BRIGHT, None);
                label_w(
                    panel,
                    "The cards have spoken.",
                    &f.body_semibold,
                    16.5,
                    BONE,
                    386.0,
                    Justify::Left,
                );
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn c(id: u8) -> Card {
        Card::from_id(id)
    }
    const JOKER_A: u8 = 52;

    fn table(hands: [Vec<Card>; 4], discard: Vec<Card>) -> Game {
        let mut g = Game::new_game(99);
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
        let mut used: HashSet<u8> = HashSet::new();
        for (i, h) in hands.iter().enumerate() {
            for &card in h {
                assert!(used.insert(card.id), "duplicate card in test setup: {:?}", card);
            }
            g.players[i].hand = h.clone();
        }
        for &card in &discard {
            assert!(used.insert(card.id), "duplicate discard card in test setup: {:?}", card);
        }
        g.discard = discard;
        g.deck.clear();
        for card in Card::full_deck() {
            if !used.contains(&card.id) {
                g.deck.push_back(card);
            }
        }
        g.queue.clear();
        g.awaiting = None;
        g.phase = Phase::HumanTurn;
        g.current = HUMAN;
        g.turn_number = 4;
        g.winners.clear();
        g.end_reason = None;
        g.jacks_recycled = false;
        g.ai_memory = vec![AiMemory::default(); 4];
        g.human_notes.clear();
        g.log.clear();
        g
    }

    fn ui_for(game: Game) -> UiState {
        let mut ui = UiState::default();
        ui.screen = Screen::Game;
        ui.game = game;
        ui.overlay = None;
        ui.selected_card = None;
        ui.plan = None;
        ui.bottom_selected.clear();
        ui.dirty = false;
        ui.ai_pending_serial = None;
        ui
    }

    #[test]
    fn selecting_and_playing_an_eight() {
        // 8♣, K♥ | A♣ | 4♦ | 6♥
        let mut ui = ui_for(table(
            [vec![c(46), c(25)], vec![c(39)], vec![c(29)], vec![c(18)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::PlayPlain(0));
        assert!(ui.game.players[HUMAN].shield_8);
        assert_eq!(ui.game.players[HUMAN].hand, vec![c(25)]);
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 1);
        assert!(ui.selected_card.is_none() && ui.plan.is_none() && ui.overlay.is_none());
    }

    #[test]
    fn ten_flow_requires_two_bottom_choices() {
        // 10♥, 3♣ | 6♠ | 4♦ | 7♥
        let mut ui = ui_for(table(
            [vec![c(22), c(41)], vec![c(5)], vec![c(29)], vec![c(19)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::PlayTen(0));
        assert_eq!(ui.selected_card, None);
        assert!(matches!(ui.game.awaiting, Some(Await::Bottom { count: 2 })));
        assert_eq!(ui.game.phase, Phase::Resolving);
        assert_eq!(ui.game.players[HUMAN].hand.len(), 3);
        assert_eq!(ui.game.deck.len(), 47, "49 after dealing minus 2 drawn; returns happen later");

        // One choice is not enough.
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.bottom_selected, vec![0]);
        dispatch_action(&mut ui, Action::ConfirmBottom);
        assert!(matches!(ui.game.awaiting, Some(Await::Bottom { count: 2 })));

        // Toggle off, then select two distinct cards.
        dispatch_action(&mut ui, Action::HandCard(0));
        assert!(ui.bottom_selected.is_empty());
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::HandCard(1));
        dispatch_action(&mut ui, Action::HandCard(2)); // ignored: already 2 chosen
        assert_eq!(ui.bottom_selected.len(), 2);
        dispatch_action(&mut ui, Action::ConfirmBottom);
        assert!(ui.game.awaiting.is_none());
        assert_eq!(ui.game.players[HUMAN].hand.len(), 1);
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert!(ui.bottom_selected.is_empty());
        assert!(ui.selected_card.is_none());
    }

    #[test]
    fn ten_bottom_selection_returns_pata_q_safely() {
        // 10♥, Q♠ | 6♠ | 4♦ | 7♥
        let mut ui = ui_for(table(
            [vec![c(22), c(11)], vec![c(5)], vec![c(29)], vec![c(19)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::PlayTen(0));
        let idx_qs = ui.game.players[HUMAN]
            .hand
            .iter()
            .position(|&x| x == c(11))
            .unwrap();
        let others: Vec<usize> = (0..3).filter(|&i| i != idx_qs).collect();
        dispatch_action(&mut ui, Action::HandCard(idx_qs));
        assert_eq!(ui.bottom_selected.len(), 1, "Pata Q can be marked for the bottom");
        dispatch_action(&mut ui, Action::HandCard(others[0]));
        dispatch_action(&mut ui, Action::ConfirmBottom);
        assert!(ui.game.players[HUMAN].alive, "returning Pata Q to the deck is safe");
        assert!(ui.game.awaiting.is_none());
        assert!(!ui.game.discard.contains(&c(11)), "Pata Q is not discarded");
        assert_eq!(ui.game.pata_q_location(), "Deck");
        // Game continues with the AIs; next living wizard is Morvan.
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 1);
    }

    #[test]
    fn ace_target_selection_and_fireball() {
        // A♠, Q♣ | 7♥ | 3♦ | 4♣
        let mut ui = ui_for(table(
            [vec![c(0), c(50)], vec![c(19)], vec![c(28)], vec![c(42)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        let tv = compute_target_view(&ui);
        assert!(tv.candidates.contains(&1) && tv.candidates.contains(&2));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert_eq!(ui.game.players[1].hp, MAX_HP - 1);
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 1);
        assert_eq!(ui.game.players[HUMAN].hand, vec![c(50)]);
        assert!(ui.selected_card.is_none());
    }

    #[test]
    fn jack_target_opens_guess_overlay_and_resolves() {
        // J♠, 5♦ | 7♥ | 3♦ | 4♣  (7♥ = id 19, 5♦ = 30, 3♦ = 28)
        let mut ui = ui_for(table(
            [vec![c(10), c(30)], vec![c(19)], vec![c(28)], vec![c(42)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(matches!(ui.overlay, Some(Overlay::Guess { mode: GuessMode::Own { .. } })));
        assert!(ui.game.players[1].alive, "guess not yet made");
        // Cancelling keeps the card selected.
        dispatch_action(&mut ui, Action::CancelGuess);
        assert!(ui.overlay.is_none());
        assert_eq!(ui.selected_card, Some(0));
        // Try again and guess correctly.
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        dispatch_action(&mut ui, Action::Guess(Guess::Seven));
        assert!(!ui.game.players[1].alive);
        assert!(ui.overlay.is_none() && ui.selected_card.is_none());
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 2, "dead Morvan is skipped");
    }

    #[test]
    fn joker_copy_jack_with_cancel_and_guess() {
        // Joker, 5♦ | 5♣ | 3♦ | 4♣, with two discarded Aces (A♥, A♦) to unlock.
        let mut ui = ui_for(table(
            [vec![c(JOKER_A), c(30)], vec![c(43)], vec![c(28)], vec![c(42)]],
            vec![c(13), c(26)],
        ));
        assert!(ui.game.joker_can_copy_spell(HUMAN, 0));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::OpenJokerChooser(0));
        assert!(matches!(ui.overlay, Some(Overlay::JokerSpells { idx: 0 })));
        dispatch_action(&mut ui, Action::ChooseJokerCopy(CopySpell::Jack));
        assert!(ui.overlay.is_none());
        assert!(matches!(
            ui.plan,
            Some(TargetPlan {
                source: PlaySource::JokerCopy {
                    idx: 0,
                    copy: CopySpell::Jack
                },
                ..
            })
        ));
        assert_eq!(ui.selected_card, None);

        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(matches!(ui.overlay, Some(Overlay::Guess { mode: GuessMode::Own { .. } })));
        // Cancelling a Joker-copied guess keeps the target plan so another target can be picked.
        dispatch_action(&mut ui, Action::CancelGuess);
        assert!(ui.overlay.is_none());
        assert!(ui.plan.is_some());
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        dispatch_action(&mut ui, Action::Guess(Guess::Five));
        assert!(!ui.game.players[1].alive, "Morvan held 5 of Clubs");
        assert!(ui.overlay.is_none() && ui.plan.is_none() && ui.selected_card.is_none());
        assert_eq!(ui.game.players[HUMAN].hand, vec![c(30)], "Joker spent, 5♦ kept");
    }

    #[test]
    fn black_and_red_pair_flows() {
        // Black pair: 3♣, 6♠ | 7♥ | 4♦ | 8♣
        let mut ui = ui_for(table(
            [vec![c(41), c(5)], vec![c(19)], vec![c(29)], vec![c(46)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::OpenPairChooser);
        assert!(matches!(ui.overlay, Some(Overlay::BlackSpells { .. })));
        dispatch_action(&mut ui, Action::ChooseBlackSpell(BlackSpell::Pikkupaha));
        assert!(ui.overlay.is_none());
        assert!(matches!(ui.plan, Some(TargetPlan { need: 1, .. })));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP - pip_sum_damage(9), "9 pips = 2 self-damage");
        assert!(ui.plan.is_none());
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert!(ui.game.players[1].hand.iter().all(|&card| card != c(19)));
        assert_eq!(ui.game.players[HUMAN].hand.len(), 1, "pair emptied hand, drew a replacement");

        // Red pair: 3♥, 4♦ | 7♥ | K♦ | 8♣
        let mut ui = ui_for(table(
            [vec![c(15), c(29)], vec![c(19)], vec![c(38)], vec![c(46)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(1));
        dispatch_action(&mut ui, Action::OpenPairChooser);
        assert!(matches!(ui.overlay, Some(Overlay::RedSpells { .. })));
        dispatch_action(&mut ui, Action::ChooseRedSpell(RedSpell::BubbleShield));
        assert!(ui.overlay.is_none());
        assert!(ui.plan.is_none());
        assert!(ui.game.players[HUMAN].bubble);
        assert_eq!(ui.game.players[HUMAN].hand.len(), 1);
        assert_eq!(ui.game.phase, Phase::AiTurn);
    }

    #[test]
    fn revenge_guess_from_fireball_uses_awaiting_state() {
        // Human holds J♣. Morvan holds A♠ + K♥ and casts the Ace at the human.
        let mut ui = ui_for(table(
            [vec![c(49)], vec![c(0), c(25)], vec![c(28)], vec![c(42)]],
            vec![],
        ));
        ui.game.current = 1;
        ui.game.phase = Phase::AiTurn;
        // Simulate Morvan's AI action; engine pauses on the human's Revenge guess.
        ui.game.play_ace(1, 0, HUMAN);
        assert!(matches!(ui.game.awaiting, Some(Await::RevengeGuess { attacker: 1 })));
        assert_eq!(ui.game.phase, Phase::Resolving);
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP - 1);
        assert!(ui.overlay.is_none(), "revenge modal is driven by awaiting state");
        // The guess button dispatches Guess while overlay is None.
        dispatch_action(&mut ui, Action::Guess(Guess::King));
        assert!(!ui.game.players[1].alive, "Morvan's remaining King was guessed");
        assert!(ui.game.awaiting.is_none());
        assert!(ui.game.phase != Phase::Resolving);
        assert!(ui.game.players[HUMAN].hand.len() == 1, "drew a replacement after revenge");
    }

    #[test]
    fn revenge_guess_can_be_skipped() {
        let mut ui = ui_for(table(
            [vec![c(49)], vec![c(0), c(25)], vec![c(28)], vec![c(42)]],
            vec![],
        ));
        ui.game.current = 1;
        ui.game.phase = Phase::AiTurn;
        ui.game.play_ace(1, 0, HUMAN);
        assert!(matches!(ui.game.awaiting, Some(Await::RevengeGuess { .. })));
        dispatch_action(&mut ui, Action::SkipRevenge);
        assert!(ui.game.awaiting.is_none());
        assert!(ui.game.players[1].alive, "skip means no guess, no elimination");
        assert!(ui.game.players[HUMAN].alive);
        assert!(ui.game.phase != Phase::Resolving);
    }

    #[test]
    fn queen_gaze_reveal_ack_advances() {
        // Human holds Q♥; Morvan's Fireball hits it. Human gets to peek at Morvan's remaining 4♣.
        let mut ui = ui_for(table(
            [vec![c(24)], vec![c(0), c(42)], vec![c(28)], vec![c(19)]],
            vec![],
        ));
        ui.game.current = 1;
        ui.game.phase = Phase::AiTurn;
        ui.game.play_ace(1, 0, HUMAN);
        assert!(matches!(ui.game.awaiting, Some(Await::Reveal { .. })));
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP - 1);
        assert!(ui.overlay.is_none());
        dispatch_action(&mut ui, Action::AckReveal);
        assert!(ui.game.awaiting.is_none());
        assert_eq!(ui.game.human_notes.get(&1), Some(&c(42)), "glimpse of Morvan's remaining card");
        assert_eq!(ui.game.players[HUMAN].hand.len(), 1, "replacement drawn");
        assert!(ui.game.phase != Phase::Resolving);
    }

    fn finish_round_with(ui: &mut UiState, winners: Vec<usize>) {
        ui.game.phase = Phase::GameOver;
        ui.game.end_reason = Some(EndReason::DeckExhausted);
        ui.game.winners = winners;
        ui.record_round_if_needed();
    }

    #[test]
    fn best_of_five_rounds_accumulate_until_three_wins() {
        let mut ui = UiState::default();
        ui.start_new_game();
        assert_eq!(ui.match_state.round_number, 1);
        assert_eq!(ui.match_state.round_wins, [0, 0, 0, 0]);

        finish_round_with(&mut ui, vec![HUMAN]);
        assert_eq!(ui.match_state.round_wins, [1, 0, 0, 0]);
        assert!(!ui.match_state.decided);
        ui.record_round_if_needed(); // idempotent
        assert_eq!(ui.match_state.history.len(), 1);
        assert_eq!(ui.match_state.round_wins, [1, 0, 0, 0]);

        ui.start_next_round();
        assert_eq!(ui.match_state.round_number, 2);
        assert_eq!(ui.match_state.round_wins, [1, 0, 0, 0]);
        assert_eq!(ui.game.phase, Phase::HumanTurn);
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP);
        assert_eq!(ui.game.log.len(), 4, "a fresh deal starts a fresh chronicle");

        finish_round_with(&mut ui, vec![1]);
        ui.start_next_round();
        finish_round_with(&mut ui, vec![HUMAN]);
        assert_eq!(ui.match_state.round_wins, [2, 1, 0, 0]);
        assert!(!ui.match_state.decided, "two wins is not yet the match");

        ui.start_next_round();
        assert_eq!(ui.match_state.round_number, 4);
        finish_round_with(&mut ui, vec![HUMAN]);
        assert_eq!(ui.match_state.round_wins, [3, 1, 0, 0]);
        assert!(ui.match_state.decided);
        assert_eq!(ui.match_state.match_winners, vec![HUMAN]);
        assert_eq!(ui.match_state.history.len(), 4);

        // Once decided, no further round can be started.
        ui.start_next_round();
        assert_eq!(ui.match_state.round_number, 4);
    }

    #[test]
    fn sweep_ends_the_match_after_three_rounds() {
        let mut ui = UiState::default();
        ui.start_new_game();
        finish_round_with(&mut ui, vec![HUMAN]);
        ui.start_next_round();
        finish_round_with(&mut ui, vec![HUMAN]);
        assert!(!ui.match_state.decided);
        ui.start_next_round();
        finish_round_with(&mut ui, vec![HUMAN]);
        assert!(ui.match_state.decided);
        assert_eq!(ui.match_state.match_winners, vec![HUMAN]);
        assert_eq!(ui.match_state.history.len(), 3);
    }

    #[test]
    fn five_rounds_fall_back_to_highest_round_wins_and_allow_ties() {
        let mut ui = UiState::default();
        ui.start_new_game();
        finish_round_with(&mut ui, vec![HUMAN]);
        ui.start_next_round();
        finish_round_with(&mut ui, vec![1]);
        ui.start_next_round();
        finish_round_with(&mut ui, vec![]); // everyone fell: no round win
        assert_eq!(ui.match_state.round_wins, [1, 1, 0, 0]);
        assert!(!ui.match_state.decided);
        assert!(ui.match_state.history[2].winners.is_empty());

        ui.start_next_round();
        finish_round_with(&mut ui, vec![2]);
        ui.start_next_round();
        assert_eq!(ui.match_state.round_number, MAX_ROUNDS);
        finish_round_with(&mut ui, vec![1, 2]); // tied round pushes both to 2
        assert_eq!(ui.match_state.round_wins, [1, 2, 2, 0]);
        assert!(ui.match_state.decided, "round 5 always decides the match");
        assert_eq!(ui.match_state.match_winners, vec![1, 2]);
        assert_eq!(ui.match_state.history.len(), 5);
        ui.start_next_round();
        assert_eq!(ui.match_state.round_number, MAX_ROUNDS);
    }

    #[test]
    fn next_round_action_keeps_score_and_new_match_resets_it() {
        let mut ui = ui_for(table(
            [vec![c(46), c(25)], vec![c(39)], vec![c(29)], vec![c(18)]],
            vec![],
        ));
        ui.game.phase = Phase::GameOver;
        ui.game.winners = vec![1];
        ui.record_round_if_needed();
        assert_eq!(ui.match_state.round_number, 1);
        assert_eq!(ui.match_state.round_wins, [0, 1, 0, 0]);

        dispatch_action(&mut ui, Action::NextRound);
        assert_eq!(ui.match_state.round_number, 2);
        assert_eq!(ui.match_state.round_wins, [0, 1, 0, 0]);
        assert_eq!(ui.match_state.history.len(), 1);
        assert_eq!(ui.game.phase, Phase::HumanTurn);
        assert!(ui.overlay.is_none());
        assert!(ui.pending_fx.iter().any(|f| matches!(
            f,
            FxRequest::Popup {
                style: crate::presentation::PopupStyle::Banner,
                ..
            }
        )));

        // Finishing the match and then starting a new one wipes the score.
        finish_round_with(&mut ui, vec![1]);
        assert!(!ui.match_state.decided);
        ui.start_next_round();
        finish_round_with(&mut ui, vec![1]);
        assert!(ui.match_state.decided);
        dispatch_action(&mut ui, Action::StartGame);
        assert_eq!(ui.match_state.round_number, 1);
        assert_eq!(ui.match_state.round_wins, [0, 0, 0, 0]);
        assert!(!ui.match_state.decided);
        assert!(ui.match_state.history.is_empty());
        assert_eq!(ui.game.phase, Phase::HumanTurn);
    }

    #[test]
    fn discard_pile_overlay_opens_lists_and_pages() {
        let discard: Vec<Card> = (0u8..23).map(c).collect();
        let mut ui = ui_for(table(
            [vec![c(30)], vec![c(31)], vec![c(32)], vec![c(33)]],
            discard,
        ));
        assert_eq!(ui.view().discard.len(), 23);
        dispatch_action(&mut ui, Action::OpenDiscard);
        assert!(matches!(ui.overlay, Some(Overlay::DiscardPile { page: 0 })));
        dispatch_action(&mut ui, Action::DiscardOlder);
        assert!(matches!(ui.overlay, Some(Overlay::DiscardPile { page: 1 })));
        dispatch_action(&mut ui, Action::DiscardOlder);
        assert!(matches!(ui.overlay, Some(Overlay::DiscardPile { page: 1 })), "clamped at last page");
        dispatch_action(&mut ui, Action::DiscardNewer);
        assert!(matches!(ui.overlay, Some(Overlay::DiscardPile { page: 0 })));
        dispatch_action(&mut ui, Action::CloseOverlay);
        assert!(ui.overlay.is_none());
    }

    #[test]
    fn rules_pause_menu_navigation() {
        let mut ui = UiState::default();
        assert_eq!(ui.screen, Screen::Menu);
        dispatch_action(&mut ui, Action::OpenRules { from: RulesFrom::MainMenu });
        assert!(matches!(ui.overlay, Some(Overlay::Rules { page: 0, .. })));
        dispatch_action(&mut ui, Action::RulesNav(1));
        assert!(matches!(ui.overlay, Some(Overlay::Rules { page: 1, .. })));
        dispatch_action(&mut ui, Action::CloseRules);
        assert!(ui.overlay.is_none());
        assert_eq!(ui.screen, Screen::Menu);

        dispatch_action(&mut ui, Action::StartGame);
        assert_eq!(ui.screen, Screen::Game);
        assert_eq!(ui.game.phase, Phase::HumanTurn);
        dispatch_action(&mut ui, Action::OpenGameMenu);
        assert!(matches!(ui.overlay, Some(Overlay::GameMenu)));
        dispatch_action(&mut ui, Action::OpenRules { from: RulesFrom::GameMenu });
        dispatch_action(&mut ui, Action::CloseRules);
        assert!(matches!(ui.overlay, Some(Overlay::GameMenu)), "returns to pause menu");
        dispatch_action(&mut ui, Action::Resume);
        assert!(ui.overlay.is_none());
        dispatch_action(&mut ui, Action::OpenLog);
        assert!(matches!(ui.overlay, Some(Overlay::Log { page: 0 })));
        dispatch_action(&mut ui, Action::CloseOverlay);
        assert!(ui.overlay.is_none());
        dispatch_action(&mut ui, Action::MainMenu);
        assert_eq!(ui.screen, Screen::Menu);
    }

    #[test]
    fn pata_q_requires_confirmation_and_cancel_keeps_selection() {
        // Q♠, 5♦ | 7♥ | 3♦ | 4♣
        let mut ui = ui_for(table(
            [vec![c(11), c(30)], vec![c(19)], vec![c(28)], vec![c(42)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        // PlayPlain must not let Pata Q bypass confirmation.
        dispatch_action(&mut ui, Action::PlayPlain(0));
        assert!(ui.game.players[HUMAN].alive);
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::OpenConfirmPataQ(0));
        assert!(matches!(ui.overlay, Some(Overlay::ConfirmPataQ { idx: 0 })));
        dispatch_action(&mut ui, Action::CloseOverlay);
        assert!(ui.game.players[HUMAN].alive);
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::OpenConfirmPataQ(0));
        dispatch_action(&mut ui, Action::ConfirmPataQ(0));
        assert!(!ui.game.players[HUMAN].alive);
        assert_eq!(ui.game.phase, Phase::AiTurn);
    }

    #[test]
    fn forced_nine_blocks_other_cards_in_hand_view() {
        // 9♣, 4♠ | 7♥ | 3♦ | 5♣ - only the 9 may be selected.
        let mut ui = ui_for(table(
            [vec![c(47), c(2)], vec![c(19)], vec![c(28)], vec![c(43)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(1));
        assert_eq!(ui.selected_card, None, "the 4 cannot be selected while 9 is forced");
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::PlayPlain(0));
        assert!(ui.selected_card.is_none());
        assert_eq!(ui.game.players[HUMAN].hand, vec![c(2)]);
        assert_eq!(ui.game.phase, Phase::AiTurn);
    }

    #[test]
    fn full_ui_flow_can_play_a_whole_game() {
        // Drive the real UI action handlers for the human and the AI turn
        // function for the CPU until a winner is decided. This exercises
        // selection, target modes, guess overlays, Joker copy, pairs, bottom
        // selection, peeks and revenge prompts without needing a mouse.
        for seed in [3u64, 11, 29, 101, 2048, 7777] {
            let mut ui = UiState::default();
            ui.seed_counter = seed * 17 + 1;
            ui.start_new_game();
            // Deterministic deal for this test iteration.
            ui.game = Game::new_game(seed * 7919 + 5);
            let mut guard = 0;
            while ui.game.phase != Phase::GameOver && guard < 2400 {
                guard += 1;
                if ui.game.awaiting.is_some() {
                    handle_await_in_test(&mut ui);
                    continue;
                }
                if ui.overlay.is_some() {
                    handle_overlay_in_test(&mut ui);
                    continue;
                }
                match ui.game.phase {
                    Phase::HumanTurn => human_step_in_test(&mut ui),
                    Phase::AiTurn => {
                        ui.game.ai_take_turn();
                        ui.selected_card = None;
                        ui.plan = None;
                        ui.bottom_selected.clear();
                    }
                    Phase::Resolving => panic!("resolving without awaiting/overlay, seed {seed}"),
                    Phase::GameOver => {}
                }
            }
            assert_eq!(ui.game.phase, Phase::GameOver, "seed {seed} did not finish");
            assert!(!ui.game.winners.is_empty(), "seed {seed} produced no winner");
            assert!(ui.plan.is_none());
            assert!(ui.overlay.is_none());
        }
    }

    fn handle_await_in_test(ui: &mut UiState) {
        match ui.game.awaiting.clone() {
            Some(Await::Bottom { count }) => {
                for i in 0..count.min(ui.game.players[HUMAN].hand.len()) {
                    dispatch_action(ui, Action::HandCard(i));
                }
                dispatch_action(ui, Action::ConfirmBottom);
            }
            Some(Await::Reveal { .. }) => dispatch_action(ui, Action::AckReveal),
            Some(Await::RevengeGuess { attacker }) => {
                if ui.game.players[attacker].hand.first().map(|c| c.is_pata_q()).unwrap_or(false) {
                    dispatch_action(ui, Action::Guess(Guess::PataQ));
                } else {
                    dispatch_action(ui, Action::Guess(Guess::Seven));
                }
            }
            None => {}
        }
    }

    fn handle_overlay_in_test(ui: &mut UiState) {
        match ui.overlay.clone() {
            Some(Overlay::Guess { .. }) => dispatch_action(ui, Action::Guess(Guess::Queen)),
            Some(Overlay::BlackSpells { .. }) => {
                if let Some(pick) = BlackSpell::ALL
                    .iter()
                    .copied()
                    .find(|&s| ui.game.black_spell_targets_available(HUMAN, s))
                {
                    dispatch_action(ui, Action::ChooseBlackSpell(pick));
                } else {
                    // Every rival is warded: back out and play singly instead.
                    dispatch_action(ui, Action::CloseOverlay);
                    if let Some(idx) = ui.selected_card {
                        dispatch_action(ui, Action::PlayPlain(idx));
                    }
                }
            }
            Some(Overlay::RedSpells { .. }) => {
                if let Some(pick) = RedSpell::ALL
                    .iter()
                    .copied()
                    .find(|&s| ui.game.red_spell_available(HUMAN, s))
                {
                    dispatch_action(ui, Action::ChooseRedSpell(pick));
                } else {
                    dispatch_action(ui, Action::CloseOverlay);
                    if let Some(idx) = ui.selected_card {
                        dispatch_action(ui, Action::PlayPlain(idx));
                    }
                }
            }
            Some(Overlay::JokerSpells { .. }) => {
                dispatch_action(ui, Action::ChooseJokerCopy(CopySpell::Ten));
            }
            Some(Overlay::ConfirmPataQ { idx }) => {
                dispatch_action(ui, Action::ConfirmPataQ(idx));
            }
            Some(Overlay::Rules { .. }) => dispatch_action(ui, Action::CloseRules),
            Some(Overlay::GameMenu) => dispatch_action(ui, Action::Resume),
            Some(Overlay::Log { .. }) => dispatch_action(ui, Action::CloseOverlay),
            Some(Overlay::DiscardPile { .. }) => dispatch_action(ui, Action::CloseOverlay),
            None => {}
        }
    }

    fn human_step_in_test(ui: &mut UiState) {
        // Finish a target plan first.
        if let Some(plan) = ui.plan.clone() {
            let cands: Vec<usize> = ui
                .game
                .valid_targets(HUMAN, plan.kind)
                .into_iter()
                .filter(|t| !plan.chosen.contains(t))
                .collect();
            if let Some(&t) = cands.first() {
                dispatch_action(ui, Action::TargetPlayer(t));
            } else {
                dispatch_action(ui, Action::CancelSelection);
            }
            return;
        }
        // Move queued target choice for a selected card.
        if ui.selected_card.is_some() {
            let tv = compute_target_view(ui);
            if !tv.candidates.is_empty() {
                let t = tv.candidates[0];
                dispatch_action(ui, Action::TargetPlayer(t));
                return;
            }
            // No-target cards need a context-specific button.
            if let Some(idx) = ui.selected_card {
                if let Some(card) = ui.game.players[HUMAN].hand.get(idx).copied() {
                    if card.is_joker() {
                        dispatch_action(ui, Action::OpenJokerChooser(idx));
                        return;
                    }
                    if card.is_low_magic() {
                        if ui.game.pair_info(HUMAN).is_some() {
                            dispatch_action(ui, Action::OpenPairChooser);
                        } else {
                            dispatch_action(ui, Action::PlayPlain(idx));
                        }
                        return;
                    }
                    match card.rank {
                        Rank::Ten => dispatch_action(ui, Action::PlayTen(idx)),
                        Rank::Eight | Rank::Nine => dispatch_action(ui, Action::PlayPlain(idx)),
                        Rank::Queen if card.is_pata_q() => {
                            dispatch_action(ui, Action::CancelSelection)
                        }
                        _ => dispatch_action(ui, Action::CancelSelection),
                    }
                    return;
                }
            }
            dispatch_action(ui, Action::CancelSelection);
            return;
        }
        // Otherwise select the first card that can actually be played. Prefer
        // non-Joker, non-Pata-Q cards to keep the game moving.
        let hand = ui.game.players[HUMAN].hand.clone();
        let mut chosen = None;
        for pass in 0..3 {
            for (idx, card) in hand.iter().enumerate() {
                if !ui.game.card_action_available(HUMAN, idx) {
                    continue;
                }
                let ok = match pass {
                    0 => !card.is_joker() && !card.is_pata_q(),
                    1 => card.is_joker(),
                    _ => !card.is_pata_q(),
                };
                if ok {
                    chosen = Some(idx);
                    break;
                }
            }
            if chosen.is_some() {
                break;
            }
        }
        if let Some(idx) = chosen {
            dispatch_action(ui, Action::HandCard(idx));
        } else if ui.game.can_pass(HUMAN) {
            dispatch_action(ui, Action::PassTurn);
        } else {
            dispatch_action(ui, Action::CancelSelection);
        }
    }
}
