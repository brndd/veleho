//! Bevy UI: state, input handling, animation timers, and the board/menu views.
//! Everything is drawn with ordinary Bevy UI nodes and generated PNGs so it
//! runs on desktop, WebGL2 browsers and mobile targets alike.

use web_time::{SystemTime, UNIX_EPOCH};

use bevy::input::ButtonInput;
use bevy::picking::hover::{HoverMap, Hovered};
use bevy::picking::pointer::{PointerId, PointerLocation};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::UiScale;
use bevy::ui_widgets::{Activate, Button};
use bevy::window::PrimaryWindow;

use crate::game::*;
use crate::layout::LayoutMetrics;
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
    BlackPair(BlackSpell, [usize; 2]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairSpell {
    Black(BlackSpell),
    Red(RedSpell),
}

impl PairSpell {
    pub fn name(self) -> &'static str {
        match self {
            PairSpell::Black(spell) => spell.name(),
            PairSpell::Red(spell) => spell.name(),
        }
    }

    pub fn color(self) -> PairColor {
        match self {
            PairSpell::Black(_) => PairColor::Black,
            PairSpell::Red(_) => PairColor::Red,
        }
    }

    pub fn is_hostile(self) -> bool {
        matches!(self, PairSpell::Black(_))
    }

    pub fn target_count(self, game: &Game) -> usize {
        match self {
            PairSpell::Black(spell) => game.black_spell_target_count(HUMAN, spell),
            PairSpell::Red(_) => 0,
        }
    }

    pub fn description_for(self, pip_sum: i32) -> String {
        match self {
            PairSpell::Black(spell) => spell.description_for(pip_sum),
            PairSpell::Red(spell) => spell.description_for(pip_sum),
        }
    }

    /// Compact one-line pip-independent caption for the three-spell list.
    pub fn short_hint(self) -> &'static str {
        match self {
            PairSpell::Black(BlackSpell::CursedFireball) => "1–3 DMG · 1 SELF",
            PairSpell::Black(BlackSpell::LesserEvil) => "SELF 1–3 · STRIP + 2",
            PairSpell::Black(BlackSpell::RoguesHeist) => "SELF 1–3 · STEAL",
            PairSpell::Red(RedSpell::FireShield) => "REFLECT +0–2",
            PairSpell::Red(RedSpell::MendingBubble) => "HEAL 3–5 · WARD",
            PairSpell::Red(RedSpell::CourtWard) => "WARD 0–2 · SHIELD",
        }
    }

    /// Whether the spell has legal targets / an available state right now
    /// (the pair's pips do not affect availability).
    pub fn state_available(self, game: &Game) -> bool {
        match self {
            PairSpell::Black(spell) => {
                game.black_spell_targets(HUMAN, spell).len()
                    >= game.black_spell_target_count(HUMAN, spell)
            }
            PairSpell::Red(spell) => game.red_spell_available(HUMAN, spell),
        }
    }

    pub fn available_for_pair(self, game: &Game, pair: [usize; 2]) -> bool {
        match self {
            PairSpell::Black(spell) => game.black_spell_available_for_pair(HUMAN, spell, pair),
            PairSpell::Red(spell) => game.red_spell_available_for_pair(HUMAN, spell, pair),
        }
    }
}

/// Inline pair-selection mode: the chosen 3–7 spell card plus the spell the
/// player is assembling. The partner is picked by clicking a legal card in
/// the hand (ineligible cards are dimmed).
#[derive(Clone, Debug)]
pub struct PairMode {
    pub magic_idx: usize,
    pub spell: PairSpell,
    pub partner: Option<usize>,
}

impl PairMode {
    pub fn color(&self) -> PairColor {
        self.spell.color()
    }

    /// Sorted pair indices once the partner is chosen.
    pub fn pair_indices(&self) -> Option<[usize; 2]> {
        self.partner.map(|p| {
            if self.magic_idx < p {
                [self.magic_idx, p]
            } else {
                [p, self.magic_idx]
            }
        })
    }

    pub fn partner_eligible(&self, game: &Game, idx: usize) -> bool {
        idx != self.magic_idx
            && game
                .pair_info_for_indices(HUMAN, self.color(), [self.magic_idx, idx])
                .is_some()
    }
}

#[derive(Clone, Debug)]
pub enum Overlay {
    Rules { page: usize, from: RulesFrom },
    GameMenu,
    Log,
    DiscardPile,
    OpponentHand { pid: usize },
    JokerSpells { idx: usize },
    Guess { source: PlaySource, target: usize },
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
    ToggleFullscreen,
    OpenLog,
    OpenDiscard,
    OpenOpponentHand(usize),
    CloseOverlay,
    // Hand & turn
    HandCard(usize),
    CancelSelection,
    BeginStoke,
    PlayEight(usize),
    PlayNine(usize),
    PlayTen(usize),
    /// Play a self-cast or global court card (Vow, Windfall, Mercy, Standard).
    PlayCourt(usize),
    ChoosePairSpell(PairSpell),
    FinalizePairSpell,
    ChangePairSpell,
    ClearPairPartner,
    OpenJokerChooser(usize),
    TargetPlayer(usize),
    ChooseJokerCopy(CopySpell),
    Guess(Guess),
    CancelGuess,
    AckReveal,
    ConfirmBottom,
    ChooseWager(usize),
    ChooseSteal(usize),
    ChooseGift(usize),
    CommandDiscard,
    CommandTakeDamage,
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
    /// Inline pair-spell selection (chosen 3–7 + spell + optional partner).
    pub pair_mode: Option<PairMode>,
    pub plan: Option<TargetPlan>,
    pub bottom_selected: Vec<usize>,
    /// True while the human is choosing a card to Stoke this turn.
    pub stoking: bool,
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
    /// Set by `spawn_fx_system` when it creates non-toast FX this frame, so
    /// the end-screen gate waits until the newly spawned animations are seen.
    pub(crate) fx_spawn_guard: bool,
    /// True once the round/match end screen may appear (no presentation or
    /// effect animation is still running).
    pub end_screen_ready: bool,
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
            pair_mode: None,
            plan: None,
            bottom_selected: Vec::new(),
            stoking: false,
            dirty: true,
            ai_timer: 1.0,
            ai_pending_serial: None,
            ai_wait_fx: 0.0,
            shown_game: None,
            presentation: PresentationState::default(),
            pending_fx: Vec::new(),
            pending_sounds: Vec::new(),
            sound_on: true,
            clear_fx: false,
            fx_spawn_guard: false,
            end_screen_ready: false,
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
        self.pair_mode = None;
        self.plan = None;
        self.stoking = false;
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

    /// Resolve any remaining AI turns immediately once the human has fallen.
    /// Returns the number of fast-forwarded turns.
    pub(crate) fn fast_forward_if_player_eliminated(&mut self) -> u32 {
        if !self.game.players[HUMAN].alive
            && self.game.phase != Phase::GameOver
            && self.game.awaiting.is_none()
        {
            self.game.fast_forward_to_round_end()
        } else {
            0
        }
    }

    /// Advance the end-screen gate after animations have been processed.
    /// The modal appears only once the round is over, no AI replay is running,
    /// all queued FX have spawned, and every effect animation has finished.
    pub(crate) fn refresh_end_screen_ready(&mut self, animations_active: bool) {
        let just_spawned = std::mem::take(&mut self.fx_spawn_guard);
        let can_show = self.screen == Screen::Game
            && self.game.phase == Phase::GameOver
            && !self.is_presenting()
            && self.pending_fx.is_empty()
            && !just_spawned
            && !animations_active;
        if can_show != self.end_screen_ready {
            self.end_screen_ready = can_show;
            self.dirty = true;
        }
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

/// Persistent full-viewport board container holding background, UI layer, and FX layer.
#[derive(Component)]
pub struct BoardShell;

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

/// Attach to a card node to show its effect in the hover tooltip.
#[derive(Component, Clone, Copy)]
pub struct CardTooltip {
    pub card: Card,
}

#[derive(Component)]
struct TooltipLayer;

#[derive(Component)]
pub(crate) struct TooltipRoot;

#[derive(Component)]
pub(crate) struct TooltipPart(TooltipPartKind);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TooltipPartKind {
    Title,
    Tagline,
    Body,
}

/// Smooth hover preview for a small card in a rival's hand: while hovered it
/// grows to readable size and rises above its sibling cards (`ZIndex`) without
/// escaping the panel's draw order — so dialogs and overlays still cover it.
#[derive(Component)]
pub struct HoverZoom {
    pub amount: f32,
    /// Full-hover scale factor (1.0 = resting size).
    pub zoom: f32,
    /// Pixels raised at full hover.
    pub lift: f32,
    /// Local ZIndex while the preview is visible.
    pub hover_z: i32,
    /// Local ZIndex at rest.
    pub rest_z: i32,
}

/// Hearthstone-style motion for a full-height hand card: hovering pops it out
/// above the overlapping fan, lifts/enlarges it slightly and spreads the rest
/// of the fan apart so both neighbouring cards stay easy to reach.
#[derive(Component)]
pub struct HandCardMotion {
    pub hover: f32,
    /// -1 for cards left of the hovered one, +1 for cards right of it.
    pub spread: f32,
    pub base_z: i32,
    pub index: usize,
    pub selected: bool,
    /// Vertical lift at rest (selected / pair-mode cards sit higher).
    pub base_lift: f32,
    /// Extra scale at rest (pair lead card is slightly enlarged).
    pub scale_boost: f32,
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

/// Wrapping label that fills 100% of its parent's width.
pub fn label_wrap(
    p: &mut ChildSpawnerCommands,
    text: impl AsRef<str>,
    font: &Handle<Font>,
    size: f32,
    color: Color,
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
            width: Val::Percent(100.0),
            min_width: Val::Px(0.0),
            flex_shrink: 1.0,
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

#[allow(dead_code)]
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

pub fn status_chips(player: &Player, hexed: bool) -> Vec<(String, Color, Color)> {
    let mut chips = Vec::new();
    if !player.alive {
        chips.push((
            "ELIMINATED".to_string(),
            Color::srgba_u8(150, 34, 38, 230),
            Color::srgb_u8(255, 190, 170),
        ));
        return chips;
    }
    if hexed {
        chips.push((
            "HEXED · +1 DMG".to_string(),
            Color::srgba_u8(80, 28, 108, 235),
            Color::srgb_u8(238, 190, 255),
        ));
    }
    if player.ward > 0 {
        chips.push((
            format!("{} WARD", player.ward),
            Color::srgba_u8(26, 92, 118, 230),
            CYAN,
        ));
    }
    if player.fire_shield {
        let label = if player.fire_shield_bonus > 0 {
            format!("FIRE SHIELD +{}", player.fire_shield_bonus)
        } else {
            "FIRE SHIELD".to_string()
        };
        chips.push((
            label,
            Color::srgba_u8(126, 58, 22, 235),
            Color::srgb_u8(255, 206, 138),
        ));
    }
    if player.court_ward {
        chips.push((
            "COURT WARD".to_string(),
            Color::srgba_u8(74, 46, 128, 230),
            Color::srgb_u8(216, 190, 255),
        ));
    }
    chips
}

pub fn spawn_chips(
    p: &mut ChildSpawnerCommands,
    player: &Player,
    hexed: bool,
    show_none: bool,
    font: &Handle<Font>,
) {
    let chips = status_chips(player, hexed);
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
            label(c, &name, font, 11.5, fg);
        });
    }
}

// ---------------------------------------------------------------------------
// Card text helpers
// ---------------------------------------------------------------------------
pub fn card_title(card: Card) -> String {
    if let Some(court) = card.court() {
        return court.name().to_uppercase();
    }
    match card.rank {
        Rank::Ace => "FIREBALL".to_string(),
        Rank::Two => "DUEL".to_string(),
        Rank::Three | Rank::Four | Rank::Five | Rank::Six | Rank::Seven => {
            if card.is_black() {
                "BLACK MAGIC".to_string()
            } else {
                "PROTECTION MAGIC".to_string()
            }
        }
        Rank::Eight => "OCTET WARD".to_string(),
        Rank::Nine => "NINTH WAVE".to_string(),
        Rank::Ten => "RECLAIM".to_string(),
        Rank::Joker => "MASTER VELEHO".to_string(),
        _ => card.name().to_uppercase(),
    }
}

pub fn card_tagline(card: Card) -> String {
    let s = card.strength();
    if let Some(court) = card.court() {
        return format!("Strength {} · {}", s, court.tagline());
    }
    match card.rank {
        Rank::Ace => format!("Strength {} · 2 fire damage", s),
        Rank::Two => format!("Strength {} · Hidden-wager duel", s),
        Rank::Three | Rank::Four | Rank::Five | Rank::Six | Rank::Seven => {
            format!("Strength {} · Invoke pair magic", s)
        }
        Rank::Eight => format!("Strength {} · Gain 3 Ward", s),
        Rank::Nine => format!("Strength {} · Hits every rival", s),
        Rank::Ten => format!("Strength {} · Draw 3, bottom 1", s),
        Rank::Joker => format!("Strength {} · Copies a basic spell", s),
        _ => format!("Strength {}", s),
    }
}

pub fn card_description(card: Card) -> &'static str {
    if let Some(court) = card.court() {
        return court.description();
    }
    match card.rank {
        Rank::Ace => "Deal 2 fire damage to any rival.",
        Rank::Two => "Challenge a rival to a duel: each secretly wagers a card. Higher strength wins; the loser discards their wager and takes 2 fire damage.",
        Rank::Three | Rank::Four | Rank::Five | Rank::Six | Rank::Seven => {
            if card.is_black() {
                "Invoke pair magic: pair with any black non-face card (A through 10) or a Joker for Black Magic. High pips power Cursed Fireball, low pips cut self-cost."
            } else {
                "Invoke pair magic: pair with any red non-face card (A through 10) or a Joker for Protection Magic. Higher pips strengthen Fire Shield, Mending Bubble and Court Ward."
            }
        }
        Rank::Eight => "Gain 3 Ward. Ward absorbs any damage, 1 for 1, from any source — including self-damage costs — until spent.",
        Rank::Nine => "Deal 1 fire damage to every rival — or 2 if only one rival remains. Court Ward cannot stop it; Ward absorbs it.",
        Rank::Ten => "Draw 3 cards, then put 1 card from your hand on the bottom of the deck.",
        Rank::Joker => "Play as a basic spell: Duel, Octet Ward, Ninth Wave, Reclaim or Fireball. Or stand in as a 3-pip partner for any 3–7. Strength 14.",
        _ => "",
    }
}

pub fn copy_blurb(copy: CopySpell) -> &'static str {
    match copy {
        CopySpell::Two => "Challenge a rival to a hidden-wager duel: loser discards their wager and takes 2 fire damage.",
        CopySpell::Eight => "Gain 3 Ward (absorbs any damage, 1 for 1).",
        CopySpell::Nine => "Deal 1 fire damage to every rival — or 2 if only one rival remains.",
        CopySpell::Ten => "Draw 3 cards, then put 1 card from your hand on the bottom of the deck.",
        CopySpell::Ace => "Deal 2 fire damage to any rival.",
    }
}

/// Primary button caption for a self-cast or global court card.
pub fn court_action_label(court: CourtCard) -> &'static str {
    match court {
        CourtCard::JackOfHearts => "INVOKE JACK'S VOW · HEAL 2 + 2 WARD",
        CourtCard::QueenOfHearts => "CALL QUEEN'S MERCY · HEAL 5 + 1 EACH",
        CourtCard::JackOfDiamonds => "CAST JACK'S WINDFALL · DRAW 2",
        CourtCard::KingOfClubs => "RAISE KING'S STANDARD · RALLY",
        _ => "PLAY COURT CARD",
    }
}

/// Short reminder under a court card's primary button.
pub fn court_action_hint(court: CourtCard) -> &'static str {
    match court {
        CourtCard::JackOfHearts => "Restore 2 HP and gain 2 Ward.",
        CourtCard::QueenOfHearts => "You restore 5 HP; every living rival restores 1 HP.",
        CourtCard::JackOfDiamonds => "Draw 2 cards; the deck may rise in stakes.",
        CourtCard::KingOfClubs => "1 fire damage to each rival; gain 1 Ward for each struck.",
        _ => "",
    }
}

/// Target-prompt verb for a targeted court card.
pub fn court_target_verb(court: CourtCard) -> &'static str {
    match court {
        CourtCard::JackOfSpades => "GUESS",
        CourtCard::QueenOfDiamonds => "PEEK AT",
        CourtCard::QueenOfClubs => "COMMAND",
        CourtCard::KingOfSpades => "HEX",
        CourtCard::KingOfHearts => "GIFT WITH",
        CourtCard::KingOfDiamonds => "RANSOM FROM",
        CourtCard::JackOfClubs => "SHAKEDOWN",
        _ => "TARGET",
    }
}

// ---------------------------------------------------------------------------
// Startup & systems
// ---------------------------------------------------------------------------
fn load_font(asset_server: &AssetServer, name: &str) -> Handle<Font> {
    asset_server.load(format!("fonts/{name}"))
}

pub fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut ui: ResMut<UiState>,
    layout: Res<LayoutMetrics>,
    mut scale: ResMut<UiScale>,
) {
    commands.spawn(Camera2d);
    scale.0 = layout.ui_scale;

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
    let tooltip_title_font = fonts.heading_bold.clone();
    let tooltip_tagline_font = fonts.body_italic.clone();
    let tooltip_body_font = fonts.body_semibold.clone();
    commands.insert_resource(fonts);
    commands.insert_resource(art);
    commands.insert_resource(Sfx::load(&asset_server));
    ui.sync_visuals_to_game();
    ui.clear_fx = false;

    let (bg_l, bg_t, bg_w, bg_h) = layout.board_bg_cover();

    // Persistent shell: full-viewport cover background, rebuilt screen layer and persistent FX layer.
    commands
        .spawn((
            UiRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(3, 5, 9)),
        ))
        .with_children(|root| {
            root.spawn((
                BoardShell,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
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
                    abs(bg_l, bg_t, bg_w, bg_h),
                    Pickable::IGNORE,
                ));
                board.spawn((
                    RebuildLayer,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                ));
                board.spawn((
                    presentation::FxLayer,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                board
                    .spawn((
                        TooltipLayer,
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            top: Val::Px(0.0),
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        GlobalZIndex(1000),
                        Pickable::IGNORE,
                    ))
                    .with_children(|layer| {
                        layer
                            .spawn((
                                TooltipRoot,
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(0.0),
                                    width: Val::Px(340.0),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(4.0),
                                    padding: UiRect::px(12.0, 12.0, 10.0, 10.0),
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(10.0)),
                                    overflow: Overflow::clip(),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba_u8(8, 14, 24, 250)),
                                BorderColor::all(Color::srgba_u8(188, 146, 74, 225)),
                                Visibility::Hidden,
                                GlobalZIndex(1001),
                                Pickable::IGNORE,
                            ))
                            .with_children(|tip| {
                                tip.spawn((
                                    TooltipPart(TooltipPartKind::Title),
                                    Text::new(""),
                                    TextFont {
                                        font: tooltip_title_font.into(),
                                        font_size: FontSize::Px(readable_size(11.8)),
                                        ..default()
                                    },
                                    TextColor(GOLD_BRIGHT),
                                    TextLayout::justify(Justify::Left),
                                    Node {
                                        width: Val::Percent(100.0),
                                        flex_shrink: 0.0,
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ));
                                tip.spawn((
                                    TooltipPart(TooltipPartKind::Tagline),
                                    Text::new(""),
                                    TextFont {
                                        font: tooltip_tagline_font.into(),
                                        font_size: FontSize::Px(readable_size(9.8)),
                                        ..default()
                                    },
                                    TextColor(CYAN),
                                    TextLayout::justify(Justify::Left),
                                    Node {
                                        width: Val::Percent(100.0),
                                        flex_shrink: 0.0,
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ));
                                tip.spawn((
                                    TooltipPart(TooltipPartKind::Body),
                                    Text::new(""),
                                    TextFont {
                                        font: tooltip_body_font.into(),
                                        font_size: FontSize::Px(readable_size(11.2)),
                                        ..default()
                                    },
                                    TextColor(BONE),
                                    TextLayout::justify(Justify::Left),
                                    Node {
                                        width: Val::Percent(100.0),
                                        min_width: Val::Px(0.0),
                                        flex_shrink: 0.0,
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ));
                            });
                    });
            });
        });
}

pub fn update_ui_scale(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut scale: ResMut<UiScale>,
    mut layout: ResMut<LayoutMetrics>,
    mut bg_q: Query<&mut Node, With<BoardTint>>,
    mut ui: ResMut<UiState>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let next = LayoutMetrics::from_window(window.width(), window.height());
    if layout.needs_rebuild(&next) {
        *layout = next;
        scale.0 = next.ui_scale;
        let (l, t, w, h) = next.board_bg_cover();
        for mut node in &mut bg_q {
            node.left = Val::Px(l);
            node.top = Val::Px(t);
            node.width = Val::Px(w);
            node.height = Val::Px(h);
        }
        ui.dirty = true;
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

/// Shows a tooltip with the hovered (mouse) or pressed (touch) card's effect
/// next to the pointer.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn update_card_tooltip(
    windows: Query<&Window, With<PrimaryWindow>>,
    layout: Res<LayoutMetrics>,
    scale: Res<UiScale>,
    hover_map: Option<Res<HoverMap>>,
    pointers: Query<(&PointerId, &PointerLocation)>,
    parents: Query<&ChildOf>,
    tooltip_nodes: Query<(Entity, &CardTooltip)>,
    hovered: Query<(&Hovered, &CardTooltip)>,
    mut root_q: Query<(&mut Node, &mut Visibility), With<TooltipRoot>>,
    mut parts_q: Query<(&TooltipPart, &mut Text)>,
) {
    let Ok((mut root, mut visibility)) = root_q.single_mut() else {
        return;
    };
    let mut card = hovered
        .iter()
        .find_map(|(hovered, tooltip)| hovered.get().then_some(tooltip.card));
    let mut touch_pos: Option<Vec2> = None;

    // Touchscreens have no persistent hover, so show the tooltip while a
    // touch pointer is held on a card (or one of its descendants).
    if card.is_none() {
        if let Some(hover_map) = hover_map.as_ref() {
            'touch: for (pointer_id, hits) in hover_map.iter() {
                if !pointer_id.is_touch() {
                    continue;
                }
                for &entity in hits.keys() {
                    let mut current = Some(entity);
                    let mut depth = 0;
                    while let Some(node_entity) = current {
                        if let Ok((_, tooltip)) = tooltip_nodes.get(node_entity) {
                            card = Some(tooltip.card);
                            if let Some((_, location)) =
                                pointers.iter().find(|(id, _)| **id == *pointer_id)
                            {
                                touch_pos = location.location().map(|l| l.position);
                            }
                            break 'touch;
                        }
                        current = parents.get(node_entity).ok().map(ChildOf::parent);
                        depth += 1;
                        if depth > 32 {
                            break;
                        }
                    }
                }
            }
        }
    }

    let Some(card) = card else {
        *visibility = Visibility::Hidden;
        return;
    };
    let cursor = if let Some(pos) = touch_pos {
        pos
    } else {
        let Ok(window) = windows.single() else {
            *visibility = Visibility::Hidden;
            return;
        };
        let Some(cursor) = window.cursor_position() else {
            *visibility = Visibility::Hidden;
            return;
        };
        cursor
    };

    for (part, mut text) in &mut parts_q {
        let value = match part.0 {
            TooltipPartKind::Title => card.name(),
            TooltipPartKind::Tagline => card_tagline(card),
            TooltipPartKind::Body => card_description(card).to_string(),
        };
        if **text != value {
            **text = value;
        }
    }

    let width = (layout.board_w - 24.0).clamp(220.0, 360.0);
    let width_val = Val::Px(width);
    if root.width != width_val {
        root.width = width_val;
    }
    let cursor_ui = cursor / scale.0.max(0.01);
    let offset = 16.0;
    let margin = 8.0;
    let mut x = cursor_ui.x + offset;
    if x + width > layout.board_w - margin {
        x = cursor_ui.x - offset - width;
    }
    x = x.clamp(margin, (layout.board_w - width - margin).max(margin));
    let estimated_h = 230.0_f32.min((layout.board_h - margin * 2.0).max(0.0));
    let mut y = cursor_ui.y + offset;
    if y + estimated_h > layout.board_h - margin {
        y = cursor_ui.y - offset - estimated_h;
    }
    y = y.clamp(margin, (layout.board_h - estimated_h - margin).max(margin));
    let left = Val::Px(x);
    let top = Val::Px(y);
    if root.left != left {
        root.left = left;
    }
    if root.top != top {
        root.top = top;
    }
    if *visibility != Visibility::Inherited {
        *visibility = Visibility::Inherited;
    }
}

/// How far the hovered hand card lifts clear of the fan.
const HAND_HOVER_LIFT: f32 = 28.0;
/// Extra scale applied to the hovered hand card.
const HAND_HOVER_SCALE: f32 = 0.08;
/// Sideways spread applied to the cards on either side of the hovered card.
const HAND_FAN_SPREAD: f32 = 12.0;

/// Direction a card shifts while another card is hovered: cards to the left
/// slide left, cards to the right slide right, and the hovered card stays put
/// horizontally. This opens both neighbour edges so the pointer can move onto
/// them without fighting the raised card.
fn hand_spread_direction(index: usize, hovered: Option<usize>) -> f32 {
    match hovered {
        Some(h) if index < h => -1.0,
        Some(h) if index > h => 1.0,
        _ => 0.0,
    }
}

/// Animate hand cards toward their hover target: the hovered card rises above
/// the fan (higher `ZIndex`), lifts and scales up, while cards on either side
/// spread slightly outward so neighbouring cards remain exposed and clickable.
pub fn animate_hand_cards(
    time: Res<Time>,
    mut q: Query<(&Hovered, &mut HandCardMotion, &mut UiTransform, &mut ZIndex)>,
) {
    let dt = time.delta_secs();
    let k = 1.0 - (-dt * 17.0).exp();
    let hovered_index = q
        .iter()
        .find_map(|(hovered, motion, _, _)| hovered.get().then_some(motion.index));
    for (hovered, mut motion, mut tr, mut z) in &mut q {
        let target = if hovered.get() { 1.0 } else { 0.0 };
        motion.hover += (target - motion.hover) * k;
        if (target - motion.hover).abs() < 0.004 {
            motion.hover = target;
        }
        let spread_target = hand_spread_direction(motion.index, hovered_index);
        motion.spread += (spread_target - motion.spread) * k;
        if (spread_target - motion.spread).abs() < 0.004 {
            motion.spread = spread_target;
        }
        let h = motion.hover;
        // Selected cards peek above the fan; the chosen pair spell card lifts
        // further and grows slightly so the pair lead is unmistakable. Hovered
        // cards still lift and enlarge further so the full face is readable.
        tr.translation = Val2::px(
            HAND_FAN_SPREAD * motion.spread,
            -(motion.base_lift + HAND_HOVER_LIFT * h),
        );
        tr.scale = Vec2::splat(1.0 + motion.scale_boost + HAND_HOVER_SCALE * h);
        z.0 = if hovered.get() || h > 0.04 {
            90 + motion.base_z
        } else if motion.selected {
            70 + motion.base_z
        } else {
            motion.base_z
        };
    }
}

/// Animate small opponent-hand cards: hovering enlarges the card smoothly
/// into a readable preview and raises it above the rest of the board.
pub fn animate_hover_zoom(
    time: Res<Time>,
    mut q: Query<(&Hovered, &mut HoverZoom, &mut UiTransform, &mut ZIndex)>,
) {
    let dt = time.delta_secs();
    let k = 1.0 - (-dt * 18.0).exp();
    for (hovered, mut zoom, mut tr, mut z) in &mut q {
        let target = if hovered.get() { 1.0 } else { 0.0 };
        zoom.amount += (target - zoom.amount) * k;
        if (target - zoom.amount).abs() < 0.004 {
            zoom.amount = target;
        }
        let a = zoom.amount;
        tr.scale = Vec2::splat(1.0 + (zoom.zoom - 1.0) * a);
        tr.translation = Val2::px(0.0, -zoom.lift * a);
        // Local ZIndex only: the enlarged card sits above its sibling cards in
        // the same hand row, but stays inside the panel's stacking context so
        // modals, backdrops and the FX layer still draw over it.
        z.0 = if a > 0.02 { zoom.hover_z } else { zoom.rest_z };
    }
}

fn target_kind_for_card(card: Card) -> Option<TargetKind> {
    if let Some(court) = card.court() {
        return court.target_kind();
    }
    match card.rank {
        Rank::Two => Some(TargetKind::Duel),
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
        || ui.stoking
        || game.current != HUMAN
        || game.phase != Phase::HumanTurn
    {
        return TargetView::default();
    }
    if let Some(plan) = &ui.plan {
        let all: Vec<usize> = match &plan.source {
            PlaySource::BlackPair(spell, _) => game.black_spell_targets(HUMAN, *spell),
            PlaySource::JokerCopy { copy, .. } => match copy.target_kind() {
                Some(kind) => game.valid_targets(HUMAN, kind),
                None => Vec::new(),
            },
            PlaySource::Card(_) => game.valid_targets(HUMAN, plan.kind),
        };
        let candidates: Vec<usize> = all
            .into_iter()
            .filter(|p| !plan.chosen.contains(p))
            .collect();
        return TargetView {
            candidates,
            chosen: plan.chosen.clone(),
            need: plan.need,
        };
    }
    if let Some(pair) = &ui.pair_mode {
        if let (Some(_), PairSpell::Black(spell)) = (pair.pair_indices(), pair.spell) {
            return TargetView {
                candidates: game.black_spell_targets(HUMAN, spell),
                chosen: Vec::new(),
                need: game.black_spell_target_count(HUMAN, spell),
            };
        }
        return TargetView::default();
    }
    if let Some(idx) = ui.selected_card {
        if let Some(card) = game.players[HUMAN].hand.get(idx).copied() {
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
    ui.pair_mode = None;
    ui.plan = None;
    ui.bottom_selected.clear();
    ui.stoking = false;
    ui.overlay = None;
    ui.ai_pending_serial = None;
    ui.dirty = true;
}

fn open_guess_for_target(ui: &mut UiState, source: PlaySource, target: usize) {
    ui.overlay = Some(Overlay::Guess { source, target });
    ui.dirty = true;
}

fn execute_plan(ui: &mut UiState, plan: TargetPlan) {
    let target = plan.chosen.first().copied();
    match plan.source {
        PlaySource::BlackPair(spell, pair) => {
            ui.game.play_black_pair(HUMAN, spell, &plan.chosen, pair);
            after_engine(ui);
        }
        PlaySource::JokerCopy { idx, copy } => match (copy.target_kind(), target) {
            (Some(_), Some(t)) => {
                ui.game.play_joker_copy(HUMAN, idx, copy, Some(t));
                after_engine(ui);
            }
            _ => {}
        },
        PlaySource::Card(_) => {}
    }
}

fn selected_ready(ui: &UiState, idx: usize) -> bool {
    ui.selected_card == Some(idx)
        && ui.pair_mode.is_none()
        && ui.game.phase == Phase::HumanTurn
        && ui.game.current == HUMAN
        && ui.game.awaiting.is_none()
        && ui.overlay.is_none()
        && idx < ui.game.players[HUMAN].hand.len()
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
            | Action::OpenOpponentHand(_)
            | Action::CloseOverlay
            | Action::ToggleSound
            | Action::ToggleFullscreen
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
    // Keep the animated log slice to the player's own action; any remaining
    // rival turns after the player falls are fast-forwarded into the chronicle.
    let new_logs: Vec<LogEntry> = if ui.game.log.len() > start_log {
        ui.game.log[start_log..].to_vec()
    } else {
        Vec::new()
    };
    ui.fast_forward_if_player_eliminated();
    // If that action (directly or via fast-forward) finished the round, bank
    // the round win and see whether the match has been decided.
    ui.record_round_if_needed();

    if matches!(action, Action::ToggleSound) {
        if ui.sound_on {
            ui.pending_sounds.push((SfxCue::Click, 0.0));
        }
        return;
    }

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
            | Action::OpenOpponentHand(_) => SfxCue::Page,
            Action::Guess(_) => SfxCue::Guess,
            Action::ChooseJokerCopy(_) | Action::OpenJokerChooser(_) => SfxCue::Joker,
            Action::ChoosePairSpell(_) | Action::FinalizePairSpell => SfxCue::Spell,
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
        Action::Quit => {}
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
            if ui.screen == Screen::Game && ui.overlay.is_none() && ui.game.awaiting.is_none() {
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
        Action::ToggleFullscreen => {}
        Action::OpenLog => {
            if ui.screen == Screen::Game {
                ui.overlay = Some(Overlay::Log);
                ui.dirty = true;
            }
        }
        Action::OpenDiscard => {
            if ui.screen == Screen::Game && ui.overlay.is_none() {
                ui.overlay = Some(Overlay::DiscardPile);
                ui.dirty = true;
            }
        }
        Action::OpenOpponentHand(pid) => {
            if ui.screen == Screen::Game
                && ui.overlay.is_none()
                && pid != HUMAN
                && pid < ui.view().players.len()
                && ui.view().players[pid].alive
            {
                ui.overlay = Some(Overlay::OpponentHand { pid });
                ui.dirty = true;
            }
        }
        Action::CloseOverlay => {
            ui.overlay = None;
            ui.dirty = true;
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
            if ui.stoking {
                if ui.screen == Screen::Game
                    && ui.overlay.is_none()
                    && ui.plan.is_none()
                    && ui.game.awaiting.is_none()
                    && ui.game.phase == Phase::HumanTurn
                    && ui.game.current == HUMAN
                    && !ui.game.players[HUMAN].stoked_this_turn
                    && ui
                        .game
                        .players[HUMAN]
                        .hand
                        .get(idx)
                        .map(|c| !c.is_cursed_queen())
                        .unwrap_or(false)
                {
                    ui.game.play_stoke(HUMAN, idx);
                    after_engine(ui);
                }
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
            if let Some(pair) = ui.pair_mode.clone() {
                if pair.magic_idx == idx {
                    // Clicking the lifted pair card again cancels the pair
                    // selection and deselects it.
                    ui.clear_selection();
                    ui.dirty = true;
                } else if pair.partner == Some(idx) {
                    // Clicking the chosen partner again deselects only it.
                    if let Some(mode) = ui.pair_mode.as_mut() {
                        mode.partner = None;
                    }
                    ui.dirty = true;
                } else if pair.partner_eligible(&ui.game, idx) {
                    if let Some(mode) = ui.pair_mode.as_mut() {
                        mode.partner = Some(idx);
                    }
                    ui.dirty = true;
                }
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
        Action::BeginStoke => {
            let player = &ui.game.players[HUMAN];
            if ui.screen == Screen::Game
                && ui.overlay.is_none()
                && ui.plan.is_none()
                && ui.game.awaiting.is_none()
                && ui.game.phase == Phase::HumanTurn
                && ui.game.current == HUMAN
                && player.alive
                && !player.stoked_this_turn
                && player.hand.iter().any(|c| !c.is_cursed_queen())
            {
                ui.clear_selection();
                ui.stoking = true;
                ui.dirty = true;
            }
        }
        Action::PlayEight(idx) => {
            if selected_ready(ui, idx)
                && ui.game.players[HUMAN]
                    .hand
                    .get(idx)
                    .map(|c| c.rank == Rank::Eight)
                    .unwrap_or(false)
            {
                ui.game.play_eight(HUMAN, idx);
                after_engine(ui);
            }
        }
        Action::PlayNine(idx) => {
            if selected_ready(ui, idx)
                && ui.game.players[HUMAN]
                    .hand
                    .get(idx)
                    .map(|c| c.rank == Rank::Nine)
                    .unwrap_or(false)
            {
                ui.game.play_nine(HUMAN, idx);
                after_engine(ui);
            }
        }
        Action::PlayTen(idx) => {
            if selected_ready(ui, idx)
                && ui.game.players[HUMAN]
                    .hand
                    .get(idx)
                    .map(|c| c.rank == Rank::Ten)
                    .unwrap_or(false)
            {
                ui.game.play_ten(HUMAN, idx);
                after_engine(ui);
            }
        }
        Action::PlayCourt(idx) => {
            if selected_ready(ui, idx) {
                let playable_self = ui.game.players[HUMAN]
                    .hand
                    .get(idx)
                    .and_then(|c| c.court())
                    .map(|court| court.target_kind().is_none() && court != CourtCard::QueenOfSpades)
                    .unwrap_or(false);
                if playable_self {
                    ui.game.play_court(HUMAN, idx, None, None);
                    after_engine(ui);
                }
            }
        }
        Action::ChoosePairSpell(spell) => {
            if ui.game.phase == Phase::HumanTurn
                && ui.game.current == HUMAN
                && ui.overlay.is_none()
                && ui.game.awaiting.is_none()
                && ui.plan.is_none()
                && ui.pair_mode.is_none()
            {
                if let Some(idx) = ui.selected_card {
                    if let Some(card) = ui.game.players[HUMAN].hand.get(idx).copied() {
                        let has_partner = ui
                            .game
                            .pair_infos_for(HUMAN, spell.color())
                            .iter()
                            .any(|info| info.indices.contains(&idx));
                        if card.magic_color() == Some(spell.color())
                            && has_partner
                            && spell.state_available(&ui.game)
                        {
                            ui.pair_mode = Some(PairMode {
                                magic_idx: idx,
                                spell,
                                partner: None,
                            });
                            ui.dirty = true;
                        }
                    }
                }
            }
        }
        Action::FinalizePairSpell => {
            if let Some(pair) = ui.pair_mode.clone() {
                if let Some(cards) = pair.pair_indices() {
                    let valid = ui
                        .game
                        .pair_info_for_indices(HUMAN, pair.color(), cards)
                        .is_some()
                        && pair.spell.available_for_pair(&ui.game, cards);
                    if valid {
                        match pair.spell {
                            PairSpell::Black(spell) => {
                                let need = pair.spell.target_count(&ui.game);
                                ui.pair_mode = None;
                                ui.selected_card = None;
                                ui.plan = Some(TargetPlan {
                                    source: PlaySource::BlackPair(spell, cards),
                                    kind: TargetKind::BlackMagic,
                                    need,
                                    chosen: Vec::new(),
                                });
                                ui.dirty = true;
                            }
                            PairSpell::Red(spell) => {
                                ui.game.play_red_pair(HUMAN, spell, cards);
                                after_engine(ui);
                            }
                        }
                    }
                }
            }
        }
        Action::ChangePairSpell => {
            if let Some(pair) = ui.pair_mode.take() {
                ui.selected_card = Some(pair.magic_idx);
                ui.plan = None;
                ui.dirty = true;
            }
        }
        Action::ClearPairPartner => {
            if let Some(mode) = ui.pair_mode.as_mut() {
                if mode.partner.take().is_some() {
                    ui.dirty = true;
                }
            }
        }
        Action::OpenJokerChooser(idx) => {
            if selected_ready(ui, idx)
                && ui.game.players[HUMAN]
                    .hand
                    .get(idx)
                    .map(|c| c.is_joker())
                    .unwrap_or(false)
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
            if let Some(pair) = ui.pair_mode.clone() {
                if let (Some(cards), PairSpell::Black(spell)) = (pair.pair_indices(), pair.spell) {
                    let allowed = ui
                        .game
                        .pair_info_for_indices(HUMAN, pair.color(), cards)
                        .is_some()
                        && ui.game.black_spell_targets(HUMAN, spell).contains(&pid)
                        && ui.game.black_spell_available_for_pair(HUMAN, spell, cards);
                    if allowed {
                        let need = pair.spell.target_count(&ui.game);
                        let plan = TargetPlan {
                            source: PlaySource::BlackPair(spell, cards),
                            kind: TargetKind::BlackMagic,
                            need,
                            chosen: vec![pid],
                        };
                        ui.pair_mode = None;
                        ui.selected_card = None;
                        if need <= 1 {
                            ui.plan = None;
                            execute_plan(ui, plan);
                        } else {
                            // Clicking the first target of a two-target spell
                            // starts target selection with that target chosen.
                            ui.plan = Some(plan);
                            ui.dirty = true;
                        }
                    }
                }
                return;
            }
            if let Some(mut plan) = ui.plan.clone() {
                if let Some(pos) = plan.chosen.iter().position(|&p| p == pid) {
                    plan.chosen.remove(pos);
                    ui.plan = Some(plan);
                    ui.dirty = true;
                    return;
                }
                let allowed = match &plan.source {
                    PlaySource::BlackPair(spell, _) => {
                        ui.game.black_spell_targets(HUMAN, *spell).contains(&pid)
                    }
                    PlaySource::JokerCopy { copy, .. } => copy
                        .target_kind()
                        .map(|k| ui.game.target_allowed(HUMAN, pid, k))
                        .unwrap_or(false),
                    PlaySource::Card(_) => ui.game.target_allowed(HUMAN, pid, plan.kind),
                };
                if !allowed {
                    return;
                }
                if matches!(plan.source, PlaySource::JokerCopy { .. }) {
                    // Joker copies only basic spells; its targets resolve
                    // directly once enough have been chosen.
                    plan.chosen.push(pid);
                    if plan.chosen.len() >= plan.need {
                        ui.plan = None;
                        execute_plan(ui, plan);
                    } else {
                        ui.plan = Some(plan);
                        ui.dirty = true;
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
                let Some(card) = ui.game.players[HUMAN].hand.get(idx).copied() else {
                    return;
                };
                let Some(kind) = target_kind_for_card(card) else {
                    return;
                };
                if !ui.game.target_allowed(HUMAN, pid, kind) {
                    return;
                }
                if card.court() == Some(CourtCard::JackOfSpades) {
                    open_guess_for_target(ui, PlaySource::Card(idx), pid);
                } else if card.court().is_some() {
                    ui.game.play_court(HUMAN, idx, Some(pid), None);
                    after_engine(ui);
                } else {
                    match card.rank {
                        Rank::Two => {
                            ui.game.play_two(HUMAN, idx, pid);
                            after_engine(ui);
                        }
                        Rank::Ace => {
                            ui.game.play_ace(HUMAN, idx, pid);
                            after_engine(ui);
                        }
                        _ => {}
                    }
                }
            }
        }
        Action::ChooseJokerCopy(copy) => {
            if let Some(Overlay::JokerSpells { idx }) = ui.overlay.clone() {
                let hand = &ui.game.players[HUMAN].hand;
                if hand.get(idx).map(|c| c.is_joker()).unwrap_or(false) {
                    let blocked = match copy {
                        CopySpell::Two => {
                            hand.len() < 2
                                || ui.game.valid_targets(HUMAN, TargetKind::Duel).is_empty()
                        }
                        CopySpell::Ace => ui.game.valid_targets(HUMAN, TargetKind::Fireball).is_empty(),
                        _ => false,
                    };
                    if blocked {
                        return;
                    }
                    ui.overlay = None;
                    match copy.target_kind() {
                        None => {
                            ui.game.play_joker_copy(HUMAN, idx, copy, None);
                            after_engine(ui);
                        }
                        Some(kind) => {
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
            if let Some(Overlay::Guess { source, target }) = ui.overlay.clone() {
                ui.overlay = None;
                if let PlaySource::Card(idx) = source {
                    ui.game.play_court(HUMAN, idx, Some(target), Some(guess));
                    after_engine(ui);
                }
            }
        }
        Action::CancelGuess => {
            if matches!(&ui.overlay, Some(Overlay::Guess { .. })) {
                ui.overlay = None;
                ui.dirty = true;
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
                if picks.len() == count && picks.iter().all(|&i| i < ui.game.players[HUMAN].hand.len())
                {
                    ui.bottom_selected.clear();
                    ui.game.submit_bottom(&picks);
                    after_engine(ui);
                }
            }
        }
        Action::ChooseWager(idx) => {
            if matches!(&ui.game.awaiting, Some(Await::Wager { .. }))
                && idx < ui.game.players[HUMAN].hand.len()
            {
                ui.game.submit_wager(idx);
                after_engine(ui);
            }
        }
        Action::ChooseSteal(idx) => {
            if let Some(Await::Steal { cards, .. }) = &ui.game.awaiting {
                if idx < cards.len() {
                    ui.game.submit_steal(idx);
                    after_engine(ui);
                }
            }
        }
        Action::ChooseGift(idx) => {
            if matches!(&ui.game.awaiting, Some(Await::KingGift { .. }))
                && idx < ui.game.players[HUMAN].hand.len()
            {
                ui.game.submit_king_gift(idx);
                after_engine(ui);
            }
        }
        Action::CommandDiscard => {
            if matches!(&ui.game.awaiting, Some(Await::Command { .. })) {
                ui.game.submit_command_discard();
                after_engine(ui);
            }
        }
        Action::CommandTakeDamage => {
            if matches!(&ui.game.awaiting, Some(Await::Command { .. })) {
                ui.game.submit_command_take_damage();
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

/// Native Android/iOS windows are already fullscreen; the menu toggle is for
/// browsers and desktop windows where fullscreen can be entered/left at will.
pub(crate) fn fullscreen_button_supported() -> bool {
    !cfg!(any(target_os = "android", target_os = "ios"))
}

#[cfg(target_arch = "wasm32")]
fn web_toggle_fullscreen() {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(value) = js_sys::Reflect::get(
        &window,
        &wasm_bindgen::JsValue::from_str("velehoToggleFullscreen"),
    ) else {
        return;
    };
    if let Ok(func) = value.dyn_into::<js_sys::Function>() {
        let _ = func.call0(&window);
    }
}

fn toggle_fullscreen(windows: &mut Query<&mut Window, With<PrimaryWindow>>) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = windows;
        web_toggle_fullscreen();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if let Ok(mut window) = windows.single_mut() {
            window.mode = match window.mode {
                bevy::window::WindowMode::Windowed => {
                    bevy::window::WindowMode::BorderlessFullscreen(
                        bevy::window::MonitorSelection::Current,
                    )
                }
                _ => bevy::window::WindowMode::Windowed,
            };
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let _ = windows;
    }
}

pub fn on_button_activate(
    activate: On<Activate>,
    buttons: Query<&ActionButton>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut ui: ResMut<UiState>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    let action = button.0.clone();
    if matches!(action, Action::ToggleFullscreen) {
        toggle_fullscreen(&mut windows);
        if ui.sound_on {
            ui.pending_sounds.push((SfxCue::Click, 0.0));
        }
        return;
    }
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
        Some(Overlay::GameMenu)
        | Some(Overlay::Log)
        | Some(Overlay::DiscardPile)
        | Some(Overlay::OpponentHand { .. }) => {
            ui.overlay = None;
            ui.pending_sounds.push((SfxCue::Page, 0.0));
            ui.dirty = true;
        }
        Some(Overlay::JokerSpells { .. }) | Some(Overlay::Guess { .. }) => {
            ui.overlay = None;
            ui.dirty = true;
        }
        None => {
            if ui.plan.is_some()
                || ui.selected_card.is_some()
                || ui.pair_mode.is_some()
                || ui.stoking
            {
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
            1 => 1.65, // Morvan: bold, quick to act
            2 => 2.05, // Selene: patient
            _ => 1.55, // Azrael: unpredictable
        };
        presentation::announce_ai_turn(&mut ui, pid);
    }
    ui.ai_timer -= time.delta_secs();
    if ui.ai_timer <= 0.0 {
        ui.ai_pending_serial = None;
        take_ai_turn_and_present(&mut ui);
    }
}

/// Run one CPU turn, fast-forward the rest of the round if that turn eliminates
/// the player, bank the result, and start replaying the CPU's own action.
pub(crate) fn take_ai_turn_and_present(ui: &mut UiState) {
    let before = ui.game.clone();
    let start_log = before.log.len();
    ui.game.begin_log_capture();
    ui.game.ai_take_turn();
    let snaps = ui.game.take_log_capture();
    let logs: Vec<LogEntry> = if ui.game.log.len() > start_log {
        ui.game.log[start_log..].to_vec()
    } else {
        Vec::new()
    };
    ui.fast_forward_if_player_eliminated();
    ui.record_round_if_needed();
    ui.selected_card = None;
    ui.pair_mode = None;
    ui.plan = None;
    ui.bottom_selected.clear();
    presentation::begin_ai_presentation(ui, before, &logs, &snaps);
}

/// Gate the round/match summary until all queued and active effect FX have
/// finished animating, so a winning spell is never cut off by the end modal.
pub fn end_screen_gate_system(
    mut ui: ResMut<UiState>,
    fx: Query<(), With<presentation::FxAnim>>,
) {
    let animations_active = !fx.is_empty();
    ui.refresh_end_screen_ready(animations_active);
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
    layout: Res<LayoutMetrics>,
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
    let layout_ref: &LayoutMetrics = &layout;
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
                spawn_menu(board, fonts_ref, art_ref, ui_ref, layout_ref);
            }
            Screen::Game => {
                spawn_game(board, fonts_ref, art_ref, ui_ref, layout_ref);
            }
        }
        overlays::spawn_overlays(board, fonts_ref, art_ref, ui_ref, layout_ref);
    });
}

// ---------------------------------------------------------------------------
// MAIN MENU
// ---------------------------------------------------------------------------
fn spawn_menu(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    _ui: &UiState,
    layout: &LayoutMetrics,
) {
    let compact = layout.is_compact();
    let portrait = layout.is_portrait();

    // Full-viewport dark veil for contrast.
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(Color::srgba_u8(3, 6, 12, 152)),
    ));

    let title_size = if compact {
        62.0
    } else if portrait {
        56.0
    } else {
        108.0
    };
    let subtitle_size = if compact {
        12.5
    } else if portrait {
        12.0
    } else {
        17.5
    };
    let (card_w, card_h, col_w) = if compact {
        (92.0, 129.0, 134.0)
    } else if portrait {
        (84.0, 118.0, 150.0)
    } else {
        (148.0, 207.0, 188.0)
    };
    let (btn_h, start_w, rules_w, quit_w, btn_font) = if compact {
        (48.0, 286.0, 194.0, 108.0, 15.5)
    } else if portrait {
        (52.0, 280.0, 210.0, 112.0, 16.0)
    } else {
        (62.0, 380.0, 240.0, 134.0, 21.0)
    };
    let fullscreen_w = if compact {
        164.0
    } else if portrait {
        180.0
    } else {
        190.0
    };

    // Centered vertical flex column filling the viewport.
    p.spawn(Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|outer| {
        outer
            .spawn(Node {
                width: Val::Px(layout.content_w),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceEvenly,
                padding: UiRect::px(layout.pad_x, layout.pad_x, layout.pad_y * 1.5, layout.pad_y * 1.5),
                row_gap: Val::Px(if compact { 6.0 } else { 12.0 }),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|col| {
                // Title + subtitle block with warm backdrop halo.
                col.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(if compact { 2.0 } else { 6.0 }),
                        padding: UiRect::px(
                            if compact { 28.0 } else { 54.0 },
                            if compact { 28.0 } else { 54.0 },
                            if compact { 8.0 } else { 16.0 },
                            if compact { 10.0 } else { 18.0 },
                        ),
                        border_radius: BorderRadius::all(Val::Px(if compact { 44.0 } else { 90.0 })),
                        ..default()
                    },
                    BackgroundColor(Color::srgba_u8(10, 14, 24, 128)),
                ))
                .with_children(|head| {
                    head.spawn((
                        Text::new("VELEHO 3.0"),
                        TextFont {
                            font: f.title_black.clone().into(),
                            font_size: FontSize::Px(title_size),
                            ..default()
                        },
                        TextColor(GOLD_BRIGHT),
                        TextLayout::justify(Justify::Center),
                        TextShadow {
                            offset: Vec2::new(4.0, 6.0),
                            color: Color::srgba_u8(0, 0, 0, 185),
                        },
                    ));
                    label_wrap(
                        head,
                        if portrait {
                            "UNIQUE COURT · HIDDEN WAGERS · RISING STAKES"
                        } else {
                            "TWELVE UNIQUE COURT CARDS  ·  HIDDEN WAGERS  ·  RISING STAKES"
                        },
                        &f.heading_bold,
                        subtitle_size,
                        Color::srgba_u8(236, 214, 166, 235),
                        Justify::Center,
                    );
                });

                // Showcase of the main card types.
                let showcase = [
                    (0usize, "MINOR SPELLS", "A through 10 spells"),
                    (42usize, "BLACK MAGIC", "3–7 + black non-face"),
                    (15usize, "PROTECTION", "3–7 + red non-face"),
                    (12usize, "COURT CARDS", "Every J, Q, K differs"),
                    (52usize, "JOKERS", "Copy any basic spell"),
                ];
                col.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    flex_wrap: if portrait { FlexWrap::Wrap } else { FlexWrap::NoWrap },
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::FlexStart,
                    column_gap: Val::Px(if compact { 10.0 } else { 14.0 }),
                    row_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|cards| {
                    for (id, cap, sub) in showcase {
                        cards
                            .spawn(Node {
                                width: Val::Px(col_w),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(if compact { 3.0 } else { 6.0 }),
                                ..default()
                            })
                            .with_children(|card_col| {
                                card_col.spawn((
                                    Node {
                                        width: Val::Px(card_w),
                                        height: Val::Px(card_h),
                                        border: UiRect::all(Val::Px(2.0)),
                                        overflow: Overflow::clip(),
                                        border_radius: BorderRadius::all(Val::Px(if compact { 9.0 } else { 13.0 })),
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
                                label(
                                    card_col,
                                    cap,
                                    &f.heading_bold,
                                    if compact { 10.2 } else { 13.4 },
                                    GOLD_BRIGHT,
                                );
                                if !compact {
                                    label_wrap(
                                        card_col,
                                        sub,
                                        &f.body_italic,
                                        if portrait { 12.2 } else { 14.4 },
                                        MUTED,
                                        Justify::Center,
                                    );
                                }
                            });
                    }
                });

                // Main buttons.
                col.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(if compact { 12.0 } else { 18.0 }),
                    row_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|row| {
                    text_button(
                        row,
                        Action::StartGame,
                        &ButtonLook::primary(),
                        Node {
                            width: Val::Px(start_w),
                            height: Val::Px(btn_h),
                            ..default()
                        },
                        "BEGIN THE RITUAL",
                        &f.heading_black,
                        btn_font,
                    );
                    text_button(
                        row,
                        Action::OpenRules {
                            from: RulesFrom::MainMenu,
                        },
                        &ButtonLook::secondary(),
                        Node {
                            width: Val::Px(rules_w),
                            height: Val::Px(btn_h),
                            ..default()
                        },
                        "RULES OF PLAY",
                        &f.heading_bold,
                        btn_font - 2.5,
                    );
                    if fullscreen_button_supported() {
                        text_button(
                            row,
                            Action::ToggleFullscreen,
                            &ButtonLook::secondary(),
                            Node {
                                width: Val::Px(fullscreen_w),
                                height: Val::Px(btn_h),
                                ..default()
                            },
                            "FULLSCREEN",
                            &f.heading_bold,
                            btn_font - 3.0,
                        );
                    }
                    text_button(
                        row,
                        Action::Quit,
                        &ButtonLook::ghost(),
                        Node {
                            width: Val::Px(quit_w),
                            height: Val::Px(btn_h),
                            ..default()
                        },
                        "QUIT",
                        &f.heading_bold,
                        btn_font - 3.5,
                    );
                });

                // Footer copy.
                col.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(4.0),
                    ..default()
                })
                .with_children(|foot| {
                    label_wrap(
                        foot,
                        "SINGLE PLAYER  ·  BEST OF FIVE  ·  YOU + THREE CPU WIZARDS  ·  10 HP EACH",
                        &f.heading_bold,
                        if compact { 10.2 } else { 13.5 },
                        Color::srgba_u8(210, 192, 156, 225),
                        Justify::Center,
                    );
                    if !compact {
                        label_wrap(
                            foot,
                            "Best-of-five duels. Command the Court, wager hidden cards, build pair magic and read your rivals. First to three round wins takes the match.",
                            &f.body_italic,
                            if portrait { 15.0 } else { 18.5 },
                            Color::srgba_u8(240, 226, 196, 235),
                            Justify::Center,
                        );
                    }
                });
            });
    });
}

// ---------------------------------------------------------------------------
// GAME SCREEN
// ---------------------------------------------------------------------------
fn spawn_nav_button(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    action: Action,
    text: &str,
    height: f32,
    pad_x: f32,
    font_size: f32,
) {
    text_button(
        p,
        action,
        &ButtonLook {
            radius: 10.0,
            border_w: 1.6,
            ..ButtonLook::secondary()
        },
        Node {
            height: Val::Px(height),
            padding: UiRect::px(pad_x, pad_x, 0.0, 0.0),
            flex_shrink: 0.0,
            ..default()
        },
        text,
        &f.heading_bold,
        font_size,
    );
}

fn spawn_tracker_pill(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    text: String,
    bg: Color,
    border: Color,
    fg: Color,
    height: f32,
    font_size: f32,
    pad_x: f32,
) {
    p.spawn((
        Node {
            height: Val::Px(height),
            padding: UiRect::px(pad_x, pad_x, 1.0, 1.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(height * 0.5)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(bg),
        BorderColor::all(border),
    ))
    .with_children(|pill| {
        label(pill, text, &f.heading_bold, font_size, fg);
    });
}

fn spawn_top_bar(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    game: &Game,
    match_state: &MatchState,
    layout: &LayoutMetrics,
) {
    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    let pill_h = if compact { 28.0 } else { 32.0 };
    let pill_fs = if compact || portrait { 9.8 } else { 11.4 };
    let pill_px = if compact || portrait { 8.0 } else { 11.0 };
    let btn_h = if compact || portrait { 34.0 } else { 38.0 };
    let btn_fs = if compact || portrait { 10.2 } else { 11.8 };
    let btn_px = if compact || portrait { 10.0 } else { 14.0 };

    let max_w = *match_state.round_wins.iter().max().unwrap_or(&0);
    let human_best = match_state.round_wins[0] == max_w && max_w > 0;
    let score_text = if compact || portrait {
        format!(
            "R{}/{} · YOU {} · M {} · S {} · A {}",
            match_state.round_number,
            MAX_ROUNDS,
            match_state.round_wins[0],
            match_state.round_wins[1],
            match_state.round_wins[2],
            match_state.round_wins[3]
        )
    } else {
        format!(
            "ROUND {}/{}  ·  YOU {}  ·  MORVAN {}  ·  SELENE {}  ·  AZRAEL {}",
            match_state.round_number,
            MAX_ROUNDS,
            match_state.round_wins[0],
            match_state.round_wins[1],
            match_state.round_wins[2],
            match_state.round_wins[3]
        )
    };
    let (score_bg, score_border) = if human_best {
        (Color::srgba_u8(160, 116, 42, 86), Color::srgba_u8(122, 80, 28, 195))
    } else {
        (Color::srgba_u8(70, 42, 20, 46), Color::srgba_u8(70, 42, 20, 96))
    };

    let (stakes_bg, stakes_border, stakes_fg) = if game.heat >= 2 {
        (
            Color::srgba_u8(120, 28, 32, 74),
            Color::srgba_u8(128, 38, 34, 175),
            Color::srgb_u8(105, 25, 24),
        )
    } else if game.heat > 0 {
        (
            Color::srgba_u8(146, 102, 38, 70),
            Color::srgba_u8(112, 72, 26, 175),
            Color::srgb_u8(74, 42, 16),
        )
    } else {
        (
            Color::srgba_u8(70, 42, 20, 38),
            Color::srgba_u8(70, 42, 20, 82),
            INK,
        )
    };
    let stakes_text = format!("STAKE {}", game.heat);

    if portrait {
        p.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Px(layout.top_bar_h),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|bar| {
            bar.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Center,
                column_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|top| {
                top.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|nav| {
                    spawn_nav_button(nav, f, Action::OpenLog, "LOG", btn_h, btn_px, btn_fs);
                    spawn_nav_button(
                        nav,
                        f,
                        Action::OpenRules { from: RulesFrom::Game },
                        "RULES",
                        btn_h,
                        btn_px,
                        btn_fs,
                    );
                    spawn_nav_button(nav, f, Action::OpenGameMenu, "MENU", btn_h, btn_px, btn_fs);
                });
            });
            bar.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(5.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|pills| {
                spawn_tracker_pill(pills, f, score_text, score_bg, score_border, INK, pill_h, pill_fs, pill_px);
                spawn_tracker_pill(pills, f, stakes_text, stakes_bg, stakes_border, stakes_fg, pill_h, pill_fs, pill_px);
            });
        });
        return;
    }

    p.spawn(Node {
        width: Val::Percent(100.0),
        height: Val::Px(layout.top_bar_h),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        column_gap: Val::Px(if compact { 6.0 } else { 10.0 }),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|bar| {
        // Left/center status pills.
        bar.spawn(Node {
            flex_grow: 1.0,
            min_width: Val::Px(0.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(if compact { 5.0 } else { 7.0 }),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|left| {
            spawn_tracker_pill(left, f, score_text, score_bg, score_border, INK, pill_h, pill_fs, pill_px);
            spawn_tracker_pill(left, f, stakes_text, stakes_bg, stakes_border, stakes_fg, pill_h, pill_fs, pill_px);
        });

        // Right navigation buttons.
        bar.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(if compact { 6.0 } else { 8.0 }),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|nav| {
            spawn_nav_button(
                nav,
                f,
                Action::OpenLog,
                if compact { "LOG" } else { "CHRONICLE" },
                btn_h,
                btn_px,
                btn_fs,
            );
            spawn_nav_button(
                nav,
                f,
                Action::OpenRules { from: RulesFrom::Game },
                "RULES",
                btn_h,
                btn_px,
                btn_fs,
            );
            spawn_nav_button(nav, f, Action::OpenGameMenu, "MENU", btn_h, btn_px, btn_fs);
        });
    });
}

fn spawn_game(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    layout: &LayoutMetrics,
) {
    let game = ui.view();
    let tv = compute_target_view(ui);
    let portrait = layout.is_portrait();

    p.spawn(Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|outer| {
        outer
            .spawn(Node {
                width: Val::Px(layout.content_w),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::px(layout.pad_x, layout.pad_x, layout.pad_y, layout.pad_y),
                row_gap: Val::Px(layout.section_gap),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|frame| {
                // 1. Top HUD bar.
                spawn_top_bar(frame, f, game, &ui.match_state, layout);

                // 2. Opponents row (3 equal-width flex panels).
                frame
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(layout.opp_row_h),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Stretch,
                        column_gap: Val::Px(layout.opp_gap),
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|row| {
                        for pid in [1usize, 2, 3] {
                            spawn_opponent_panel(row, f, art, ui, pid, &tv, layout);
                        }
                    });

                // 3. Middle arena (draw pile, turn medallion, discard pile + reserved toast lane).
                spawn_center(frame, f, art, ui, layout);

                // 4. Bottom dock.
                if portrait {
                    let (human_h, hand_h, action_h) = layout.portrait_dock_heights();
                    frame
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(layout.dock_h),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(layout.dock_gap),
                            flex_shrink: 0.0,
                            ..default()
                        })
                        .with_children(|dock| {
                            spawn_human_panel(dock, f, art, ui, layout, human_h);
                            spawn_hand(dock, f, art, ui, &tv, layout, hand_h);
                            spawn_action_panel(dock, f, ui, &tv, layout, action_h);
                        });
                } else {
                    frame
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(layout.dock_h),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Stretch,
                            column_gap: Val::Px(layout.dock_gap),
                            flex_shrink: 0.0,
                            ..default()
                        })
                        .with_children(|dock| {
                            spawn_human_panel(dock, f, art, ui, layout, layout.dock_h);
                            spawn_hand(dock, f, art, ui, &tv, layout, layout.dock_h);
                            spawn_action_panel(dock, f, ui, &tv, layout, layout.dock_h);
                        });
                }
            });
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
    tv: &TargetView,
    layout: &LayoutMetrics,
) {
    let compact = layout.is_compact();
    let portrait_mode = layout.is_portrait();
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
    } else if candidate || active {
        GOLD_BRIGHT
    } else {
        Color::srgba_u8(170, 128, 64, 190)
    };
    let bw = if active || candidate || chosen { 2.6 } else { 1.8 };
    let hover_bg = if alive {
        Color::srgba_u8(25, 42, 68, 248)
    } else {
        bg
    };
    let hover_border = if chosen { Color::srgb_u8(200, 245, 255) } else { GOLD_BRIGHT };

    let node = Node {
        flex_grow: 1.0,
        flex_basis: Val::Px(0.0),
        min_width: Val::Px(0.0),
        height: Val::Percent(100.0),
        position_type: PositionType::Relative,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Stretch,
        justify_content: JustifyContent::Center,
        row_gap: Val::Px(if compact { 2.0 } else { 3.0 }),
        padding: UiRect::px(
            if compact || portrait_mode { 6.0 } else { 9.0 },
            if compact || portrait_mode { 6.0 } else { 9.0 },
            if compact || portrait_mode { 5.0 } else { 7.0 },
            if compact || portrait_mode { 5.0 } else { 7.0 },
        ),
        border: UiRect::all(Val::Px(bw)),
        border_radius: BorderRadius::all(Val::Px(if compact || portrait_mode { 11.0 } else { 14.0 })),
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
    let portrait_sz = if compact || portrait_mode { 44.0 } else { 58.0 };
    let hp_w = if compact { 44.0 } else if portrait_mode { 42.0 } else { 62.0 };
    let name_fs = if compact || portrait_mode { 13.0 } else { 16.5 };
    let (mini_w, mini_h) = if compact || portrait_mode {
        (32.0, 45.0)
    } else {
        (38.0, 53.0)
    };

    e.with_children(|panel| {
        // Optional target ribbon poking above the panel border.
        if candidate || chosen {
            panel
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(-12.0),
                        right: Val::Px(10.0),
                        height: Val::Px(22.0),
                        padding: UiRect::px(8.0, 8.0, 1.0, 1.0),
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
                    ZIndex(10),
                ))
                .with_children(|r| {
                    let (t, c) = if chosen {
                        ("SELECTED", Color::srgb_u8(228, 250, 255))
                    } else if tv.need > 1 {
                        ("CHOOSE", Color::srgb_u8(28, 16, 8))
                    } else {
                        ("TARGET", Color::srgb_u8(28, 16, 8))
                    };
                    label(r, t, &f.heading_bold, 9.2, c);
                });
        }

        // Portrait + identity row (in Portrait mode this sits above the hand strip).
        let render_identity = |container: &mut ChildSpawnerCommands| {
            let tint = if alive {
                Color::WHITE
            } else {
                Color::srgba(0.38, 0.4, 0.46, 0.9)
            };
            container.spawn((
                ImageNode {
                    image: art.portraits[pid].clone(),
                    color: tint,
                    image_mode: NodeImageMode::Stretch,
                    ..default()
                },
                Node {
                    width: Val::Px(portrait_sz),
                    height: Val::Px(portrait_sz),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));

            container
                .spawn(Node {
                    flex_grow: 1.0,
                    min_width: Val::Px(0.0),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    row_gap: Val::Px(1.0),
                    ..default()
                })
                .with_children(|mid| {
                    mid.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(4.0),
                        overflow: Overflow::clip(),
                        ..default()
                    })
                    .with_children(|nr| {
                        if active && alive {
                            nr.spawn((
                                Node {
                                    width: Val::Px(7.0),
                                    height: Val::Px(7.0),
                                    flex_shrink: 0.0,
                                    border_radius: BorderRadius::all(Val::Px(3.5)),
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
                            &player.name.to_uppercase(),
                            &f.heading_bold,
                            name_fs,
                            if !alive {
                                Color::srgba_u8(180, 168, 150, 190)
                            } else if active {
                                GOLD_BRIGHT
                            } else {
                                BONE
                            },
                        );
                    });
                    if !compact && !portrait_mode {
                        label(
                            mid,
                            &player.title,
                            &f.body_italic,
                            12.2,
                            if alive {
                                Color::srgba_u8(190, 170, 136, 225)
                            } else {
                                Color::srgba_u8(140, 130, 116, 170)
                            },
                        );
                    }
                    mid.spawn(Node {
                        margin: UiRect::px(0.0, 0.0, 1.0, 1.0),
                        ..default()
                    })
                    .with_children(|hp| {
                        spawn_hp_bar(hp, f, pid, ui.hp_display[pid], player.max_hp, hp_w);
                    });
                });
        };

        let known = game.human_notes.get(&pid).cloned().unwrap_or_default();
        let hand_len = player.hand.len();

        if portrait_mode {
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    flex_grow: 1.0,
                    min_height: Val::Px(0.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    row_gap: Val::Px(3.0),
                    ..default()
                })
                .with_children(|body| {
                    body.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(5.0),
                        ..default()
                    })
                    .with_children(render_identity);
                    if alive {
                        spawn_opponent_hand(
                            &mut *body,
                            f,
                            art,
                            pid,
                            &known,
                            hand_len,
                            mini_w,
                            mini_h,
                            layout,
                            !clickable,
                        );
                    } else {
                        spawn_out_slot(&mut *body, f, player, compact, portrait_mode);
                    }
                });
        } else {
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    flex_grow: 1.0,
                    min_height: Val::Px(0.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(if compact { 6.0 } else { 9.0 }),
                    ..default()
                })
                .with_children(|body| {
                    body.spawn(Node {
                        flex_grow: 1.0,
                        min_width: Val::Px(0.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(if compact { 6.0 } else { 9.0 }),
                        ..default()
                    })
                    .with_children(render_identity);
                    if alive {
                        spawn_opponent_hand(
                            &mut *body,
                            f,
                            art,
                            pid,
                            &known,
                            hand_len,
                            mini_w,
                            mini_h,
                            layout,
                            !clickable,
                        );
                    } else {
                        spawn_out_slot(&mut *body, f, player, compact, portrait_mode);
                    }
                });
            if alive {
                spawn_opponent_conditions(panel, f, player, game.hex_target() == Some(pid), compact);
            }
        }
    });
}

fn spawn_out_slot(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    player: &Player,
    compact: bool,
    portrait_mode: bool,
) {
    p.spawn(Node {
        flex_shrink: 0.0,
        padding: UiRect::px(6.0, 6.0, 2.0, 2.0),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|slot| {
        label(slot, "OUT", &f.heading_bold, if compact || portrait_mode { 11.5 } else { 13.0 }, Color::srgba_u8(190, 130, 118, 210));
        if !compact && !portrait_mode {
            if let Some(why) = &player.eliminated_reason {
                label_w(
                    slot,
                    truncate_chars(why, 32),
                    &f.sans,
                    9.5,
                    Color::srgba_u8(160, 140, 124, 200),
                    130.0,
                    Justify::Center,
                );
            }
        }
    });
}

fn spawn_opponent_conditions(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    player: &Player,
    hexed: bool,
    compact: bool,
) {
    let chips = status_chips(player, hexed);
    if chips.is_empty() {
        return;
    }
    let row_h = if compact { 19.0 } else { 22.0 };
    p.spawn(Node {
        width: Val::Percent(100.0),
        height: Val::Px(row_h),
        flex_shrink: 0.0,
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        align_items: AlignItems::Center,
        align_content: AlignContent::Center,
        column_gap: Val::Px(3.0),
        row_gap: Val::Px(2.0),
        overflow: Overflow::clip(),
        ..default()
    })
    .with_children(|row| {
        for (name, bg, fg) in chips {
            let short = if name == "HEXED · +1 DMG" {
                "HEXED +1".to_string()
            } else if name == "FIRE SHIELD" {
                "SHIELD".to_string()
            } else if let Some(rest) = name.strip_prefix("FIRE SHIELD ") {
                format!("SHIELD {rest}")
            } else {
                name
            };
            row.spawn((
                Node {
                    height: Val::Px(row_h - 1.0),
                    flex_shrink: 0.0,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::px(4.0, 4.0, 0.0, 0.0),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    ..default()
                },
                BackgroundColor(bg),
                BorderColor::all(Color::srgba_u8(255, 255, 255, 50)),
            ))
            .with_children(|c| {
                label(c, &short, &f.sans_bold, if compact { 8.5 } else { 9.0 }, fg);
            });
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn spawn_opponent_hand(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    pid: usize,
    known: &[Card],
    hand_len: usize,
    mini_w: f32,
    mini_h: f32,
    layout: &LayoutMetrics,
    pile_clickable: bool,
) {
    let compact = layout.is_compact();
    let portrait_mode = layout.is_portrait();
    let seen_count = known.len().min(hand_len);
    let unseen = hand_len.saturating_sub(seen_count);
    let gap = 3.0;
    let panel_inner_w =
        (layout.opp_w - if compact || portrait_mode { 12.0 } else { 18.0 } - 4.0).max(120.0);
    let hand_avail = if portrait_mode {
        (panel_inner_w - 70.0).max(mini_w * 2.0)
    } else {
        let left_min = if compact { 44.0 + 6.0 + 72.0 } else { 58.0 + 9.0 + 88.0 };
        (panel_inner_w - left_min - if compact { 6.0 } else { 9.0 }).max(mini_w * 2.0)
    };
    let max_slots = ((hand_avail + gap) / (mini_w + gap)).floor().max(1.0) as usize;
    let collapse_backs = compact || portrait_mode || hand_len > 4 || layout.opp_w < 360.0;
    let needs_more_tile = unseen > 0 || seen_count > 3;
    let max_known = if collapse_backs && needs_more_tile {
        max_slots.saturating_sub(1).min(3)
    } else {
        max_slots.min(3)
    };
    let shown_seen = seen_count.min(max_known);
    let hidden_known = seen_count.saturating_sub(shown_seen);

    p.spawn(Node {
        flex_shrink: 0.0,
        flex_direction: if portrait_mode { FlexDirection::Row } else { FlexDirection::Column },
        align_items: if portrait_mode { AlignItems::Center } else { AlignItems::FlexEnd },
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(5.0),
        row_gap: Val::Px(2.0),
        ..default()
    })
    .with_children(|col| {
        col.spawn((
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(gap),
                ..default()
            },
            ZIndex(1),
        ))
        .with_children(|row| {
            for card in known.iter().take(shown_seen) {
                row.spawn((
                    Node {
                        width: Val::Px(mini_w),
                        height: Val::Px(mini_h),
                        flex_shrink: 0.0,
                        border: UiRect::all(Val::Px(2.0)),
                        overflow: Overflow::clip(),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BorderColor::all(CYAN),
                    BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
                    ImageNode {
                        image: art.cards[card.id as usize].clone(),
                        image_mode: NodeImageMode::Stretch,
                        ..default()
                    },
                    Hovered::default(),
                    HoverZoom {
                        amount: 0.0,
                        zoom: 3.0,
                        lift: 0.0,
                        hover_z: 50,
                        rest_z: 1,
                    },
                    UiTransform::IDENTITY,
                    ZIndex(1),
                ));
            }
            if unseen > 0 {
                if collapse_backs {
                    spawn_hand_pile(
                        row,
                        f,
                        art,
                        pid,
                        format!("×{unseen}"),
                        mini_w,
                        mini_h,
                        false,
                        pile_clickable,
                    );
                } else {
                    for _ in 0..unseen {
                        row.spawn((
                            Node {
                                width: Val::Px(mini_w),
                                height: Val::Px(mini_h),
                                flex_shrink: 0.0,
                                border: UiRect::all(Val::Px(1.2)),
                                overflow: Overflow::clip(),
                                border_radius: BorderRadius::all(Val::Px(5.0)),
                                ..default()
                            },
                            BorderColor::all(Color::srgba_u8(150, 116, 64, 170)),
                            BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
                            ImageNode {
                                image: art.card_back.clone(),
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                        ));
                    }
                }
            } else if hidden_known > 0 {
                spawn_hand_pile(
                    row,
                    f,
                    art,
                    pid,
                    format!("+{hidden_known}"),
                    mini_w,
                    mini_h,
                    true,
                    pile_clickable,
                );
            }
            if hand_len == 0 {
                label(row, "—", &f.sans_bold, 13.0, MUTED_DIM);
            }
        });
        let info = if hand_len == 0 {
            "EMPTY".to_string()
        } else if seen_count > 0 {
            format!("{} · {} SEEN", hand_len, seen_count)
        } else {
            format!("{} CARDS", hand_len)
        };
        label(
            col,
            info,
            &f.heading_bold,
            8.8,
            if seen_count > 0 { CYAN } else { MUTED },
        );
    });
}

fn spawn_hand_pile(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    pid: usize,
    badge: String,
    mini_w: f32,
    mini_h: f32,
    known_more: bool,
    clickable: bool,
) {
    let normal_border = if known_more {
        CYAN_DIM
    } else {
        Color::srgba_u8(170, 134, 76, 210)
    };
    let look = ButtonLook {
        bg: Color::srgba_u8(5, 8, 14, 255),
        hover_bg: Color::srgba_u8(20, 34, 54, 255),
        border: normal_border,
        hover_border: GOLD_BRIGHT,
        text: GOLD_BRIGHT,
        radius: 5.0,
        border_w: 1.5,
    };
    let mut e = p.spawn((
        Node {
            width: Val::Px(mini_w),
            height: Val::Px(mini_h),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(Val::Px(look.border_w)),
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(Val::Px(look.radius)),
            ..default()
        },
        BackgroundColor(look.bg),
        BorderColor::all(look.border),
        ImageNode {
            image: art.card_back.clone(),
            color: if known_more {
                Color::srgba(0.36, 0.56, 0.72, 0.95)
            } else {
                Color::srgba(0.62, 0.64, 0.72, 1.0)
            },
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
    ));
    if clickable {
        e.insert((
            Button,
            Hovered::default(),
            ActionButton(Action::OpenOpponentHand(pid)),
            look.hover_style(),
        ));
    }
    e.with_children(|stack| {
        stack
            .spawn((
                Node {
                    padding: UiRect::px(4.0, 4.0, 1.0, 1.0),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(8, 14, 24, 232)),
                BorderColor::all(if known_more { CYAN } else { GOLD }),
                Pickable::IGNORE,
            ))
            .with_children(|b| {
                label(b, &badge, &f.sans_bold, 10.5, GOLD_BRIGHT);
            });
    });
}

fn spawn_center(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    layout: &LayoutMetrics,
) {
    let game = ui.view();
    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    let (pile_w, pile_h) = if compact || portrait {
        (72.0, 101.0)
    } else {
        (104.0, 146.0)
    };
    let (med_w, med_h) = if compact || portrait {
        (220.0, 86.0)
    } else {
        (292.0, 118.0)
    };
    let toast_w = layout.toast_layout().width;

    p.spawn(Node {
        width: Val::Percent(100.0),
        flex_grow: 1.0,
        min_height: Val::Px(0.0),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(if compact { 8.0 } else { 14.0 }),
        ..default()
    })
    .with_children(|arena| {
        // Left/center play cluster: draw pile, turn medallion, discard pile.
        arena
            .spawn(Node {
                flex_grow: 1.0,
                min_width: Val::Px(0.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(if compact || portrait { 16.0 } else { 32.0 }),
                ..default()
            })
            .with_children(|cluster| {
                // Draw pile.
                cluster
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(if compact || portrait { 4.0 } else { 6.0 }),
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|dp| {
                        dp.spawn(Node {
                            width: Val::Px(pile_w + 5.0),
                            height: Val::Px(pile_h + 5.0),
                            position_type: PositionType::Relative,
                            ..default()
                        })
                        .with_children(|stack| {
                            for (dx, dy, tint) in [
                                (5.0, 5.0, Color::srgba(0.42, 0.46, 0.58, 1.0)),
                                (2.5, 2.5, Color::srgba(0.68, 0.72, 0.82, 1.0)),
                                (0.0, 0.0, Color::WHITE),
                            ] {
                                stack.spawn((
                                    ImageNode {
                                        image: art.card_back.clone(),
                                        color: tint,
                                        image_mode: NodeImageMode::Stretch,
                                        ..default()
                                    },
                                    abs(dx, dy, pile_w, pile_h),
                                ));
                            }
                        });
                        dp.spawn((
                            Node {
                                padding: UiRect::px(10.0, 10.0, 3.0, 3.0),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(8.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba_u8(11, 19, 32, 214)),
                            BorderColor::all(Color::srgba_u8(170, 128, 64, 175)),
                        ))
                        .with_children(|pill| {
                            label(
                                pill,
                                format!("DECK · {}", game.deck.len()),
                                &f.heading_bold,
                                if compact || portrait { 9.8 } else { 11.4 },
                                GOLD_BRIGHT,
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
                            "YOUR MOVE".to_string(),
                            "Answer the prompt".to_string(),
                            CYAN,
                            None,
                        ),
                        Phase::HumanTurn => (
                            format!("TURN {}", game.turn_number),
                            "YOUR TURN".to_string(),
                            "Play 1 card or a pair".to_string(),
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
                cluster
                    .spawn((
                        Node {
                            width: Val::Px(med_w),
                            height: Val::Px(med_h),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            row_gap: Val::Px(if compact || portrait { 1.0 } else { 3.0 }),
                            border: UiRect::all(Val::Px(2.0)),
                            padding: UiRect::px(12.0, 12.0, 6.0, 6.0),
                            border_radius: BorderRadius::all(Val::Px(med_h * 0.48)),
                            flex_shrink: 0.0,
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
                        label(med, kicker, &f.heading_bold, if compact || portrait { 9.8 } else { 11.8 }, GOLD);
                        label(med, main, &f.heading_black, if compact || portrait { 16.5 } else { 21.0 }, main_col);
                        if let Some(base) = thinking {
                            med.spawn((
                                Text::new(format!("{base}...")),
                                TextFont {
                                    font: f.body_italic.clone().into(),
                                    font_size: FontSize::Px(readable_size(if compact || portrait { 11.6 } else { 14.0 })),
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
                            label_wrap(
                                med,
                                sub,
                                &f.body_italic,
                                if compact || portrait { 12.0 } else { 15.0 },
                                Color::srgba_u8(200, 186, 160, 235),
                                Justify::Center,
                            );
                        }
                    });

                // Discard pile button.
                let discard_look = HoverStyle {
                    normal_bg: Color::NONE,
                    hover_bg: Color::srgba_u8(247, 218, 148, 28),
                    normal_border: Color::NONE,
                    hover_border: Color::srgba_u8(247, 218, 148, 160),
                };
                cluster
                    .spawn((
                        Button,
                        Hovered::default(),
                        ActionButton(Action::OpenDiscard),
                        discard_look,
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            row_gap: Val::Px(if compact || portrait { 4.0 } else { 6.0 }),
                            padding: UiRect::px(6.0, 6.0, 4.0, 4.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(12.0)),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        BorderColor::all(Color::NONE),
                    ))
                    .with_children(|pile_btn| {
                        if let Some(top) = game.discard.last().copied() {
                            pile_btn
                                .spawn((
                                    Node {
                                        width: Val::Px(pile_w),
                                        height: Val::Px(pile_h),
                                        border: UiRect::all(Val::Px(2.0)),
                                        overflow: Overflow::clip(),
                                        border_radius: BorderRadius::all(Val::Px(8.0)),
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
                                        width: Val::Px(pile_w),
                                        height: Val::Px(pile_h),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        border: UiRect::all(Val::Px(1.5)),
                                        border_radius: BorderRadius::all(Val::Px(8.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.25, 0.16, 0.09, 0.28)),
                                    BorderColor::all(Color::srgba_u8(90, 58, 30, 110)),
                                ))
                                .with_children(|empty| {
                                    label(empty, "EMPTY", &f.heading_bold, 11.0, Color::srgba_u8(90, 58, 30, 175));
                                });
                        }
                        pile_btn
                            .spawn((
                                Node {
                                    padding: UiRect::px(10.0, 10.0, 3.0, 3.0),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(8.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba_u8(11, 19, 32, 214)),
                                BorderColor::all(Color::srgba_u8(170, 128, 64, 185)),
                            ))
                            .with_children(|pill| {
                                label(
                                    pill,
                                    format!("DISCARD · {}", game.discard.len()),
                                    &f.heading_bold,
                                    if compact || portrait { 9.8 } else { 11.4 },
                                    GOLD_BRIGHT,
                                );
                            });
                    });
            });

        // Right toast-lane spacer on landscape so floating toasts never overlap piles.
        if !portrait {
            arena.spawn((
                Node {
                    width: Val::Px(toast_w),
                    height: Val::Percent(100.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                Pickable::IGNORE,
            ));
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

fn spawn_human_panel(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    layout: &LayoutMetrics,
    height: f32,
) {
    let compact = layout.is_compact();
    let portrait_mode = layout.is_portrait();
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

    if portrait_mode {
        p.spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(height),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                padding: UiRect::px(10.0, 10.0, 5.0, 5.0),
                border: UiRect::all(Val::Px(if active { 2.4 } else { 1.8 })),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(if alive { PANEL_BG } else { PANEL_BG_DEAD }),
            BorderColor::all(border),
        ))
        .with_children(|panel| {
            panel.spawn((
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
                    width: Val::Px(42.0),
                    height: Val::Px(42.0),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
            label(panel, "YOU", &f.heading_black, 19.0, if alive { GOLD_BRIGHT } else { MUTED });
            spawn_hp_bar(panel, f, HUMAN, ui.hp_display[HUMAN], player.max_hp, 78.0);
            panel
                .spawn(Node {
                    flex_grow: 1.0,
                    min_width: Val::Px(0.0),
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::FlexEnd,
                    align_items: AlignItems::Center,
                    overflow: Overflow::clip(),
                    ..default()
                })
                .with_children(|chips| {
                    spawn_chips(chips, player, game.hex_target() == Some(HUMAN), true, &f.sans_bold);
                });
        });
        return;
    }

    let portrait_sz = if compact { 46.0 } else { 66.0 };
    let hp_w = if compact { 58.0 } else { 96.0 };
    p.spawn((
        Node {
            width: Val::Px(layout.human_w),
            height: Val::Px(height),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(if compact { 4.0 } else { 6.0 }),
            padding: UiRect::px(
                if compact { 8.0 } else { 11.0 },
                if compact { 8.0 } else { 11.0 },
                if compact { 7.0 } else { 10.0 },
                if compact { 6.0 } else { 9.0 },
            ),
            border: UiRect::all(Val::Px(if active { 2.6 } else { 1.8 })),
            border_radius: BorderRadius::all(Val::Px(if compact { 12.0 } else { 14.0 })),
            flex_shrink: 0.0,
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(if alive { PANEL_BG } else { PANEL_BG_DEAD }),
        BorderColor::all(border),
    ))
    .with_children(|panel| {
        panel
            .spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(if compact { 7.0 } else { 9.0 }),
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
                        width: Val::Px(portrait_sz),
                        height: Val::Px(portrait_sz),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
                top.spawn(Node {
                    flex_grow: 1.0,
                    min_width: Val::Px(0.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: Val::Px(1.0),
                    ..default()
                })
                .with_children(|info| {
                    label(
                        info,
                        "YOU",
                        &f.heading_black,
                        if compact { 19.0 } else { 23.0 },
                        if alive { GOLD_BRIGHT } else { MUTED },
                    );
                    if !compact {
                        label(info, &player.title, &f.body_italic, 14.0, Color::srgba_u8(196, 176, 142, 228));
                    }
                    if compact {
                        label(
                            info,
                            format!("{}/{} HP", ui.hp_display[HUMAN].round().max(0.0) as i32, player.max_hp),
                            &f.sans_bold,
                            11.5,
                            BONE,
                        );
                    }
                });
            });

        if compact {
            // Dedicated full-width HP bar in compact vertical card.
            spawn_hp_bar(panel, f, HUMAN, ui.hp_display[HUMAN], player.max_hp, hp_w);
        } else {
            spawn_hp_bar(panel, f, HUMAN, ui.hp_display[HUMAN], player.max_hp, hp_w);
        }

        // Status chips.
        panel
            .spawn(Node {
                width: Val::Percent(100.0),
                min_height: Val::Px(22.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|chips| {
                if status_chips(player, game.hex_target() == Some(HUMAN)).is_empty() && alive {
                    label(
                        chips,
                        "No effects",
                        &f.body_italic,
                        if compact { 11.5 } else { 14.0 },
                        Color::srgba_u8(154, 142, 124, 185),
                    );
                } else {
                    spawn_chips(
                        chips,
                        player,
                        game.hex_target() == Some(HUMAN),
                        true,
                        &f.sans_bold,
                    );
                }
            });

        if !compact {
            panel.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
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
                    52,
                )
            };
            label_wrap(
                panel,
                note,
                &f.body_italic,
                14.0,
                if alive {
                    Color::srgba_u8(178, 162, 136, 205)
                } else {
                    Color::srgba_u8(220, 132, 118, 225)
                },
                Justify::Center,
            );
            panel.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(1.0),
                    margin: UiRect::px(0.0, 0.0, 2.0, 2.0),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(170, 130, 70, 70)),
            ));
            label(
                panel,
                &format!("STAKE {}  ·  DECK {}", game.heat, game.deck.len()),
                &f.heading_bold,
                9.8,
                Color::srgba_u8(170, 142, 92, 205),
            );
        }
    });
}

fn pair_accent(spell: PairSpell) -> Color {
    match spell {
        PairSpell::Black(_) => Color::srgb_u8(188, 168, 255),
        PairSpell::Red(_) => Color::srgb_u8(255, 178, 126),
    }
}

fn pair_title_color(spell: PairSpell) -> Color {
    match spell {
        PairSpell::Black(_) => Color::srgb_u8(214, 196, 255),
        PairSpell::Red(_) => Color::srgb_u8(255, 202, 152),
    }
}

fn pair_badge_colors(spell: PairSpell) -> (Color, Color) {
    match spell {
        PairSpell::Black(_) => (
            Color::srgba_u8(54, 38, 96, 246),
            Color::srgb_u8(238, 228, 255),
        ),
        PairSpell::Red(_) => (
            Color::srgba_u8(124, 36, 30, 246),
            Color::srgb_u8(255, 238, 216),
        ),
    }
}

fn pair_spell_look(spell: PairSpell, primary: bool) -> ButtonLook {
    match (spell, primary) {
        (PairSpell::Black(_), true) => ButtonLook {
            bg: Color::srgb_u8(66, 52, 116),
            hover_bg: Color::srgb_u8(100, 78, 164),
            border: Color::srgb_u8(206, 188, 255),
            hover_border: Color::srgb_u8(248, 242, 255),
            text: Color::srgb_u8(250, 245, 255),
            radius: 9.0,
            border_w: 1.8,
        },
        (PairSpell::Black(_), false) => ButtonLook {
            bg: Color::srgba_u8(28, 24, 50, 246),
            hover_bg: Color::srgba_u8(50, 42, 88, 250),
            border: Color::srgb_u8(112, 98, 168),
            hover_border: Color::srgb_u8(208, 192, 255),
            text: Color::srgb_u8(235, 226, 255),
            radius: 8.0,
            border_w: 1.5,
        },
        (PairSpell::Red(_), true) => ButtonLook {
            bg: Color::srgb_u8(132, 38, 34),
            hover_bg: Color::srgb_u8(178, 58, 48),
            border: Color::srgb_u8(244, 178, 112),
            hover_border: Color::srgb_u8(255, 232, 190),
            text: Color::srgb_u8(255, 244, 228),
            radius: 9.0,
            border_w: 1.8,
        },
        (PairSpell::Red(_), false) => ButtonLook {
            bg: Color::srgba_u8(48, 22, 20, 246),
            hover_bg: Color::srgba_u8(84, 34, 28, 250),
            border: Color::srgb_u8(160, 104, 70),
            hover_border: Color::srgb_u8(255, 196, 142),
            text: Color::srgb_u8(255, 234, 212),
            radius: 8.0,
            border_w: 1.5,
        },
    }
}

fn pip_tier_color_ui(pip_sum: i32) -> Color {
    match pip_tier(pip_sum) {
        1 => CYAN,
        2 => GOLD_BRIGHT,
        _ => Color::srgb_u8(255, 160, 98),
    }
}

fn color_name(color: PairColor) -> &'static str {
    match color {
        PairColor::Black => "Black",
        PairColor::Red => "Protection",
    }
}

fn pair_card_label(card: Card) -> String {
    if card.is_joker() {
        "Joker".to_string()
    } else {
        format!(
            "{} of {}",
            card.rank.label(),
            card.suit.map(|s| s.name()).unwrap_or("")
        )
    }
}

/// Full-height hand fan geometry. Cards use the entire height of the hand
/// zone's card area (204 px) at the art's 5:7 aspect, and overlap horizontally
/// whenever there are too many to sit side by side in the 484 px inner width.
#[cfg(test)]
pub const HAND_CARD_H: f32 = 204.0;
#[cfg(test)]
pub const HAND_CARD_W: f32 = HAND_CARD_H / 1.4;
#[cfg(test)]
pub const HAND_FAN_W: f32 = 484.0;

/// Left offsets for `n` full-height cards centred in the fan area. With few
/// cards they sit side by side (12 px apart); with more they overlap by the
/// same step so every card still shows a readable left strip.
pub fn hand_fan_offsets(n: usize, area_w: f32, card_w: f32) -> Vec<f32> {
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![(area_w - card_w) * 0.5];
    }
    let max_step = card_w + 12.0;
    let step = ((area_w - card_w) / (n as f32 - 1.0)).min(max_step);
    let total = card_w + step * (n as f32 - 1.0);
    let start = (area_w - total) * 0.5;
    (0..n).map(|i| start + step * i as f32).collect()
}

fn spawn_hand(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    _tv: &TargetView,
    layout: &LayoutMetrics,
    height: f32,
) {
    let game = ui.view();
    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    let hand = &game.players[HUMAN].hand;
    let bottoming = matches!(game.awaiting, Some(Await::Bottom { .. }));
    let bottom_count = match game.awaiting {
        Some(Await::Bottom { count }) => count,
        _ => 0,
    };
    let stoking = ui.stoking;
    let human_can_act = game.phase == Phase::HumanTurn
        && game.current == HUMAN
        && ui.overlay.is_none()
        && !ui.is_presenting()
        && game.awaiting.is_none();

    let fan_w = layout.hand_fan_w();
    let card_w = layout.hand_card_w;
    let card_h = layout.hand_card_h;

    p.spawn((
        Node {
            flex_grow: if portrait { 0.0 } else { 1.0 },
            width: if portrait { Val::Percent(100.0) } else { Val::Auto },
            min_width: Val::Px(0.0),
            height: Val::Px(height),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            padding: UiRect::px(
                10.0,
                10.0,
                if compact || portrait { 5.0 } else { 7.0 },
                if compact || portrait { 5.0 } else { 6.0 },
            ),
            row_gap: Val::Px(if compact || portrait { 3.0 } else { 4.0 }),
            border: UiRect::all(Val::Px(1.2)),
            border_radius: BorderRadius::all(Val::Px(if compact || portrait { 12.0 } else { 16.0 })),
            ..default()
        },
        BackgroundColor(Color::srgba_u8(38, 23, 12, 34)),
        BorderColor::all(Color::srgba_u8(76, 48, 24, 80)),
    ))
    .with_children(|zone| {
        // Header strip.
        zone.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Px(if compact || portrait { 19.0 } else { 22.0 }),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: Val::Px(6.0),
            padding: UiRect::px(4.0, 4.0, 0.0, 0.0),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|head| {
            label(
                head,
                "YOUR HAND",
                &f.heading_bold,
                if compact || portrait { 10.2 } else { 12.2 },
                INK,
            );
            let (hint, col) = if bottoming {
                (
                    format!(
                        "RETURN {} · {}/{}",
                        bottom_count,
                        ui.bottom_selected.len(),
                        bottom_count
                    ),
                    Color::srgb_u8(122, 32, 28),
                )
            } else if matches!(game.awaiting, Some(Await::Wager { .. })) {
                ("DUEL · WAGER".to_string(), Color::srgb_u8(122, 32, 28))
            } else if matches!(game.awaiting, Some(Await::KingGift { .. })) {
                ("KING'S GIFT".to_string(), Color::srgb_u8(122, 32, 28))
            } else if matches!(game.awaiting, Some(Await::Steal { .. }) | Some(Await::Reveal { .. })) {
                ("FOLLOW PROMPT".to_string(), Color::srgb_u8(122, 32, 28))
            } else if matches!(game.awaiting, Some(Await::Command { .. })) {
                ("QUEEN'S COMMAND".to_string(), Color::srgb_u8(122, 32, 28))
            } else if stoking {
                ("STOKE · PICK A CARD".to_string(), Color::srgb_u8(64, 38, 106))
            } else if let Some(pair) = &ui.pair_mode {
                let title = pair.spell.name().to_uppercase();
                let col = match pair.spell.color() {
                    PairColor::Black => Color::srgb_u8(64, 38, 106),
                    PairColor::Red => Color::srgb_u8(122, 32, 28),
                };
                let status = pair
                    .pair_indices()
                    .and_then(|cards| {
                        game.pair_info_for_indices(HUMAN, pair.color(), cards)
                    })
                    .map(|info| format!("{} PIPS · READY", info.pip_sum))
                    .unwrap_or_else(|| "PICK PARTNER".to_string());
                (format!("{title} · {status}"), col)
            } else if let Some(idx) = ui.selected_card {
                if let Some(c) = hand.get(idx) {
                    (card_title(*c), INK)
                } else {
                    (String::new(), INK)
                }
            } else if game.phase == Phase::GameOver {
                ("ROUND OVER".to_string(), INK)
            } else if game.phase == Phase::HumanTurn && game.current == HUMAN {
                if compact || portrait {
                    ("TAP A CARD".to_string(), Color::srgba_u8(70, 44, 22, 200))
                } else {
                    ("PICK A CARD · HOVER TO INSPECT".to_string(), Color::srgba_u8(70, 44, 22, 190))
                }
            } else {
                (format!("{} CARDS", hand.len()), Color::srgba_u8(70, 44, 22, 190))
            };
            label(head, &hint, &f.heading_bold, if compact || portrait { 9.4 } else { 10.8 }, col);
        });

        // Full-height overlapping fan. Cards are absolute siblings so they can
        // overlap, and ZIndex + UiTransform let a hovered card pop to the top.
        zone.spawn(Node {
            width: Val::Px(fan_w),
            height: Val::Px(card_h),
            position_type: PositionType::Relative,
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|fan| {
            if hand.is_empty() {
                fan.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|empty| {
                    label(empty, "Your hand is empty.", &f.body_italic, 16.0, INK);
                });
                return;
            }
            let offsets = hand_fan_offsets(hand.len(), fan_w, card_w);
            let pair_mode = ui.pair_mode.as_ref();
            for (idx, card) in hand.iter().copied().enumerate() {
                let selected = ui.selected_card == Some(idx);
                let going_bottom = ui.bottom_selected.contains(&idx);
                let pair_lead = pair_mode.is_some_and(|m| m.magic_idx == idx);
                let pair_partner_selected = pair_mode.and_then(|m| m.partner) == Some(idx);
                let pair_eligible = pair_mode.is_some_and(|m| m.partner_eligible(game, idx));
                let in_pair_mode = pair_mode.is_some();
                let pair_dimmed =
                    in_pair_mode && !pair_lead && !pair_partner_selected && !pair_eligible;
                let available = if bottoming {
                    true
                } else if stoking {
                    human_can_act
                        && !game.players[HUMAN].stoked_this_turn
                        && !card.is_cursed_queen()
                } else if in_pair_mode {
                    pair_lead || pair_partner_selected || pair_eligible
                } else {
                    human_can_act
                        && ui.plan.is_none()
                        && game.card_action_available(HUMAN, idx)
                };
                let can_click = available;
                let raised = selected || going_bottom || pair_lead || pair_partner_selected;
                let base_z = 10 + idx as i32;
                let pair_border = pair_mode.map(|m| pair_accent(m.spell));
                let border = if going_bottom {
                    Color::srgb_u8(232, 86, 66)
                } else if pair_lead || pair_partner_selected {
                    pair_border.unwrap_or(CYAN)
                } else if selected {
                    CYAN
                } else if can_click {
                    Color::srgba_u8(186, 146, 82, 235)
                } else {
                    Color::srgba_u8(96, 78, 58, 160)
                };
                let img_col = if can_click && !pair_dimmed {
                    Color::WHITE
                } else if card.is_cursed_queen() {
                    Color::srgba(0.82, 0.72, 0.82, 0.95)
                } else {
                    Color::srgba(0.66, 0.66, 0.72, 0.93)
                };
                let border_w = if raised { 3.2 } else { 2.2 };
                let radius = if compact || portrait { 11.0 } else { 14.0 };
                let node = Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(offsets[idx]),
                    top: Val::Px(0.0),
                    width: Val::Px(card_w),
                    height: Val::Px(card_h),
                    flex_shrink: 0.0,
                    overflow: Overflow::clip(),
                    border_radius: BorderRadius::all(Val::Px(radius)),
                    ..default()
                };
                let (base_lift, scale_boost) = if pair_lead {
                    (if compact || portrait { 20.0 } else { 26.0 }, 0.025)
                } else if pair_partner_selected {
                    (if compact || portrait { 10.0 } else { 12.0 }, 0.015)
                } else if raised {
                    (4.0, 0.015)
                } else {
                    (0.0, 0.0)
                };
                let priority_z = raised && !in_pair_mode;
                let motion = HandCardMotion {
                    hover: 0.0,
                    spread: 0.0,
                    base_z,
                    index: idx,
                    selected: priority_z,
                    base_lift,
                    scale_boost,
                };
                let look = ButtonLook {
                    bg: Color::srgba_u8(8, 10, 16, 190),
                    hover_bg: Color::srgba_u8(14, 18, 28, 210),
                    border,
                    hover_border: if going_bottom {
                        Color::srgb_u8(255, 176, 150)
                    } else if pair_lead || pair_partner_selected || selected {
                        Color::srgb_u8(215, 248, 255)
                    } else {
                        GOLD_BRIGHT
                    },
                    text: BONE,
                    radius,
                    border_w,
                };
                let card_handle = art.cards[card.id as usize].clone();
                let badge: Option<(&'static str, Color, Color)> = if going_bottom {
                    Some((
                        "BOTTOM",
                        Color::srgba_u8(166, 42, 34, 245),
                        Color::srgb_u8(255, 238, 224),
                    ))
                } else if pair_lead {
                    let (bg, fg) = pair_badge_colors(pair_mode.expect("pair mode").spell);
                    Some(("SPELL", bg, fg))
                } else if pair_partner_selected {
                    let (bg, fg) = pair_badge_colors(pair_mode.expect("pair mode").spell);
                    Some(("PAIR", bg, fg))
                } else if selected {
                    Some(("SELECTED", Color::srgba_u8(18, 60, 80, 246), CYAN))
                } else if card.is_cursed_queen() {
                    Some((
                        "CURSED",
                        Color::srgba_u8(72, 20, 44, 242),
                        Color::srgb_u8(255, 208, 232),
                    ))
                } else {
                    None
                };

                let mut e = if can_click {
                    fan.spawn((
                        node,
                        Button,
                        Hovered::default(),
                        ActionButton(Action::HandCard(idx)),
                        CardTooltip { card },
                        BackgroundColor(look.bg),
                        BorderColor::all(look.border),
                        look.hover_style(),
                        motion,
                        ZIndex(base_z),
                        UiTransform::IDENTITY,
                    ))
                } else {
                    fan.spawn((
                        node,
                        Hovered::default(),
                        CardTooltip { card },
                        BackgroundColor(Color::srgba_u8(8, 10, 16, 190)),
                        BorderColor::all(border),
                        motion,
                        ZIndex(base_z),
                        UiTransform::IDENTITY,
                    ))
                };
                e.with_children(|b| {
                    b.spawn((
                        ImageNode {
                            image: card_handle,
                            color: img_col,
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                        fill(),
                    ));
                    if let Some((txt, bg, fg)) = badge {
                        b.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(if compact || portrait { 28.0 } else { 34.0 }),
                                left: Val::Px(5.0),
                                padding: UiRect::px(6.0, 6.0, 1.5, 1.5),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(6.0)),
                                ..default()
                            },
                            BackgroundColor(bg),
                            BorderColor::all(Color::srgba_u8(255, 240, 220, 180)),
                        ))
                        .with_children(|chip| {
                            label(chip, txt, &f.heading_bold, 8.8, fg);
                        });
                    }
                });
            }
        });
    });
}

fn action_panel_shell(layout: &LayoutMetrics, height: f32) -> Node {
    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    Node {
        width: if portrait {
            Val::Percent(100.0)
        } else {
            Val::Px(layout.action_w)
        },
        height: Val::Px(height),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(if compact { 3.0 } else { 5.0 }),
        padding: UiRect::px(
            if compact { 9.0 } else { 13.0 },
            if compact { 9.0 } else { 13.0 },
            if compact { 6.0 } else { 9.0 },
            if compact { 6.0 } else { 9.0 },
        ),
        border: UiRect::all(Val::Px(2.0)),
        border_radius: BorderRadius::all(Val::Px(if compact { 12.0 } else { 14.0 })),
        flex_shrink: 0.0,
        overflow: Overflow::clip(),
        ..default()
    }
}

fn panel_shell(
    p: &mut ChildSpawnerCommands,
    layout: &LayoutMetrics,
    height: f32,
    border: Color,
    build: impl FnOnce(&mut ChildSpawnerCommands),
) {
    p.spawn((
        action_panel_shell(layout, height),
        BackgroundColor(PANEL_BG),
        BorderColor::all(border),
    ))
    .with_children(build);
}

fn header_row(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    layout: &LayoutMetrics,
    title: &str,
    title_color: Color,
    cancel: Option<Action>,
) {
    let compact = layout.is_compact();
    p.spawn(Node {
        width: Val::Percent(100.0),
        height: Val::Px(if compact { 23.0 } else { 27.0 }),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        column_gap: Val::Px(6.0),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|row| {
        label(row, title, &f.heading_bold, if compact { 14.5 } else { 18.0 }, title_color);
        if let Some(action) = cancel {
            let look = ButtonLook {
                radius: 10.0,
                border_w: 1.2,
                ..ButtonLook::ghost()
            };
            text_button(
                row,
                action,
                &look,
                Node {
                    height: Val::Px(if compact { 22.0 } else { 24.0 }),
                    padding: UiRect::px(10.0, 10.0, 1.0, 1.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                "CANCEL",
                &f.heading_bold,
                if compact { 9.8 } else { 11.2 },
            );
        }
    });
}

fn dark_primary(radius: f32) -> ButtonLook {
    ButtonLook {
        radius,
        ..ButtonLook::primary()
    }
}

fn dark_secondary(radius: f32) -> ButtonLook {
    ButtonLook {
        radius,
        ..ButtonLook::secondary()
    }
}

fn spawn_global_stoke_button(
    panel: &mut ChildSpawnerCommands,
    f: &Fonts,
    layout: &LayoutMetrics,
    game: &Game,
) {
    let compact = layout.is_compact();
    let player = &game.players[HUMAN];
    let h = if compact { 29.0 } else { 34.0 };
    let fs = if compact { 9.6 } else { 10.8 };
    let can_stoke = !player.stoked_this_turn
        && player.hand.iter().any(|c| !c.is_cursed_queen());
    if player.stoked_this_turn {
        disabled_button(
            panel,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(h),
                flex_shrink: 0.0,
                ..default()
            },
            "STOKED THIS TURN",
            &f.heading_bold,
            fs,
        );
    } else if !can_stoke {
        disabled_button(
            panel,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(h),
                flex_shrink: 0.0,
                ..default()
            },
            "STOKE · NO CARD",
            &f.heading_bold,
            fs,
        );
    } else {
        text_button(
            panel,
            Action::BeginStoke,
            &dark_secondary(9.0),
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(h),
                flex_shrink: 0.0,
                ..default()
            },
            "STOKE · DISCARD 1, DRAW 1",
            &f.heading_bold,
            fs,
        );
    }
}

fn spawn_pair_choice_list(
    panel: &mut ChildSpawnerCommands,
    f: &Fonts,
    ui: &UiState,
    layout: &LayoutMetrics,
    color: PairColor,
) {
    let compact = layout.is_compact();
    let game = ui.view();
    let spells: [PairSpell; 3] = match color {
        PairColor::Black => BlackSpell::ALL.map(PairSpell::Black),
        PairColor::Red => RedSpell::ALL.map(PairSpell::Red),
    };
    let row_h = if compact { 29.0 } else { 31.0 };
    let fs = if compact { 9.5 } else { 10.6 };
    panel
        .spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(3.0),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|list| {
            for spell in spells {
                let text = format!(
                    "{} · {}",
                    spell.name().to_uppercase(),
                    spell.short_hint()
                );
                if spell.state_available(game) {
                    let look = pair_spell_look(spell, false);
                    let color_text = look.text;
                    let text_for_btn = text;
                    spawn_button(
                        list,
                        Action::ChoosePairSpell(spell),
                        &look,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(row_h),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::FlexStart,
                            padding: UiRect::px(10.0, 10.0, 0.0, 0.0),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        move |b| {
                            label(b, &text_for_btn, &f.heading_bold, fs, color_text);
                        },
                    );
                } else {
                    list.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(row_h),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::FlexStart,
                            padding: UiRect::px(10.0, 10.0, 0.0, 0.0),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::srgba_u8(10, 14, 22, 160)),
                        BorderColor::all(Color::srgba_u8(90, 80, 68, 140)),
                    ))
                    .with_children(|b| {
                        label(
                            b,
                            format!("{text} · N/A"),
                            &f.heading_bold,
                            fs,
                            Color::srgba_u8(150, 138, 120, 150),
                        );
                    });
                }
            }
        });
}

fn spawn_low_magic_panel(
    panel: &mut ChildSpawnerCommands,
    f: &Fonts,
    ui: &UiState,
    layout: &LayoutMetrics,
    idx: usize,
    card: Card,
) {
    let compact = layout.is_compact();
    let game = ui.view();
    let color = card.magic_color().unwrap_or(PairColor::Black);
    let has_partner = game
        .pair_infos_for(HUMAN, color)
        .iter()
        .any(|info| info.indices.contains(&idx));
    if !compact {
        label_wrap(panel, card_tagline(card), &f.body_italic, 13.0, CYAN, Justify::Left);
    }
    if !has_partner {
        label_wrap(
            panel,
            format!(
                "Invoke pair magic with a same-colour {} non-face card (A–10) or a Joker.",
                color_name(color)
            ),
            &f.body_semibold,
            if compact { 12.6 } else { 14.0 },
            BONE,
            Justify::Left,
        );
        panel.spawn(Node {
            flex_grow: 1.0,
            ..default()
        });
        return;
    }
    label(
        panel,
        "Invoke pair magic — pick a spell, then a partner in hand.",
        &f.sans_bold,
        if compact { 10.6 } else { 12.0 },
        Color::srgba_u8(220, 204, 174, 238),
    );
    spawn_pair_choice_list(panel, f, ui, layout, color);
    panel.spawn(Node {
        flex_grow: 1.0,
        ..default()
    });
}

fn spawn_pair_mode_panel(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    ui: &UiState,
    layout: &LayoutMetrics,
    height: f32,
    pair: &PairMode,
) {
    let compact = layout.is_compact();
    let game = ui.view();
    let hand = &game.players[HUMAN].hand;
    let accent = pair_accent(pair.spell);
    let title_col = pair_title_color(pair.spell);
    let lead_name = hand
        .get(pair.magic_idx)
        .map(|c| c.name())
        .unwrap_or_else(|| "spell card".to_string());
    panel_shell(p, layout, height, accent, |panel| {
        header_row(
            panel,
            f,
            layout,
            &pair.spell.name().to_uppercase(),
            title_col,
            Some(Action::CancelSelection),
        );
        if let Some(info) = pair
            .pair_indices()
            .and_then(|cards| game.pair_info_for_indices(HUMAN, pair.color(), cards))
        {
            let partner_idx = pair.partner.unwrap_or(pair.magic_idx);
            let lead_short = hand
                .get(pair.magic_idx)
                .map(|c| pair_card_label(*c))
                .unwrap_or_default();
            let partner_short = hand
                .get(partner_idx)
                .map(|c| pair_card_label(*c))
                .unwrap_or_default();
            label(
                panel,
                format!(
                    "{} + {} · {} PIPS · {}",
                    lead_short,
                    partner_short,
                    info.pip_sum,
                    pip_tier_label(info.pip_sum).to_uppercase()
                ),
                &f.heading_bold,
                if compact { 9.8 } else { 10.8 },
                pip_tier_color_ui(info.pip_sum),
            );
            label_wrap(
                panel,
                pair.spell.description_for(info.pip_sum),
                &f.body_semibold,
                if compact { 12.2 } else { 13.6 },
                BONE,
                Justify::Left,
            );
            panel.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            if !compact {
                let hint = if pair.spell.is_hostile() {
                    "Click a glowing rival to target, or CAST to pick targets. Click partner again to deselect."
                } else {
                    "Click your partner again to deselect it, or cast the spell from here."
                };
                label_wrap(
                    panel,
                    hint,
                    &f.sans,
                    10.4,
                    Color::srgba_u8(186, 170, 142, 230),
                    Justify::Left,
                );
            }
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0),
                    flex_shrink: 0.0,
                    ..default()
                })
                .with_children(|row| {
                    let look = ButtonLook {
                        radius: 9.0,
                        border_w: 1.5,
                        ..ButtonLook::ghost()
                    };
                    text_button(
                        row,
                        Action::ClearPairPartner,
                        &look,
                        Node {
                            width: Val::Px(if compact { 98.0 } else { 120.0 }),
                            height: Val::Px(if compact { 34.0 } else { 36.0 }),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        "CHANGE",
                        &f.heading_bold,
                        if compact { 10.0 } else { 11.0 },
                    );
                    let cast = pair_spell_look(pair.spell, true);
                    text_button(
                        row,
                        Action::FinalizePairSpell,
                        &cast,
                        Node {
                            flex_grow: 1.0,
                            min_width: Val::Px(0.0),
                            height: Val::Px(if compact { 34.0 } else { 36.0 }),
                            ..default()
                        },
                        format!("CAST {}", pair.spell.name().to_uppercase()),
                        &f.heading_black,
                        if compact { 10.4 } else { 12.0 },
                    );
                });
            return;
        }

        label_wrap(
            panel,
            format!("Choose a partner for {}.", lead_name),
            &f.body_semibold,
            if compact { 13.4 } else { 15.0 },
            BONE,
            Justify::Left,
        );
        let rule = match pair.color() {
            PairColor::Black => "Tap a lit black non-face card (A–10) or Joker in hand.",
            PairColor::Red => "Tap a lit red non-face card (A–10) or Joker in hand.",
        };
        label_wrap(
            panel,
            rule,
            &f.sans_bold,
            if compact { 10.8 } else { 11.8 },
            Color::srgba_u8(220, 204, 174, 238),
            Justify::Left,
        );
        if !compact {
            label_wrap(
                panel,
                "Pips add both cards: 4–8 low · 9–12 mid · 13–17 high.",
                &f.sans,
                11.0,
                MUTED,
                Justify::Left,
            );
        }
        panel.spawn(Node {
            flex_grow: 1.0,
            ..default()
        });
        let look = ButtonLook {
            radius: 9.0,
            border_w: 1.6,
            ..ButtonLook::secondary()
        };
        text_button(
            panel,
            Action::ChangePairSpell,
            &look,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(if compact { 32.0 } else { 34.0 }),
                flex_shrink: 0.0,
                ..default()
            },
            "CHANGE SPELL",
            &f.heading_bold,
            if compact { 10.4 } else { 11.4 },
        );
    });
}

fn target_button_row(
    panel: &mut ChildSpawnerCommands,
    f: &Fonts,
    layout: &LayoutMetrics,
    game: &Game,
    card: Card,
    kind: TargetKind,
    verb: &str,
) {
    let compact = layout.is_compact();
    let cands = game.valid_targets(HUMAN, kind);
    let needs_partner = card.rank == Rank::Two;
    if needs_partner && game.players[HUMAN].hand.len() < 2 {
        label_wrap(
            panel,
            "Needs another card in hand.",
            &f.sans_bold,
            12.0,
            Color::srgb_u8(255, 150, 128),
            Justify::Left,
        );
        return;
    }
    if cands.is_empty() {
        label_wrap(
            panel,
            "No legal targets.",
            &f.sans_bold,
            12.0,
            Color::srgb_u8(255, 150, 128),
            Justify::Left,
        );
        return;
    }
    label(
        panel,
        format!("{} · PICK TARGET:", verb),
        &f.heading_bold,
        if compact { 10.0 } else { 11.2 },
        GOLD,
    );
    panel
        .spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(5.0),
            flex_shrink: 0.0,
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
                        height: Val::Px(if compact { 36.0 } else { 42.0 }),
                        flex_grow: 1.0,
                        flex_basis: Val::Px(0.0),
                        min_width: Val::Px(0.0),
                        padding: UiRect::px(4.0, 4.0, 2.0, 2.0),
                        ..default()
                    },
                    &nm,
                    &f.heading_bold,
                    if compact { 11.2 } else { 13.0 },
                );
            }
        });
}

fn spawn_selected_card_panel(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    ui: &UiState,
    layout: &LayoutMetrics,
    height: f32,
    idx: usize,
    card: Card,
) {
    let compact = layout.is_compact();
    let game = ui.view();
    let human_border = GOLD_BRIGHT;
    let title = card_title(card);
    let title_col = if card.is_low_magic() {
        match card.magic_color() {
            Some(PairColor::Black) => Color::srgb_u8(214, 196, 255),
            Some(PairColor::Red) => Color::srgb_u8(255, 202, 152),
            None => GOLD_BRIGHT,
        }
    } else if card.is_cursed_queen() {
        Color::srgb_u8(255, 122, 108)
    } else if card.court().map(|c| c.suit().is_black()).unwrap_or(false) {
        Color::srgb_u8(214, 192, 255)
    } else {
        GOLD_BRIGHT
    };
    let btn_h = if compact { 36.0 } else { 42.0 };
    let btn_fs = if compact { 11.4 } else { 13.0 };

    panel_shell(p, layout, height, human_border, |panel| {
        header_row(panel, f, layout, &title, title_col, Some(Action::CancelSelection));

        if card.is_low_magic() {
            spawn_low_magic_panel(panel, f, ui, layout, idx, card);
            return;
        }

        if !compact {
            label_wrap(panel, card_tagline(card), &f.body_italic, 13.0, CYAN, Justify::Left);
        }
        label_wrap(
            panel,
            card_description(card),
            &f.body_semibold,
            if compact { 12.6 } else { 14.0 },
            BONE,
            Justify::Left,
        );

        if card.is_joker() {
            panel.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            if !compact && !game.pair_colors_with_card(HUMAN, idx).is_empty() {
                label_wrap(
                    panel,
                    "To invoke pair magic, select a 3–7 first and choose one of its spells.",
                    &f.sans,
                    10.8,
                    MUTED,
                    Justify::Left,
                );
            }
            text_button(
                panel,
                Action::OpenJokerChooser(idx),
                &dark_primary(9.0),
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(btn_h),
                    flex_shrink: 0.0,
                    ..default()
                },
                "WEAVE A SPELL · 2 8 9 10 A",
                &f.heading_black,
                btn_fs,
            );
            return;
        }

        if let Some(court) = card.court() {
            if court == CourtCard::QueenOfSpades {
                return;
            }
            panel.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            if let Some(kind) = court.target_kind() {
                target_button_row(panel, f, layout, game, card, kind, court_target_verb(court));
            } else {
                text_button(
                    panel,
                    Action::PlayCourt(idx),
                    &dark_primary(9.0),
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(btn_h),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    court_action_label(court),
                    &f.heading_black,
                    btn_fs,
                );
                if !compact {
                    label(panel, court_action_hint(court), &f.sans, 10.8, MUTED);
                }
            }
            return;
        }

        match card.rank {
            Rank::Eight => {
                panel.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                text_button(
                    panel,
                    Action::PlayEight(idx),
                    &dark_primary(9.0),
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(btn_h),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    "OCTET WARD · +3 WARD",
                    &f.heading_black,
                    btn_fs,
                );
            }
            Rank::Nine => {
                panel.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                text_button(
                    panel,
                    Action::PlayNine(idx),
                    &dark_primary(9.0),
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(btn_h),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    "UNLEASH NINTH WAVE",
                    &f.heading_black,
                    btn_fs,
                );
                if !compact {
                    label(panel, "1 fire damage to each rival · 2 if only one remains.", &f.sans, 10.8, MUTED);
                }
            }
            Rank::Ten => {
                panel.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                text_button(
                    panel,
                    Action::PlayTen(idx),
                    &dark_primary(9.0),
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(btn_h),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    "RECLAIM · DRAW 3, BOTTOM 1",
                    &f.heading_black,
                    btn_fs,
                );
            }
            Rank::Two => {
                panel.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                target_button_row(panel, f, layout, game, card, TargetKind::Duel, "CHALLENGE");
            }
            Rank::Ace => {
                panel.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                target_button_row(panel, f, layout, game, card, TargetKind::Fireball, "FIREBALL AT");
            }
            _ => {}
        }
    });
}

fn spawn_action_panel(
    p: &mut ChildSpawnerCommands,
    f: &Fonts,
    ui: &UiState,
    tv: &TargetView,
    layout: &LayoutMetrics,
    height: f32,
) {
    let compact = layout.is_compact();
    let game = ui.view();
    let human_border = if game.phase == Phase::HumanTurn {
        GOLD_BRIGHT
    } else {
        GOLD_DIM
    };

    // 0. CPU turn replay.
    if ui.is_presenting() {
        let step = ui.presentation.step.max(1);
        let total = ui.presentation.total.max(step);
        panel_shell(p, layout, height, GOLD_BRIGHT, |panel| {
            header_row(
                panel,
                f,
                layout,
                &format!("CPU TURN · {step}/{total}"),
                GOLD_BRIGHT,
                None,
            );
            let (kicker, line) = if let Some(active) = &ui.presentation.current {
                (active.beat.kicker.clone(), active.beat.text.clone())
            } else {
                (
                    "NEXT STEP".to_string(),
                    "Settling the board…".to_string(),
                )
            };
            label(panel, &kicker, &f.sans_bold, if compact { 10.2 } else { 11.4 }, CYAN);
            label_wrap(
                panel,
                &truncate_chars(&line, if compact { 88 } else { 116 }),
                &f.body_semibold,
                if compact { 13.0 } else { 14.8 },
                BONE,
                Justify::Left,
            );
            if total <= 14 {
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(10.0),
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
                                (24.0, GOLD_BRIGHT)
                            } else if is_past {
                                (12.0, Color::srgba_u8(170, 132, 70, 220))
                            } else {
                                (12.0, Color::srgba_u8(255, 255, 255, 24))
                            };
                            pips.spawn((
                                Node {
                                    width: Val::Px(w),
                                    height: Val::Px(7.0),
                                    border_radius: BorderRadius::all(Val::Px(3.5)),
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
            if !compact {
                label_wrap(
                    panel,
                    "Gold ring = actor · red ring = target · Esc pauses.",
                    &f.body_italic,
                    12.6,
                    Color::srgba_u8(190, 174, 144, 230),
                    Justify::Left,
                );
            }
        });
        return;
    }

    // 1. Engine pauses.
    match game.awaiting.clone() {
        Some(Await::Bottom { count }) => {
            panel_shell(p, layout, height, CYAN_DIM, |panel| {
                header_row(panel, f, layout, "RECLAIM · RETURN", CYAN, None);
                label_wrap(
                    panel,
                    format!(
                        "Pick {} card{} for the bottom of the deck.",
                        count,
                        if count == 1 { "" } else { "s" }
                    ),
                    &f.body_semibold,
                    if compact { 13.5 } else { 16.0 },
                    BONE,
                    Justify::Left,
                );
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
                        column_gap: Val::Px(6.0),
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|r| {
                        label(
                            r,
                            format!("{}/{}", ui.bottom_selected.len(), count),
                            &f.heading_bold,
                            12.0,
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
                                height: Val::Px(if compact { 34.0 } else { 38.0 }),
                                padding: UiRect::px(10.0, 10.0, 2.0, 2.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            "CLEAR",
                            &f.heading_bold,
                            10.6,
                        );
                        if ui.bottom_selected.len() == count {
                            text_button(
                                r,
                                Action::ConfirmBottom,
                                &dark_primary(9.0),
                                Node {
                                    height: Val::Px(if compact { 36.0 } else { 40.0 }),
                                    flex_grow: 1.0,
                                    min_width: Val::Px(0.0),
                                    ..default()
                                },
                                "CONFIRM",
                                &f.heading_black,
                                12.2,
                            );
                        } else {
                            disabled_button(
                                r,
                                Node {
                                    height: Val::Px(if compact { 36.0 } else { 40.0 }),
                                    flex_grow: 1.0,
                                    min_width: Val::Px(0.0),
                                    ..default()
                                },
                                "CONFIRM",
                                &f.heading_bold,
                                11.6,
                            );
                        }
                    });
            });
            return;
        }
        Some(Await::Wager {
            opponent,
            human_is_caster,
            ..
        }) => {
            panel_shell(p, layout, height, CYAN_DIM, |panel| {
                header_row(panel, f, layout, "DUEL · WAGER", CYAN, None);
                let oname = game.players[opponent].name.clone();
                let prompt = if human_is_caster {
                    format!("You challenged {}. Wager one card face down.", oname)
                } else {
                    format!("{} challenged you! Wager one card face down.", oname)
                };
                label_wrap(panel, &prompt, &f.body_semibold, if compact { 13.4 } else { 15.5 }, BONE, Justify::Left);
                label_wrap(
                    panel,
                    "Higher strength wins; loser discards and takes 2 damage.",
                    &f.sans,
                    if compact { 10.8 } else { 12.2 },
                    Color::srgba_u8(200, 186, 160, 232),
                    Justify::Left,
                );
                panel.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                label_wrap(
                    panel,
                    "A=1 · J=11 · Q=12 · K=13 · Joker=14 · Q♠=15",
                    &f.heading_bold,
                    9.8,
                    GOLD,
                    Justify::Left,
                );
            });
            return;
        }
        Some(Await::Steal {
            target,
            replacement,
            ..
        }) => {
            panel_shell(p, layout, height, CYAN_DIM, |panel| {
                header_row(
                    panel,
                    f,
                    layout,
                    if replacement { "KING'S RANSOM" } else { "ROGUE'S HEIST" },
                    CYAN,
                    None,
                );
                let tname = game.players[target].name.clone();
                label_wrap(
                    panel,
                    &format!("Choose a card to take from {} in the prompt.", tname),
                    &f.body_semibold,
                    if compact { 13.4 } else { 15.5 },
                    BONE,
                    Justify::Left,
                );
                label_wrap(
                    panel,
                    if replacement {
                        "Its owner draws a replacement. You remember the rest."
                    } else {
                        "You keep the card and remember the rest of their hand."
                    },
                    &f.sans,
                    if compact { 10.8 } else { 12.2 },
                    Color::srgba_u8(200, 186, 160, 232),
                    Justify::Left,
                );
            });
            return;
        }
        Some(Await::Command {
            caster,
            damage,
            highest,
        }) => {
            panel_shell(p, layout, height, CYAN_DIM, |panel| {
                header_row(panel, f, layout, "QUEEN'S COMMAND", CYAN, None);
                let cname = game.players[caster].name.clone();
                label_wrap(
                    panel,
                    &format!("{} orders you: yield your highest card or take {} damage.", cname, damage),
                    &f.body_semibold,
                    if compact { 13.4 } else { 15.5 },
                    BONE,
                    Justify::Left,
                );
                let tip = if highest.is_cursed_queen() {
                    "Discarding Cursed Queen eliminates you."
                } else if game.players[HUMAN].fire_shield {
                    "Your Fire Shield will reflect the damage."
                } else {
                    "Decide in the prompt."
                };
                label_wrap(
                    panel,
                    tip,
                    &f.sans,
                    if compact { 10.8 } else { 12.2 },
                    Color::srgba_u8(200, 186, 160, 232),
                    Justify::Left,
                );
            });
            return;
        }
        Some(Await::KingGift {
            opponent,
            human_is_caster,
            ..
        }) => {
            panel_shell(p, layout, height, CYAN_DIM, |panel| {
                header_row(panel, f, layout, "KING'S GIFT", CYAN, None);
                let oname = game.players[opponent].name.clone();
                let prompt = if human_is_caster {
                    format!("You drew a card. Choose one to give {}.", oname)
                } else {
                    format!("{} drew a card and sealed a King's Gift. Give one card.", oname)
                };
                label_wrap(panel, &prompt, &f.body_semibold, if compact { 13.4 } else { 15.5 }, BONE, Justify::Left);
                let note = if human_is_caster {
                    "Both gifts are swapped secretly. You receive theirs in return; your turn continues."
                } else {
                    "Both gifts are swapped secretly. You receive theirs in return."
                };
                label_wrap(
                    panel,
                    note,
                    &f.sans,
                    if compact { 10.8 } else { 12.2 },
                    Color::srgba_u8(200, 186, 160, 232),
                    Justify::Left,
                );
            });
            return;
        }
        Some(Await::Reveal { .. }) => {
            panel_shell(p, layout, height, CYAN_DIM, |panel| {
                header_row(panel, f, layout, "QUEEN'S GAZE", CYAN, None);
                label_wrap(
                    panel,
                    "View the revealed hand in the prompt, then continue.",
                    &f.body_semibold,
                    if compact { 13.4 } else { 15.5 },
                    BONE,
                    Justify::Left,
                );
            });
            return;
        }
        None => {}
    }

    // 2. Human's turn.
    if game.phase == Phase::HumanTurn && game.current == HUMAN {
        if ui.stoking {
            panel_shell(p, layout, height, CYAN_DIM, |panel| {
                header_row(
                    panel,
                    f,
                    layout,
                    "STOKE",
                    CYAN,
                    Some(Action::CancelSelection),
                );
                label_wrap(
                    panel,
                    "Choose a card in your hand to discard and draw a replacement. Your turn continues.",
                    &f.body_semibold,
                    if compact { 13.4 } else { 15.5 },
                    BONE,
                    Justify::Left,
                );
                label_wrap(
                    panel,
                    "Cursed Queen cannot be Stoked. Once per turn.",
                    &f.sans,
                    if compact { 10.8 } else { 12.2 },
                    Color::srgba_u8(200, 186, 160, 232),
                    Justify::Left,
                );
                panel.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                label(
                    panel,
                    "DISCARD 1  ·  DRAW 1  ·  KEEP TURN",
                    &f.heading_bold,
                    if compact { 9.6 } else { 10.8 },
                    GOLD_DIM,
                );
            });
            return;
        }
        if let Some(plan) = &ui.plan {
            panel_shell(p, layout, height, CYAN_DIM, |panel| {
                let (title, subtitle, desc) = match &plan.source {
                    PlaySource::BlackPair(spell, pair) => {
                        let info = game.pair_info_for_indices(HUMAN, PairColor::Black, *pair);
                        let pip = info.map(|i| i.pip_sum).unwrap_or(0);
                        let need = game.black_spell_target_count(HUMAN, *spell);
                        (
                            spell.name().to_uppercase(),
                            format!("Pick {} target{}", need, if need == 1 { "" } else { "s" }),
                            format!("{} ({} pips)", spell.description_for(pip), pip),
                        )
                    }
                    PlaySource::JokerCopy { copy, .. } => (
                        format!("JOKER AS {}", copy.name().to_uppercase()),
                        "Pick a target".to_string(),
                        copy_blurb(*copy).to_string(),
                    ),
                    PlaySource::Card(_) => (String::new(), String::new(), String::new()),
                };
                header_row(panel, f, layout, &title, GOLD_BRIGHT, Some(Action::CancelSelection));
                label(panel, &subtitle, &f.sans_bold, if compact { 10.2 } else { 11.4 }, CYAN);
                label_wrap(panel, &desc, &f.body_semibold, if compact { 12.2 } else { 14.4 }, BONE, Justify::Left);
                if plan.need > 1 {
                    let chosen_names: Vec<String> = plan
                        .chosen
                        .iter()
                        .map(|&c| game.players[c].name.clone())
                        .collect();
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
                        if compact { 10.0 } else { 11.2 },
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
                        column_gap: Val::Px(5.0),
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|row| {
                        for &t in &tv.candidates {
                            let name = game.players[t].name.clone();
                            text_button(
                                row,
                                Action::TargetPlayer(t),
                                &dark_secondary(9.0),
                                Node {
                                    height: Val::Px(if compact { 36.0 } else { 42.0 }),
                                    flex_grow: 1.0,
                                    flex_basis: Val::Px(0.0),
                                    min_width: Val::Px(0.0),
                                    ..default()
                                },
                                &name,
                                &f.heading_bold,
                                if compact { 11.2 } else { 13.0 },
                            );
                        }
                    });
            });
            return;
        }

        if let Some(pair) = &ui.pair_mode {
            spawn_pair_mode_panel(p, f, ui, layout, height, pair);
            return;
        }

        if let Some(idx) = ui.selected_card {
            if let Some(card) = game.players[HUMAN].hand.get(idx).copied() {
                spawn_selected_card_panel(p, f, ui, layout, height, idx, card);
                return;
            }
        }

        panel_shell(p, layout, height, human_border, |panel| {
            header_row(panel, f, layout, "YOUR TURN", GOLD_BRIGHT, None);
            label_wrap(
                panel,
                "Pick a card to play. Keep the rest.",
                &f.body_semibold,
                if compact { 13.4 } else { 15.6 },
                BONE,
                Justify::Left,
            );
            let pairs = game.pair_colors(HUMAN);
            let tips = if !pairs.is_empty() {
                let mut parts = Vec::new();
                if pairs.contains(&PairColor::Black) {
                    parts.push("Black Magic");
                }
                if pairs.contains(&PairColor::Red) {
                    parts.push("Protection Magic");
                }
                format!(
                    "Invoke pair magic ({}): select a 3–7, pick a spell, then tap a lit partner.",
                    parts.join(" + ")
                )
            } else {
                "Invoke pair magic with a 3–7 + same-colour A–10 / Joker, or Stoke once per turn.".to_string()
            };
            label_wrap(
                panel,
                &tips,
                &f.sans_bold,
                if compact { 10.8 } else { 12.2 },
                Color::srgba_u8(220, 204, 174, 238),
                Justify::Left,
            );
            panel.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            spawn_global_stoke_button(panel, f, layout, game);
            if game.can_pass(HUMAN) {
                text_button(
                    panel,
                    Action::PassTurn,
                    &dark_secondary(9.0),
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(if compact { 36.0 } else { 42.0 }),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    "PASS · NO LEGAL PLAY",
                    &f.heading_black,
                    if compact { 11.4 } else { 13.0 },
                );
            } else {
                label(
                    panel,
                    format!(
                        "TURN {}  ·  DECK {}  ·  STAKE {}",
                        game.turn_number,
                        game.deck.len(),
                        game.heat
                    ),
                    &f.heading_bold,
                    if compact { 9.6 } else { 10.6 },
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
            panel_shell(p, layout, height, GOLD_DIM, |panel| {
                header_row(panel, f, layout, &format!("{} IS SCHEMING", cur.name.to_uppercase()), GOLD, None);
                if !compact {
                    label(panel, &cur.title, &f.body_italic, 14.0, MUTED);
                }
                label(
                    panel,
                    &format!("Weighing {} cards…", cur.hand.len()),
                    &f.body_semibold,
                    if compact { 13.4 } else { 15.6 },
                    BONE,
                );
                panel.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                let mut bits = Vec::new();
                if game.hex_target() == Some(game.current) {
                    bits.push("Hexed (+1 dmg)".to_string());
                }
                if cur.ward > 0 {
                    bits.push(format!("{} Ward", cur.ward));
                }
                if cur.fire_shield {
                    bits.push("Fire Shield".to_string());
                }
                if cur.court_ward {
                    bits.push("Court Ward".to_string());
                }
                let status = if bits.is_empty() {
                    "No active effects.".to_string()
                } else {
                    format!("Active: {}.", bits.join(" · "))
                };
                label_wrap(
                    panel,
                    &status,
                    &f.sans_bold,
                    if compact { 10.6 } else { 12.0 },
                    Color::srgba_u8(200, 186, 160, 228),
                    Justify::Left,
                );
            });
        }
        Phase::Resolving => {
            panel_shell(p, layout, height, CYAN_DIM, |panel| {
                header_row(panel, f, layout, "THE SPELL UNFOLDS", CYAN, None);
                label_wrap(
                    panel,
                    "Follow the glowing prompt to continue.",
                    &f.body_semibold,
                    if compact { 13.4 } else { 15.6 },
                    BONE,
                    Justify::Left,
                );
            });
        }
        Phase::GameOver => {
            panel_shell(p, layout, height, GOLD_DIM, |panel| {
                header_row(panel, f, layout, "ROUND OVER", GOLD_BRIGHT, None);
                label_wrap(
                    panel,
                    "The cards have spoken.",
                    &f.body_semibold,
                    if compact { 13.4 } else { 15.6 },
                    BONE,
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
    // ids: 0 A♠, 1 2♠, 12 K♠, 11 Cursed Queen, 13 A♥, 14 2♥, 22 10♥, 24 Q♥, 25 K♥,
    // 26 A♦, 27 2♦, 28 3♦, 29 4♦, 30 5♦, 32 7♦, 38 K♦, 39 A♣, 40 2♣,
    // 41 3♣, 42 4♣, 44 6♣, 46 8♣, 47 9♣, 50 Q♣, 51 K♣, 52 Joker, 53 Joker.

    fn table(hands: [Vec<Card>; 4], discard: Vec<Card>) -> Game {
        let mut g = Game::new_game(99);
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
        g.heat = 0;
        g.hex = None;
        g.winners.clear();
        g.end_reason = None;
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
        ui.pair_mode = None;
        ui.plan = None;
        ui.bottom_selected.clear();
        ui.dirty = false;
        ui.ai_pending_serial = None;
        ui
    }

    #[test]
    fn hand_spread_directions_open_around_the_hovered_card() {
        // Cards left of the hovered card slide left; cards right slide right.
        assert_eq!(hand_spread_direction(0, Some(2)), -1.0);
        assert_eq!(hand_spread_direction(1, Some(2)), -1.0);
        assert_eq!(hand_spread_direction(2, Some(2)), 0.0);
        assert_eq!(hand_spread_direction(3, Some(2)), 1.0);
        assert_eq!(hand_spread_direction(4, Some(2)), 1.0);
        // At rest, and for the first/last card hovered, directions are sane.
        assert_eq!(hand_spread_direction(1, None), 0.0);
        assert_eq!(hand_spread_direction(0, Some(0)), 0.0);
        assert_eq!(hand_spread_direction(1, Some(0)), 1.0);
        assert_eq!(hand_spread_direction(0, Some(1)), -1.0);
        assert!(HAND_HOVER_LIFT > 12.0, "hover lift must clear the fan more than the old 12 px");
        assert!(HAND_FAN_SPREAD > 0.0, "neighbours spread sideways on hover");
    }

    #[test]
    fn hand_fan_offsets_fill_area_and_overlap_when_crowded() {
        let w = HAND_CARD_W;
        assert!((w * 1.4 - HAND_CARD_H).abs() < 0.001, "hand cards keep the 5:7 card aspect");
        assert!((HAND_CARD_H + 22.0 + 4.0) <= 246.0 - 13.0, "fan fills the hand zone height");
        // A single card is centred.
        let one = hand_fan_offsets(1, HAND_FAN_W, w);
        assert_eq!(one.len(), 1);
        assert!((one[0] + w / 2.0 - HAND_FAN_W / 2.0).abs() < 0.01);
        // Two or three cards sit side by side without overlapping.
        for n in 2..=3 {
            let o = hand_fan_offsets(n, HAND_FAN_W, w);
            assert_eq!(o.len(), n);
            assert!(o[1] - o[0] > w, "n={n} should not overlap");
            assert!(o[0] >= 0.0 && o[n - 1] + w <= HAND_FAN_W + 0.01);
        }
        // Four or more cards exactly fill the width by overlapping.
        for n in 4..=10 {
            let o = hand_fan_offsets(n, HAND_FAN_W, w);
            assert_eq!(o.len(), n);
            assert!(o[0].abs() < 0.01, "n={n} starts at the left edge");
            assert!((o[n - 1] + w - HAND_FAN_W).abs() < 0.01, "n={n} ends at the right edge");
            for i in 1..n {
                assert!(o[i] > o[i - 1], "n={n} keeps card order");
                assert!(o[i] - o[i - 1] < w, "n={n} cards overlap");
            }
        }
    }

    #[test]
    fn selecting_and_playing_an_eight() {
        // 8♣, K♠, 4♦ | K♥, 7♥, 4♥, 2♣ | ...
        let mut ui = ui_for(table(
            [vec![c(46), c(12), c(29)], vec![c(25), c(19), c(16)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::PlayEight(0));
        assert_eq!(ui.game.players[HUMAN].ward, 3);
        assert_eq!(ui.game.players[HUMAN].hand, vec![c(12), c(29)]);
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 1);
        assert!(ui.selected_card.is_none() && ui.plan.is_none() && ui.overlay.is_none());
    }

    #[test]
    fn ninth_wave_and_stoke_play_through_the_action_panel() {
        // 9♠, 3♣, 4♣ | ...
        let mut ui = ui_for(table(
            [vec![c(8), c(41), c(42)], vec![c(25), c(19)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::PlayNine(0));
        assert_eq!(ui.game.players[1].hp, MAX_HP - 1);
        assert_eq!(ui.game.players[2].hp, MAX_HP - 1);
        assert_eq!(ui.game.players[3].hp, MAX_HP - 1);
        assert_eq!(ui.game.phase, Phase::AiTurn);

        // Stoke is a global once-per-turn action: choose any card to discard,
        // draw a replacement, and keep the turn.
        let mut ui = ui_for(table(
            [vec![c(41), c(42), c(29)], vec![c(25), c(19)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::BeginStoke);
        assert!(ui.stoking);
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.game.players[HUMAN].hand.len(), 3, "discarded 1, drew 1");
        assert!(!ui.game.players[HUMAN].hand.contains(&c(41)));
        assert_eq!(ui.game.phase, Phase::HumanTurn, "Stoke does not end the turn");
        assert_eq!(ui.game.current, HUMAN);
        assert_eq!(ui.selected_card, None);
        assert!(!ui.stoking);
        assert!(ui.game.players[HUMAN].stoked_this_turn);
        assert_eq!(ui.game.players[HUMAN].hand, vec![c(42), c(29), c(0)]);
        // With Stoke spent, 4♦ has no pair and is no longer selectable,
        // while 4♣ can still pair with the drawn A♠ and A♠ itself is playable.
        assert!(ui.game.card_action_available(HUMAN, 0), "4♣ + A♠ pair remains");
        assert!(!ui.game.card_action_available(HUMAN, 1), "unmatched 4♦ is not selectable");
        assert!(ui.game.card_action_available(HUMAN, 2));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::HandCard(2));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert_eq!(ui.game.players[1].hp, MAX_HP - 2, "drawn Ace Fireball still lands");
        assert_eq!(ui.game.phase, Phase::AiTurn);
    }

    #[test]
    fn global_stoke_works_on_any_card_but_not_cursed_queen() {
        let mut ui = ui_for(table(
            [vec![c(12), c(11), c(29)], vec![c(25), c(19)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::BeginStoke);
        assert!(ui.stoking);
        // Cursed Queen cannot be selected for Stoke.
        dispatch_action(&mut ui, Action::HandCard(1));
        assert!(ui.stoking);
        assert_eq!(ui.game.players[HUMAN].hand, vec![c(12), c(11), c(29)]);
        // A non-magic King can be Stoked; A♠ is drawn and the turn continues.
        dispatch_action(&mut ui, Action::HandCard(0));
        assert!(!ui.stoking);
        assert!(ui.game.players[HUMAN].stoked_this_turn);
        assert_eq!(ui.game.players[HUMAN].hand, vec![c(11), c(29), c(0)]);
        assert_eq!(ui.game.phase, Phase::HumanTurn);
        assert_eq!(ui.game.current, HUMAN);
    }

    #[test]
    fn reclaim_flow_requires_one_bottom_choice_and_buries_cursed_queen_safely() {
        // 10♥, Cursed Queen, 6♠, 4♦ | opponents
        let mut ui = ui_for(table(
            [vec![c(22), c(11), c(5), c(29)], vec![c(25), c(19), c(16)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::PlayTen(0));
        assert_eq!(ui.selected_card, None);
        assert!(matches!(ui.game.awaiting, Some(Await::Bottom { count: 1 })));
        assert_eq!(ui.game.phase, Phase::Resolving);
        assert_eq!(ui.game.players[HUMAN].hand.len(), 6, "3 kept + 3 drawn");

        // Confirm with nothing chosen is ignored.
        dispatch_action(&mut ui, Action::ConfirmBottom);
        assert!(matches!(ui.game.awaiting, Some(Await::Bottom { count: 1 })));

        // Mark Cursed Queen, confirm.
        let q_idx = ui.game.players[HUMAN].hand.iter().position(|x| *x == c(11)).unwrap();
        dispatch_action(&mut ui, Action::HandCard(q_idx));
        assert_eq!(ui.bottom_selected, vec![q_idx]);
        dispatch_action(&mut ui, Action::ConfirmBottom);
        assert!(ui.game.awaiting.is_none());
        assert_eq!(ui.game.players[HUMAN].hand.len(), 5);
        assert_eq!(ui.game.deck.back(), Some(&c(11)));
        assert!(ui.game.players[HUMAN].alive, "returning Cursed Queen to the bottom is safe");
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 1);
    }

    #[test]
    fn ace_target_selection_and_fireball() {
        // A♠, K♠, 4♦ | ...
        let mut ui = ui_for(table(
            [vec![c(0), c(12), c(29)], vec![c(25), c(19), c(16)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        let tv = compute_target_view(&ui);
        assert!(tv.candidates.contains(&1) && tv.candidates.contains(&2) && tv.candidates.contains(&3));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert_eq!(ui.game.players[1].hp, MAX_HP - 2);
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 1);
        assert_eq!(ui.game.players[HUMAN].hand, vec![c(12), c(29)]);
        assert!(ui.selected_card.is_none());
    }

    #[test]
    fn jack_target_opens_guess_overlay_and_resolves() {
        // J♠, 4♦, 2♦ | Morvan holds 7♥ among others
        let mut ui = ui_for(table(
            [vec![c(10), c(29), c(27)], vec![c(25), c(19), c(16)], vec![c(33), c(34)], vec![c(48), c(50)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(matches!(ui.overlay, Some(Overlay::Guess { target: 1, .. })));
        assert!(ui.game.players[1].alive, "guess not yet made");
        // Cancelling keeps the card selected.
        dispatch_action(&mut ui, Action::CancelGuess);
        assert!(ui.overlay.is_none());
        assert_eq!(ui.selected_card, Some(0));
        // Try again and guess correctly (7♥ = 19): discard + 2 damage.
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        dispatch_action(&mut ui, Action::Guess(Guess::Seven));
        assert!(ui.game.players[1].alive, "10 HP absorbs a Jack hit");
        assert_eq!(ui.game.players[1].hp, MAX_HP - 2);
        assert!(!ui.game.players[1].hand.contains(&c(19)), "guessed card discarded");
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP);
        assert!(ui.overlay.is_none() && ui.selected_card.is_none());
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 1);
    }

    #[test]
    fn court_cards_self_cast_and_target_through_ui() {
        // K♣ King's Standard: Action::PlayCourt deals 1 to every rival and
        // raises 3 Ward.
        let mut ui = ui_for(table(
            [vec![c(51), c(29)], vec![c(25), c(19)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::PlayCourt(0));
        assert_eq!(ui.game.players[1].hp, MAX_HP - 1);
        assert_eq!(ui.game.players[2].hp, MAX_HP - 1);
        assert_eq!(ui.game.players[3].hp, MAX_HP - 1);
        assert_eq!(ui.game.players[HUMAN].ward, 3);
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert!(ui.selected_card.is_none() && ui.plan.is_none());

        // J♥ Jack's Vow: heal 2 + 2 Ward as a self-cast court card.
        let mut ui = ui_for(table(
            [vec![c(23), c(29)], vec![c(25), c(19)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        ui.game.players[HUMAN].hp = 6;
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::PlayCourt(0));
        assert_eq!(ui.game.players[HUMAN].hp, 8);
        assert_eq!(ui.game.players[HUMAN].ward, 2);

        // K♠ King's Hex: targeted via the arena panel.
        let mut ui = ui_for(table(
            [vec![c(12), c(29)], vec![c(25), c(19)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        let tv = compute_target_view(&ui);
        assert!(tv.candidates.contains(&1) && tv.candidates.contains(&2) && tv.candidates.contains(&3));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert_eq!(ui.game.hex_target(), Some(1));
        assert_eq!(ui.game.phase, Phase::AiTurn);

        // K♥ King's Gift draws before swapping, so it can be played alone.
        let mut ui = ui_for(table(
            [vec![c(25)], vec![c(19), c(16)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        assert!(ui.game.card_action_available(HUMAN, 0));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        let tv = compute_target_view(&ui);
        assert!(tv.candidates.contains(&1));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(matches!(ui.game.awaiting, Some(Await::KingGift { .. })));

        // Q♣ Queen's Command on a healthy AI target: it refuses and takes 2.
        let mut ui = ui_for(table(
            [vec![c(50), c(29)], vec![c(25), c(19)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert_eq!(ui.game.players[1].hp, MAX_HP - 2);
        assert_eq!(ui.game.players[HUMAN].hand, vec![c(29)]);
        assert_eq!(ui.game.phase, Phase::AiTurn);
    }

    #[test]
    fn joker_copy_fireball_and_duel_target_plans() {
        // Copy Ace via plan -> target -> damage.
        let mut ui = ui_for(table(
            [vec![c(JOKER_A), c(12), c(29)], vec![c(25), c(19), c(16)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::OpenJokerChooser(0));
        dispatch_action(&mut ui, Action::ChooseJokerCopy(CopySpell::Ace));
        assert!(matches!(ui.plan, Some(TargetPlan { need: 1, .. })));
        dispatch_action(&mut ui, Action::TargetPlayer(2));
        assert_eq!(ui.game.players[2].hp, MAX_HP - 2);
        assert_eq!(ui.game.phase, Phase::AiTurn);

        // Copy Two via plan -> target -> Await::Wager; the borrowed duel resolves.
        let mut ui = ui_for(table(
            [vec![c(JOKER_A), c(12), c(29)], vec![c(25), c(19), c(16)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::OpenJokerChooser(0));
        dispatch_action(&mut ui, Action::ChooseJokerCopy(CopySpell::Two));
        assert!(matches!(
            ui.plan,
            Some(TargetPlan {
                source: PlaySource::JokerCopy { copy: CopySpell::Two, .. },
                ..
            })
        ));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(matches!(ui.game.awaiting, Some(Await::Wager { human_is_caster: true, .. })));
        let k_idx = ui.game.players[HUMAN].hand.iter().position(|x| *x == c(12)).unwrap();
        dispatch_action(&mut ui, Action::ChooseWager(k_idx));
        assert!(ui.game.awaiting.is_none());
        assert!(ui.plan.is_none() && ui.selected_card.is_none());
        assert!(ui.game.log.iter().any(|l| l.text.contains("wagers")));
        assert_eq!(ui.game.phase, Phase::AiTurn);

        // The Joker's menu offers only the five basic spells.
        assert_eq!(CopySpell::ALL.len(), 5);
        for copy in CopySpell::ALL {
            assert!(!copy.name().contains("Jack"));
            assert!(!copy.name().contains("Queen"));
            assert!(!copy.name().contains("King"));
            assert!(!copy.name().contains("Hex"));
        }
    }

    #[test]
    fn non_face_partner_invokes_black_magic_through_ui() {
        // Select the 3♣ pair magic card, choose Cursed Fireball, then pick
        // the A♠ partner. Directly clicking rivals finishes the two targets.
        let mut ui = ui_for(table(
            [vec![c(41), c(0), c(29), c(19)], vec![c(25), c(14)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        assert_eq!(ui.game.pair_info_for(HUMAN, PairColor::Black).unwrap().indices, [0, 1]);
        dispatch_action(&mut ui, Action::HandCard(0)); // select 3♣
        assert_eq!(ui.selected_card, Some(0));
        assert!(ui.overlay.is_none(), "pair magic no longer opens a modal pair picker");
        dispatch_action(
            &mut ui,
            Action::ChoosePairSpell(PairSpell::Black(BlackSpell::CursedFireball)),
        );
        let mode = ui.pair_mode.clone().expect("pair selection mode");
        assert_eq!(mode.magic_idx, 0);
        assert_eq!(mode.spell, PairSpell::Black(BlackSpell::CursedFireball));
        assert!(mode.partner.is_none());
        assert!(ui.overlay.is_none());
        assert_eq!(ui.selected_card, Some(0), "the chosen spell card stays selected");
        assert!(compute_target_view(&ui).candidates.is_empty(), "no targets before a partner is chosen");

        // Ineligible partner (red 4♦) is ignored during pair selection.
        dispatch_action(&mut ui, Action::HandCard(2));
        assert!(ui.pair_mode.as_ref().unwrap().partner.is_none());

        // Eligible partner A♠ selects and deselects by clicking it again.
        dispatch_action(&mut ui, Action::HandCard(1));
        assert_eq!(ui.pair_mode.as_ref().unwrap().partner, Some(1));
        assert_eq!(compute_target_view(&ui).candidates, vec![1, 2, 3]);
        dispatch_action(&mut ui, Action::HandCard(1));
        assert!(ui.pair_mode.as_ref().unwrap().partner.is_none(), "clicking the partner again deselects it");
        assert_eq!(ui.pair_mode.as_ref().unwrap().magic_idx, 0, "the spell card stays chosen");
        dispatch_action(&mut ui, Action::HandCard(1));

        // Clicking a hostile target starts the two-target plan directly.
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(ui.pair_mode.is_none());
        assert!(ui.selected_card.is_none());
        assert!(matches!(
            ui.plan,
            Some(TargetPlan { source: PlaySource::BlackPair(BlackSpell::CursedFireball, [0, 1]), need: 2, .. })
        ));
        dispatch_action(&mut ui, Action::TargetPlayer(2));
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP - 1, "A♠ + 3♣ = 4 pips = 1 HP");
        assert_eq!(ui.game.players[1].hp, MAX_HP - 1, "low-tier Cursed Fireball deals 1");
        assert_eq!(ui.game.players[2].hp, MAX_HP - 1);
        assert!(ui.game.discard.contains(&c(0)) && ui.game.discard.contains(&c(41)));
        assert!(ui.game.players[HUMAN].hand.contains(&c(29)) && ui.game.players[HUMAN].hand.contains(&c(19)));
        assert!(ui.plan.is_none() && ui.selected_card.is_none() && ui.pair_mode.is_none());
        assert_eq!(ui.game.phase, Phase::AiTurn);
    }

    #[test]
    fn cursed_fireball_can_target_the_last_remaining_rival() {
        // Only Morvan remains: Cursed Fireball asks for one target and CAST
        // leads to a one-target plan.
        let human_hand = || vec![c(41), c(0), c(29), c(19)]; // 3♣, A♠, 4♦, 7♥
        let make_ui = || {
            let mut g = table(
                [
                    human_hand(),
                    vec![c(25), c(14)],
                    vec![c(33)],
                    vec![c(48)],
                ],
                vec![],
            );
            g.players[2].alive = false;
            g.players[3].alive = false;
            ui_for(g)
        };

        let mut ui = make_ui();
        dispatch_action(&mut ui, Action::HandCard(0)); // select 3♣
        dispatch_action(
            &mut ui,
            Action::ChoosePairSpell(PairSpell::Black(BlackSpell::CursedFireball)),
        );
        assert!(ui.pair_mode.is_some(), "Cursed Fireball is available with one enemy left");
        dispatch_action(&mut ui, Action::HandCard(1)); // A♠ partner
        let tv = compute_target_view(&ui);
        assert_eq!(tv.need, 1);
        assert_eq!(tv.candidates, vec![1]);
        dispatch_action(&mut ui, Action::FinalizePairSpell);
        assert!(matches!(
            ui.plan,
            Some(TargetPlan {
                source: PlaySource::BlackPair(BlackSpell::CursedFireball, [0, 1]),
                need: 1,
                ..
            })
        ));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(ui.plan.is_none() && ui.pair_mode.is_none());
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP - 1);
        assert_eq!(ui.game.players[1].hp, MAX_HP - 1);
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 1);

        // Directly clicking the last rival while the pair is ready also
        // resolves the one-target spell immediately.
        let mut ui = make_ui();
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(
            &mut ui,
            Action::ChoosePairSpell(PairSpell::Black(BlackSpell::CursedFireball)),
        );
        dispatch_action(&mut ui, Action::HandCard(1));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(ui.plan.is_none() && ui.pair_mode.is_none());
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP - 1);
        assert_eq!(ui.game.players[1].hp, MAX_HP - 1);
        assert_eq!(ui.game.phase, Phase::AiTurn);
    }

    #[test]
    fn black_and_red_pair_flows() {
        // Black pair: select 3♣, choose Lesser Evil, pick 4♣, finalize -> plan.
        let mut ui = ui_for(table(
            [vec![c(41), c(42), c(44), c(19), c(46)], vec![c(25), c(14)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(
            &mut ui,
            Action::ChoosePairSpell(PairSpell::Black(BlackSpell::LesserEvil)),
        );
        assert!(ui.pair_mode.is_some());
        dispatch_action(&mut ui, Action::HandCard(1));
        assert_eq!(ui.pair_mode.as_ref().unwrap().partner, Some(1));
        dispatch_action(&mut ui, Action::FinalizePairSpell);
        assert!(ui.pair_mode.is_none());
        assert!(matches!(
            ui.plan,
            Some(TargetPlan {
                source: PlaySource::BlackPair(BlackSpell::LesserEvil, [0, 1]),
                need: 1,
                ..
            })
        ));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP - 1, "pip 7 = 1 self-damage");
        assert_eq!(ui.game.players[1].hp, MAX_HP - 2);
        assert!(ui.plan.is_none());
        assert!(ui.game.players[1].hand.is_empty() || !ui.game.players[1].hand.contains(&c(25)), "highest card stripped");
        assert_eq!(ui.game.players[HUMAN].hand.len(), 3, "pair spent, 3 cards remain");
        assert_eq!(ui.game.phase, Phase::AiTurn);

        // Red pair: select 4♥, choose Mending Bubble, pick 3♥, finalize heals.
        let mut ui = ui_for(table(
            [vec![c(15), c(16), c(29), c(19)], vec![c(25), c(14)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        ui.game.players[HUMAN].hp = 5;
        dispatch_action(&mut ui, Action::HandCard(1));
        dispatch_action(
            &mut ui,
            Action::ChoosePairSpell(PairSpell::Red(RedSpell::MendingBubble)),
        );
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.pair_mode.as_ref().unwrap().partner, Some(0));
        dispatch_action(&mut ui, Action::FinalizePairSpell);
        assert!(ui.pair_mode.is_none());
        assert!(ui.plan.is_none());
        assert!(ui.overlay.is_none());
        assert_eq!(ui.game.players[HUMAN].hp, 8, "pip 7 heals 3");
        assert_eq!(ui.game.players[HUMAN].hand.len(), 2);
        assert_eq!(ui.game.phase, Phase::AiTurn);

        // Cursed Fireball: selecting the pair then CAST enters a two-target plan,
        // collecting distinct targets one at a time.
        let mut ui = ui_for(table(
            [vec![c(41), c(42), c(29), c(19), c(46)], vec![c(25), c(14)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(
            &mut ui,
            Action::ChoosePairSpell(PairSpell::Black(BlackSpell::CursedFireball)),
        );
        dispatch_action(&mut ui, Action::HandCard(1));
        dispatch_action(&mut ui, Action::FinalizePairSpell);
        assert!(matches!(ui.plan, Some(TargetPlan { need: 2, .. })));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(ui.plan.is_some(), "still waiting for a second target");
        let tv = compute_target_view(&ui);
        assert!(!tv.candidates.contains(&1) && tv.chosen == vec![1] && tv.need == 2);
        dispatch_action(&mut ui, Action::TargetPlayer(1)); // toggle off
        assert_eq!(ui.plan.as_ref().map(|p| p.chosen.len()), Some(0));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        dispatch_action(&mut ui, Action::TargetPlayer(2));
        assert!(ui.plan.is_none());
        assert_eq!(ui.game.players[1].hp, MAX_HP - 1);
        assert_eq!(ui.game.players[2].hp, MAX_HP - 1);
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP - 1);
        assert_eq!(ui.game.phase, Phase::AiTurn);
    }

    #[test]
    fn pair_mode_lets_player_choose_pips_and_deselect_partner() {
        // Hand: 3♣, A♠, 7♣, 10♠, K♠. Only pairs containing the chosen 3♣
        // are offered; the face card K♠ stays ineligible and dimmed.
        let mut ui = ui_for(table(
            [
                vec![c(41), c(0), c(45), c(9), c(12)],
                vec![c(25), c(14)],
                vec![c(33), c(34)],
                vec![c(48), c(49)],
            ],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0)); // select 3♣
        dispatch_action(
            &mut ui,
            Action::ChoosePairSpell(PairSpell::Black(BlackSpell::CursedFireball)),
        );
        let mode = ui.pair_mode.clone().unwrap();
        assert_eq!(mode.magic_idx, 0);
        assert!(mode.partner_eligible(&ui.game, 1), "A♠ is a legal partner");
        assert!(mode.partner_eligible(&ui.game, 2), "7♣ is a legal partner");
        assert!(mode.partner_eligible(&ui.game, 3), "10♠ is a legal partner");
        assert!(!mode.partner_eligible(&ui.game, 4), "K♠ is a face card and cannot pair");
        assert!(!mode.partner_eligible(&ui.game, 0));

        // Clicking the face card is ignored while in pair selection mode.
        dispatch_action(&mut ui, Action::HandCard(4));
        assert!(ui.pair_mode.as_ref().unwrap().partner.is_none());

        // 3♣ + 7♣ = 10 pips (mid); clicking another eligible card switches partner.
        dispatch_action(&mut ui, Action::HandCard(2));
        assert_eq!(ui.pair_mode.as_ref().unwrap().partner, Some(2));
        assert_eq!(
            ui.game.pair_info_for_indices(HUMAN, PairColor::Black, [0, 2]).unwrap().pip_sum,
            10
        );
        dispatch_action(&mut ui, Action::HandCard(3));
        assert_eq!(ui.pair_mode.as_ref().unwrap().partner, Some(3));
        assert_eq!(
            ui.game.pair_info_for_indices(HUMAN, PairColor::Black, [0, 3]).unwrap().pip_sum,
            13
        );

        // The CHANGE PAIR action also clears the partner.
        dispatch_action(&mut ui, Action::ClearPairPartner);
        assert!(ui.pair_mode.as_ref().unwrap().partner.is_none());
        dispatch_action(&mut ui, Action::HandCard(3));

        // Clicking the chosen partner again deselects it; the spell card stays.
        dispatch_action(&mut ui, Action::HandCard(3));
        assert!(ui.pair_mode.as_ref().unwrap().partner.is_none());
        assert_eq!(ui.selected_card, Some(0));

        // Change spell returns to the three-spell list for the same 3♣.
        dispatch_action(&mut ui, Action::ChangePairSpell);
        assert!(ui.pair_mode.is_none());
        assert_eq!(ui.selected_card, Some(0));

        // Re-enter, pick the low pair (3♣ + A♠ = 4 pips): low-tier blast 1.
        dispatch_action(
            &mut ui,
            Action::ChoosePairSpell(PairSpell::Black(BlackSpell::CursedFireball)),
        );
        dispatch_action(&mut ui, Action::HandCard(1));
        assert_eq!(ui.pair_mode.as_ref().unwrap().partner, Some(1));
        dispatch_action(&mut ui, Action::FinalizePairSpell);
        assert!(matches!(
            ui.plan,
            Some(TargetPlan { source: PlaySource::BlackPair(BlackSpell::CursedFireball, [0, 1]), .. })
        ));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        dispatch_action(&mut ui, Action::TargetPlayer(2));
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP - 1);
        assert_eq!(ui.game.players[1].hp, MAX_HP - 1, "4 pips = low tier blast 1");
        assert_eq!(ui.game.players[2].hp, MAX_HP - 1);
        assert!(ui.game.discard.contains(&c(41)) && ui.game.discard.contains(&c(0)));
        assert!(ui.game.players[HUMAN].hand.contains(&c(45)) && ui.game.players[HUMAN].hand.contains(&c(9)));

        // High-pip red pair: 7♥ + 10♥ = 17 pips heals 5 with Mending Bubble.
        let mut ui = ui_for(table(
            [vec![c(15), c(16), c(19), c(22)], vec![c(25), c(14)], vec![c(33), c(34)], vec![c(35), c(36)]],
            vec![],
        ));
        ui.game.players[HUMAN].hp = 4;
        dispatch_action(&mut ui, Action::HandCard(2)); // select 7♥
        dispatch_action(
            &mut ui,
            Action::ChoosePairSpell(PairSpell::Red(RedSpell::MendingBubble)),
        );
        dispatch_action(&mut ui, Action::HandCard(3)); // 10♥ -> 17 pips
        assert_eq!(ui.pair_mode.as_ref().unwrap().partner, Some(3));
        assert_eq!(
            ui.game.pair_info_for_indices(HUMAN, PairColor::Red, [2, 3]).unwrap().pip_sum,
            17
        );
        // Clicking the paired partner deselects it; the magic card remains lifted.
        dispatch_action(&mut ui, Action::HandCard(3));
        assert!(ui.pair_mode.as_ref().unwrap().partner.is_none());
        // Clicking the lifted magic card again cancels the whole pair selection.
        dispatch_action(&mut ui, Action::HandCard(2));
        assert!(ui.pair_mode.is_none() && ui.selected_card.is_none());

        // Redo and finalize the 17-pip Mending Bubble.
        dispatch_action(&mut ui, Action::HandCard(2));
        dispatch_action(
            &mut ui,
            Action::ChoosePairSpell(PairSpell::Red(RedSpell::MendingBubble)),
        );
        dispatch_action(&mut ui, Action::HandCard(3));
        dispatch_action(&mut ui, Action::FinalizePairSpell);
        assert_eq!(ui.game.players[HUMAN].hp, 9, "17 pips = high tier heal 5");
        assert!(ui.game.discard.contains(&c(19)) && ui.game.discard.contains(&c(22)));
        assert_eq!(ui.game.players[HUMAN].hand.len(), 2);
        assert_eq!(ui.game.phase, Phase::AiTurn);
    }

    #[test]
    fn duel_wager_flow_from_human_action() {
        // 2♥, K♠, 4♦, 5♣ | Morvan: 7♥, 4♥, 8♣ (all below K)
        let mut ui = ui_for(table(
            [vec![c(14), c(12), c(29), c(4)], vec![c(19), c(16), c(46)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(matches!(
            ui.game.awaiting,
            Some(Await::Wager { opponent: 1, human_is_caster: true, .. })
        ));
        assert_eq!(ui.game.phase, Phase::Resolving);
        let k_idx = ui.game.players[HUMAN].hand.iter().position(|x| *x == c(12)).unwrap();
        dispatch_action(&mut ui, Action::ChooseWager(k_idx));
        assert_eq!(ui.game.players[1].hp, MAX_HP - 2);
        assert!(ui.game.players[HUMAN].hand.contains(&c(12)), "winner keeps the wager");
        assert_eq!(ui.game.players[HUMAN].hand.len(), 3);
        assert!(ui.game.awaiting.is_none());
        assert_eq!(ui.game.phase, Phase::AiTurn);
    }

    #[test]
    fn ai_duel_on_human_prompts_for_wager_and_resolves() {
        // Human: K♠, 4♦, 5♣ ; Morvan: 2♠, A♥, 3♣, 4♣
        let mut g = table(
            [vec![c(12), c(29), c(4)], vec![c(1), c(13), c(41), c(42)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        );
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_two(1, 0, HUMAN);
        let mut ui = ui_for(g);
        assert!(matches!(ui.game.awaiting, Some(Await::Wager { opponent: 1, human_is_caster: false, .. })));
        let k_idx = ui.game.players[HUMAN].hand.iter().position(|x| *x == c(12)).unwrap();
        dispatch_action(&mut ui, Action::ChooseWager(k_idx));
        assert_eq!(ui.game.players[1].hp, MAX_HP - 2, "human's King beats Morvan's Ace wager");
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP);
        assert!(ui.game.awaiting.is_none());
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 2);
    }

    #[test]
    fn king_gift_flow_gives_cursed_queen_safely() {
        // K♥, Cursed Queen, 4♦, 5♣ | Morvan: 3♣, 7♥...
        let mut ui = ui_for(table(
            [vec![c(25), c(11), c(29), c(4)], vec![c(41), c(19), c(16)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert!(matches!(
            ui.game.awaiting,
            Some(Await::KingGift { opponent: 1, human_is_caster: true, .. })
        ));
        let q_idx = ui.game.players[HUMAN].hand.iter().position(|x| *x == c(11)).unwrap();
        dispatch_action(&mut ui, Action::ChooseGift(q_idx));
        assert!(ui.game.players[HUMAN].alive, "gifting Cursed Queen is safe");
        assert!(ui.game.players[1].hand.contains(&c(11)));
        assert!(!ui.game.players[HUMAN].hand.contains(&c(11)));
        assert!(ui.game.players[HUMAN].hand.contains(&c(41)), "Morvan's lowest card (3♣) arrives");
        assert!(ui.game.awaiting.is_none());
        assert!(ui.game.human_notes.get(&1).map(|v| v.contains(&c(11))).unwrap_or(false));
        assert_eq!(ui.game.players[HUMAN].hand.len(), 4, "King played, 1 drawn, Queen given, 3♣ received");
        assert!(matches!(ui.game.awaiting, None));
        // King's Gift does not end the turn: the drawn A♠ can still be played.
        assert_eq!(ui.game.phase, Phase::HumanTurn);
        assert_eq!(ui.game.current, HUMAN);
        assert_eq!(ui.game.players[HUMAN].hand, vec![c(29), c(4), c(0), c(41)]);
        dispatch_action(&mut ui, Action::HandCard(2));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        assert_eq!(ui.game.players[1].hp, MAX_HP - 2, "drawn A♠ Fireball finishes the turn");
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 1);
    }

    #[test]
    fn queen_gaze_flow_reveals_and_remembers() {
        // Q♦, 4♦, 5♣ | Morvan: K♥, 7♥, 4♥
        let mut ui = ui_for(table(
            [vec![c(37), c(29), c(4)], vec![c(25), c(19), c(16)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        let cards = match ui.game.awaiting.clone() {
            Some(Await::Reveal { cards, .. }) => cards,
            other => panic!("expected reveal, got {:?}", other),
        };
        assert_eq!(cards, vec![c(25), c(19), c(16)]);
        assert!(ui.overlay.is_none());
        // Hand clicks are ignored while the reveal is pending.
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::AckReveal);
        assert!(ui.game.awaiting.is_none());
        assert_eq!(ui.game.human_notes.get(&1).cloned().unwrap_or_default(), vec![c(25), c(19), c(16)]);
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.players[HUMAN].hand.len(), 2);
    }

    #[test]
    fn rogue_heist_flow_steals_chosen_card() {
        // 3♣, 4♣, 6♠, 7♥, 8♣ | Morvan: K♥, 7♥... (avoid clash) -> K♥, 9♥, 4♥
        let mut ui = ui_for(table(
            [vec![c(41), c(42), c(44), c(16), c(46)], vec![c(25), c(21), c(17), c(40)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(
            &mut ui,
            Action::ChoosePairSpell(PairSpell::Black(BlackSpell::RoguesHeist)),
        );
        dispatch_action(&mut ui, Action::HandCard(1));
        dispatch_action(&mut ui, Action::FinalizePairSpell);
        assert!(matches!(ui.plan, Some(TargetPlan { need: 1, .. })));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        let cards = match ui.game.awaiting.clone() {
            Some(Await::Steal { target: 1, cards, replacement: false }) => cards,
            other => panic!("expected steal prompt, got {:?}", other),
        };
        assert_eq!(cards.len(), 4);
        let king_pos = cards.iter().position(|x| *x == c(25)).unwrap();
        dispatch_action(&mut ui, Action::ChooseSteal(king_pos));
        assert!(ui.game.players[HUMAN].hand.contains(&c(25)), "stole the King");
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP - 1, "pip 7 self-damage");
        assert!(!ui.game.players[1].hand.contains(&c(25)), "King left Morvan's hand");
        assert_eq!(ui.game.players[1].hand.len(), 4, "3 kept + next turn's draw");
        assert_eq!(ui.game.human_notes.get(&1).cloned().unwrap_or_default().len(), 3);
        assert_eq!(ui.game.phase, Phase::AiTurn);
    }

    #[test]
    fn queen_command_on_human_requires_an_answer() {
        let make = |human: Vec<Card>| {
            let mut g = table(
                [
                    human,
                    vec![c(50), c(17), c(19)],
                    vec![c(33), c(34)],
                    vec![c(48), c(49)],
                ],
                vec![],
            );
            g.current = 1;
            g.phase = Phase::AiTurn;
            g.play_court(1, 0, Some(HUMAN), None);
            g
        };

        // Yield: discard the highest card (K♥), take no damage.
        let mut ui = ui_for(make(vec![c(25), c(29), c(4)]));
        let Some(Await::Command { caster, highest, damage }) = ui.game.awaiting.clone() else {
            panic!("expected Queen's Command prompt, got {:?}", ui.game.awaiting);
        };
        assert_eq!(caster, 1);
        assert_eq!(damage, 2);
        assert_eq!(highest, c(25));
        assert!(matches!(ui.game.phase, Phase::Resolving));
        dispatch_action(&mut ui, Action::CommandDiscard);
        assert!(ui.game.awaiting.is_none());
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP);
        assert!(!ui.game.players[HUMAN].hand.contains(&c(25)));
        assert!(ui.game.players[HUMAN].alive);
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 2);

        // Refuse: keep the hand, take 2 fire damage.
        let mut ui = ui_for(make(vec![c(25), c(29), c(4)]));
        dispatch_action(&mut ui, Action::CommandTakeDamage);
        assert!(ui.game.awaiting.is_none());
        assert_eq!(ui.game.players[HUMAN].hp, MAX_HP - 2);
        assert!(ui.game.players[HUMAN].hand.contains(&c(25)));
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 2);

        // Cursed Queen holder yielding is eliminated; the action still resolves.
        let mut ui = ui_for(make(vec![c(11), c(29), c(4)]));
        dispatch_action(&mut ui, Action::CommandDiscard);
        assert!(!ui.game.players[HUMAN].alive);
        assert!(ui.game.awaiting.is_none());
        assert!(ui.overlay.is_none() && ui.selected_card.is_none());
        assert!(ui.game.log.iter().any(|l| l.text.contains("Cursed Queen was forced out by Queen's Command")));
    }

    #[test]
    fn king_ransom_flow_takes_a_card_and_leaves_a_replacement() {
        // K♦, 4♦ | Morvan holds K♥, 7♥, 4♥...
        let mut ui = ui_for(table(
            [vec![c(38), c(29)], vec![c(25), c(19), c(16)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, Some(0));
        dispatch_action(&mut ui, Action::TargetPlayer(1));
        let cards = match ui.game.awaiting.clone() {
            Some(Await::Steal { target: 1, cards, replacement: true }) => cards,
            other => panic!("expected King's Ransom picker, got {:?}", other),
        };
        assert_eq!(cards, vec![c(25), c(19), c(16)]);
        let king_pos = cards.iter().position(|x| *x == c(25)).unwrap();
        let deck_before = ui.game.deck.len();
        dispatch_action(&mut ui, Action::ChooseSteal(king_pos));
        assert!(ui.game.players[HUMAN].hand.contains(&c(25)), "King's Gift taken");
        assert_eq!(ui.game.players[1].hand.len(), 4, "two kept + replacement + Morvan's turn draw");
        assert_eq!(ui.game.deck.len(), deck_before - 2, "replacement plus Morvan's turn draw");
        assert!(ui.game.awaiting.is_none() && ui.plan.is_none() && ui.selected_card.is_none());
        assert_eq!(ui.game.phase, Phase::AiTurn);
        assert_eq!(ui.game.current, 1);
    }

    #[test]
    fn cursed_queen_is_unselectable_and_pass_only_with_no_legal_play() {
        // Only Cursed Queen is unplayable.
        let mut ui = ui_for(table(
            [vec![c(11)], vec![c(25), c(19)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        assert!(!ui.game.card_action_available(HUMAN, 0));
        assert!(ui.game.can_pass(HUMAN));
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, None, "Cursed Queen cannot be selected");
        dispatch_action(&mut ui, Action::PassTurn);
        assert_eq!(ui.game.phase, Phase::AiTurn);

        // With any playable card, passing is refused.
        let mut ui = ui_for(table(
            [vec![c(11), c(46)], vec![c(25), c(19)], vec![c(33), c(34)], vec![c(48), c(49)]],
            vec![],
        ));
        assert!(!ui.game.can_pass(HUMAN));
        dispatch_action(&mut ui, Action::PassTurn);
        assert_eq!(ui.game.phase, Phase::HumanTurn);
        dispatch_action(&mut ui, Action::HandCard(0));
        assert_eq!(ui.selected_card, None);
        dispatch_action(&mut ui, Action::HandCard(1));
        assert_eq!(ui.selected_card, Some(1));
    }

    #[test]
    fn player_elimination_fast_forwards_round_in_ui() {
        // Morvan commands; yielding Cursed Queen eliminates the human while
        // two rivals remain, so the rest of the round is fast-forwarded.
        let mut g = table(
            [
                vec![c(11), c(29), c(4)],
                vec![c(50), c(17), c(19)],
                vec![c(33), c(34)],
                vec![c(35), c(36)],
            ],
            vec![],
        );
        g.current = 1;
        g.phase = Phase::AiTurn;
        g.play_court(1, 0, Some(HUMAN), None);
        let mut ui = ui_for(g);
        assert!(matches!(ui.game.awaiting, Some(Await::Command { .. })));
        let log_before = ui.game.log.len();
        let turn_before = ui.game.turn_number;

        dispatch_action(&mut ui, Action::CommandDiscard);

        assert!(!ui.game.players[HUMAN].alive);
        assert_eq!(ui.game.phase, Phase::GameOver, "round ran to completion");
        assert!(ui.game.turn_number > turn_before, "rival turns were resolved");
        assert!(ui.game.log.len() > log_before);
        assert_eq!(ui.match_state.history.len(), 1, "round banked exactly once");
        assert!(!ui.end_screen_ready, "end modal waits for the FX gate");
        assert!(ui.overlay.is_none() && ui.selected_card.is_none());
    }

    #[test]
    fn ai_kills_player_fast_forwards_and_replays_only_killing_turn() {
        // Morvan holds only A♠ and fires it at a 1-HP human; Selene and
        // Azrael remain to battle on, which fast-forward resolves immediately.
        let mut g = table(
            [
                vec![c(29)],
                vec![c(0)],
                vec![c(33), c(34)],
                vec![c(48), c(49)],
            ],
            vec![],
        );
        g.players[HUMAN].hp = 1;
        g.current = 1;
        g.phase = Phase::AiTurn;
        let mut ui = ui_for(g);
        let log_before = ui.game.log.len();

        take_ai_turn_and_present(&mut ui);

        assert!(!ui.game.players[HUMAN].alive);
        assert_eq!(ui.game.phase, Phase::GameOver);
        assert_eq!(ui.match_state.history.len(), 1);
        assert!(ui.is_presenting(), "the killing CPU action is still replayed");
        assert!(!ui.end_screen_ready);
        assert!(ui.presentation.total > 0);
        assert!(
            ui.game.log.len() - log_before > ui.presentation.total,
            "later rival turns were fast-forwarded without extra replay beats"
        );
    }

    #[test]
    fn end_screen_waits_for_winning_effect_animation() {
        // Match point: Ace Fireball kills the last rival and wins the match.
        let mut g = table(
            [vec![c(0)], vec![c(14)], vec![], vec![]],
            vec![],
        );
        g.players[1].hp = 2;
        g.players[2].alive = false;
        g.players[3].alive = false;
        let mut ui = ui_for(g);
        ui.match_state.round_number = 3;
        ui.match_state.round_wins = [2, 0, 0, 0];

        dispatch_action(&mut ui, Action::HandCard(0));
        dispatch_action(&mut ui, Action::TargetPlayer(1));

        assert_eq!(ui.game.phase, Phase::GameOver);
        assert_eq!(ui.game.winners, vec![HUMAN]);
        assert!(ui.match_state.decided);
        assert_eq!(ui.match_state.match_winners, vec![HUMAN]);
        assert!(!ui.end_screen_ready, "end screen must wait for FX");
        assert!(!ui.pending_fx.is_empty(), "winning effect queued FX");

        // Same frame as spawning: guard keeps the end modal closed.
        ui.fx_spawn_guard = true;
        ui.refresh_end_screen_ready(true);
        assert!(!ui.end_screen_ready);

        // Requests drained, but the effect animation is still running.
        ui.pending_fx.clear();
        ui.refresh_end_screen_ready(true);
        assert!(!ui.end_screen_ready);

        // Animation finished: gate opens and schedules a rebuild for the modal.
        ui.dirty = false;
        ui.refresh_end_screen_ready(false);
        assert!(ui.end_screen_ready);
        assert!(ui.dirty);
    }

    fn finish_round_with(ui: &mut UiState, winners: Vec<usize>) {
        ui.game.phase = Phase::GameOver;
        ui.game.end_reason = Some(EndReason::SoleSurvivor);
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

        ui.start_next_round();
        assert_eq!(ui.match_state.round_number, 4, "decided match cannot advance");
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
        finish_round_with(&mut ui, vec![]);
        assert_eq!(ui.match_state.round_wins, [1, 1, 0, 0]);
        assert!(!ui.match_state.decided);
        assert!(ui.match_state.history[2].winners.is_empty());

        ui.start_next_round();
        finish_round_with(&mut ui, vec![2]);
        ui.start_next_round();
        assert_eq!(ui.match_state.round_number, MAX_ROUNDS);
        finish_round_with(&mut ui, vec![1, 2]);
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
            [vec![c(46), c(12)], vec![c(25), c(19)], vec![c(33), c(34)], vec![c(48), c(49)]],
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
    fn discard_pile_overlay_opens_and_closes() {
        let mut ui = ui_for(table(
            [vec![c(23), c(24), c(25), c(26)], vec![c(27)], vec![c(28)], vec![c(29)]],
            (0u8..23).map(c).collect(),
        ));
        assert_eq!(ui.view().discard.len(), 23);
        dispatch_action(&mut ui, Action::OpenDiscard);
        assert!(matches!(ui.overlay, Some(Overlay::DiscardPile)));
        dispatch_action(&mut ui, Action::CloseOverlay);
        assert!(ui.overlay.is_none());
    }

    #[test]
    fn opponent_hand_overlay_opens_from_pile() {
        let mut ui = ui_for(table(
            [vec![c(23), c(24)], vec![c(25), c(26), c(27), c(28), c(29)], vec![c(30)], vec![c(31)]],
            vec![],
        ));
        ui.game.human_notes.insert(1, vec![c(25), c(26)]);
        dispatch_action(&mut ui, Action::OpenOpponentHand(1));
        assert!(matches!(ui.overlay, Some(Overlay::OpponentHand { pid: 1 })));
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
        assert!(matches!(ui.overlay, Some(Overlay::Log)));
        dispatch_action(&mut ui, Action::CloseOverlay);
        assert!(ui.overlay.is_none());
        dispatch_action(&mut ui, Action::MainMenu);
        assert_eq!(ui.screen, Screen::Menu);
    }

    #[test]
    fn full_ui_flow_can_play_whole_games() {
        for seed in [3u64, 11, 29, 101, 2048, 7777] {
            let mut ui = UiState::default();
            ui.seed_counter = seed * 17 + 1;
            ui.start_new_game();
            ui.game = Game::new_game(seed * 7919 + 5);
            let mut guard = 0;
            while ui.game.phase != Phase::GameOver && guard < 5000 {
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
            assert!(ui.game.end_reason.is_some());
            if !ui.game.winners.is_empty() {
                assert!(ui.game.winners.iter().all(|&w| w < 4));
            } else {
                assert_eq!(ui.game.end_reason, Some(EndReason::EveryoneFell));
            }
            assert!(ui.plan.is_none());
            assert!(ui.overlay.is_none() || matches!(ui.overlay, Some(Overlay::Rules { .. })));
        }
    }

    fn handle_await_in_test(ui: &mut UiState) {
        match ui.game.awaiting.clone() {
            Some(Await::Bottom { count }) => {
                let hand_len = ui.game.players[HUMAN].hand.len();
                for i in 0..count.min(hand_len) {
                    dispatch_action(ui, Action::HandCard(i));
                }
                dispatch_action(ui, Action::ConfirmBottom);
            }
            Some(Await::Reveal { .. }) => dispatch_action(ui, Action::AckReveal),
            Some(Await::Wager { opponent, .. }) => {
                let idx = ui.game.ai_choose_wager(HUMAN, opponent);
                dispatch_action(ui, Action::ChooseWager(idx));
            }
            Some(Await::Steal { target, .. }) => {
                let idx = ui.game.ai_choose_steal(HUMAN, target);
                dispatch_action(ui, Action::ChooseSteal(idx));
            }
            Some(Await::KingGift { opponent, .. }) => {
                let idx = ui.game.ai_choose_gift(HUMAN, opponent);
                dispatch_action(ui, Action::ChooseGift(idx));
            }
            Some(Await::Command { caster, damage, .. }) => {
                if ui.game.ai_choose_command_take_damage(HUMAN, caster, damage) {
                    dispatch_action(ui, Action::CommandTakeDamage);
                } else {
                    dispatch_action(ui, Action::CommandDiscard);
                }
            }
            None => {}
        }
    }

    fn handle_overlay_in_test(ui: &mut UiState) {
        match ui.overlay.clone() {
            Some(Overlay::Guess { target, .. }) => {
                let g = ui.game.ai_choose_guess(HUMAN, target).unwrap_or(Guess::Seven);
                dispatch_action(ui, Action::Guess(g));
            }
            Some(Overlay::JokerSpells { .. }) => {
                let copy = if !ui.game.valid_targets(HUMAN, TargetKind::Fireball).is_empty() {
                    CopySpell::Ace
                } else {
                    CopySpell::Eight
                };
                dispatch_action(ui, Action::ChooseJokerCopy(copy));
            }
            Some(Overlay::Rules { .. }) => dispatch_action(ui, Action::CloseRules),
            Some(Overlay::GameMenu) => dispatch_action(ui, Action::Resume),
            Some(Overlay::Log) => dispatch_action(ui, Action::CloseOverlay),
            Some(Overlay::DiscardPile) => dispatch_action(ui, Action::CloseOverlay),
            Some(Overlay::OpponentHand { .. }) => dispatch_action(ui, Action::CloseOverlay),
            None => {}
        }
    }

    fn human_step_in_test(ui: &mut UiState) {
        // Finish a target plan first.
        if let Some(plan) = ui.plan.clone() {
            let tv = compute_target_view(ui);
            let t = tv.candidates.first().copied().or_else(|| plan.chosen.last().copied());
            if let Some(t) = t {
                dispatch_action(ui, Action::TargetPlayer(t));
            } else {
                dispatch_action(ui, Action::CancelSelection);
            }
            return;
        }
        if let Some(pair) = ui.pair_mode.clone() {
            if pair.partner.is_some() {
                dispatch_action(ui, Action::FinalizePairSpell);
            } else if let Some(info) = ui
                .game
                .pair_infos_for(HUMAN, pair.color())
                .into_iter()
                .find(|info| info.indices.contains(&pair.magic_idx))
            {
                let other = if info.indices[0] == pair.magic_idx {
                    info.indices[1]
                } else {
                    info.indices[0]
                };
                dispatch_action(ui, Action::HandCard(other));
            } else {
                dispatch_action(ui, Action::CancelSelection);
            }
            return;
        }
        if let Some(idx) = ui.selected_card {
            let Some(card) = ui.game.players[HUMAN].hand.get(idx).copied() else {
                dispatch_action(ui, Action::CancelSelection);
                return;
            };
            if card.is_joker() {
                dispatch_action(ui, Action::OpenJokerChooser(idx));
                return;
            }
            if card.is_low_magic() {
                let color = card.magic_color().unwrap_or(PairColor::Black);
                let has_partner = ui
                    .game
                    .pair_infos_for(HUMAN, color)
                    .iter()
                    .any(|info| info.indices.contains(&idx));
                let spell = if has_partner {
                    match color {
                        PairColor::Black => BlackSpell::ALL
                            .iter()
                            .copied()
                            .find(|&s| {
                                ui.game.black_spell_targets(HUMAN, s).len()
                                    >= ui.game.black_spell_target_count(HUMAN, s)
                            })
                            .map(PairSpell::Black),
                        PairColor::Red => RedSpell::ALL
                            .iter()
                            .copied()
                            .find(|&s| ui.game.red_spell_available(HUMAN, s))
                            .map(PairSpell::Red),
                    }
                } else {
                    None
                };
                if let Some(spell) = spell {
                    dispatch_action(ui, Action::ChoosePairSpell(spell));
                } else {
                    dispatch_action(ui, Action::CancelSelection);
                }
                return;
            }
            if let Some(court) = card.court() {
                if let Some(kind) = court.target_kind() {
                    let cands = ui.game.valid_targets(HUMAN, kind);
                    if let Some(&t) = cands.first() {
                        dispatch_action(ui, Action::TargetPlayer(t));
                    } else {
                        dispatch_action(ui, Action::CancelSelection);
                    }
                } else {
                    dispatch_action(ui, Action::PlayCourt(idx));
                }
                return;
            }
            match card.rank {
                Rank::Eight => dispatch_action(ui, Action::PlayEight(idx)),
                Rank::Nine => dispatch_action(ui, Action::PlayNine(idx)),
                Rank::Ten => dispatch_action(ui, Action::PlayTen(idx)),
                Rank::Two | Rank::Ace => {
                    let kind = target_kind_for_card(card).unwrap();
                    let needs_partner = card.rank == Rank::Two;
                    if needs_partner && ui.game.players[HUMAN].hand.len() < 2 {
                        dispatch_action(ui, Action::CancelSelection);
                        return;
                    }
                    let cands = ui.game.valid_targets(HUMAN, kind);
                    if let Some(&t) = cands.first() {
                        dispatch_action(ui, Action::TargetPlayer(t));
                    } else {
                        dispatch_action(ui, Action::CancelSelection);
                    }
                }
                _ => dispatch_action(ui, Action::CancelSelection),
            }
            return;
        }
        // Nothing selected: pick a playable card, else pass.
        let n = ui.game.players[HUMAN].hand.len();
        if let Some(idx) = (0..n).find(|&i| ui.game.card_action_available(HUMAN, i)) {
            dispatch_action(ui, Action::HandCard(idx));
        } else {
            dispatch_action(ui, Action::PassTurn);
        }
    }
}
