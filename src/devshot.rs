//! Debug-build-only screenshot harness. It is not compiled into release
//! binaries. Run with `VELEHO_AUTOSHOT=1 cargo run` to write `docs/shots/*.png`.
#![cfg(debug_assertions)]

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Capturing, Screenshot};

use crate::game::*;
use crate::presentation::{self, Beat, BeatTone, FxRequest};
use crate::ui::*;

#[derive(Default)]
pub struct ShotState {
    started: bool,
    scene: usize,
    waited_after_shot: f32,
    last_shot_at: f32,
    shot_taken: bool,
    elapsed: f32,
    done: bool,
}

const SHOT_NAMES: &[&str] = &[
    "01_menu.png",
    "02_rules_overview.png",
    "03_board_showcase.png",
    "04_board_targeting.png",
    "05_black_magic_choices.png",
    "06_joker_spells.png",
    "07_jacks_guess.png",
    "08_rules_pair_magic.png",
    "09_chronicle.png",
    "10_pause_menu.png",
    "11_end_summary.png",
    "12_end_rules.png",
    "13_ten_return.png",
    "14_queens_gaze_reveal.png",
    "15_narrin_kosto_guess.png",
    "16_kirottu_targeting.png",
    "17_fresh_game.png",
    "18_cpu_fireball_cast.png",
    "19_cpu_fireball_impact.png",
    "20_round_complete.png",
    "21_discard_pile.png",
    "22_secret_comparison.png",
];

fn card(id: u8) -> Card {
    Card::from_id(id)
}

fn base_fixture() -> Game {
    let mut g = Game::new_game(20261224);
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
    g.discard.clear();
    g.deck.clear();
    g.queue.clear();
    g.awaiting = None;
    g.phase = Phase::HumanTurn;
    g.current = HUMAN;
    g.turn_number = 6;
    g.winners.clear();
    g.end_reason = None;
    g.ai_memory = vec![AiMemory::default(); 4];
    g.human_notes.clear();
    g.jacks_recycled = false;
    g.log.clear();
    g
}

fn refill_deck(g: &mut Game) {
    g.deck.clear();
    for c in Card::full_deck() {
        let in_hand = g.players.iter().any(|p| p.hand.contains(&c));
        let in_discard = g.discard.contains(&c);
        if !in_hand && !in_discard {
            g.deck.push_back(c);
        }
    }
}

fn showcase_board() -> Game {
    let mut g = base_fixture();
    g.players[0].hand = vec![card(0), card(50)]; // A♠, Q♣
    g.players[1].hand = vec![card(25)]; // K♥
    g.players[2].hand = vec![card(32)]; // 7♦
    g.players[3].hand = vec![card(46)]; // 8♣
    g.discard = vec![card(13), card(10), card(18), card(30)]; // A♥, J♠, 6♥, 5♦
    g.players[0].hp = 4;
    g.players[1].hp = 3;
    g.players[1].bubble = true;
    g.players[1].fire_shield = true;
    g.players[2].hp = 2;
    g.players[2].shield_8 = true;
    g.players[2].court_ward = true;
    g.human_notes.insert(1, card(25));
    g.log.push(LogEntry {
        turn: 5,
        text: "Selene plays 8 of Diamonds and raises an Octet Ward — immune to all spells until their next turn.".into(),
        kind: LogKind::Spell,
    });
    g.log.push(LogEntry {
        turn: 5,
        text: "Morvan invokes PROTECTION MAGIC — Bubble Shield. A Bubble Shield seals Morvan away from black magic for the rest of the game.".into(),
        kind: LogKind::Spell,
    });
    g.log.push(LogEntry {
        turn: 5,
        text: "Azrael plays 4 of Clubs on its own. Without a matching partner it has no spell.".into(),
        kind: LogKind::Spell,
    });
    g.log.push(LogEntry {
        turn: 6,
        text: "You draw a card. (Deck: hidden from this chronicle.)".into(),
        kind: LogKind::Info,
    });
    g.log.push(LogEntry {
        turn: 6,
        text: "Selene's Octet Ward glimmers. You hold Ace of Spades and Queen of Clubs — one throws fire, the other is worth keeping.".into(),
        kind: LogKind::Info,
    });
    refill_deck(&mut g);
    g
}

fn end_fixture() -> Game {
    let mut g = showcase_board();
    g.phase = Phase::GameOver;
    g.end_reason = Some(EndReason::DeckExhausted);
    g.turn_number = 18;
    g.current = 1;
    g.winners = vec![HUMAN];
    g.players[0].alive = true;
    g.players[0].final_card = Some(card(12)); // K♠
    g.players[0].final_hp = 3;
    g.players[0].hand = vec![card(12)];
    g.players[0].eliminated_reason = None;
    g.players[1].alive = true;
    g.players[1].final_card = Some(card(21)); // 9♥
    g.players[1].final_hp = 1;
    g.players[1].hand = vec![card(21)];
    g.players[1].eliminated_reason = None;
    g.players[2].alive = false;
    g.players[2].final_card = Some(card(11)); // Pata Q
    g.players[2].final_hp = 0;
    g.players[2].hand.clear();
    g.players[2].eliminated_reason = Some("Pata Q was given up to a Fireball (Musta surma)".into());
    g.players[3].alive = true;
    g.players[3].final_card = Some(card(49)); // J♣
    g.players[3].final_hp = 2;
    g.players[3].hand = vec![card(49)];
    g.players[3].eliminated_reason = None;
    g.discard = vec![
        card(11),
        card(25),
        card(0),
        card(13),
        card(14),
        card(10),
        card(5),
    ];
    g.human_notes.clear();
    refill_deck(&mut g);
    g
}


fn plain_game(hands: [Vec<u8>; 4], discard: &[u8]) -> Game {
    let mut g = base_fixture();
    for i in 0..4 {
        g.players[i].hand = hands[i].iter().map(|&id| card(id)).collect();
    }
    g.discard = discard.iter().map(|&id| card(id)).collect();
    refill_deck(&mut g);
    g
}

fn scene_ten_return() -> UiState {
    let mut g = plain_game(
        [vec![22, 50], vec![25], vec![32], vec![46]],
        &[13, 10, 18, 30],
    );
    g.play_ten(HUMAN, 0);
    let mut ui = UiState::default();
    ui.screen = Screen::Game;
    ui.game = g;
    ui.overlay = None;
    ui.selected_card = None;
    ui.plan = None;
    ui.bottom_selected = vec![1];
    ui
}

fn scene_reveal() -> UiState {
    let mut g = plain_game([vec![24], vec![0, 42], vec![28], vec![44]], &[10, 19, 30]);
    g.current = 1;
    g.phase = Phase::AiTurn;
    g.turn_number = 9;
    g.play_ace(1, 0, HUMAN);
    let mut ui = UiState::default();
    ui.screen = Screen::Game;
    ui.game = g;
    ui.overlay = None;
    ui.selected_card = None;
    ui.plan = None;
    ui.bottom_selected.clear();
    ui
}

fn scene_revenge() -> UiState {
    let mut g = plain_game([vec![49], vec![0, 25], vec![28], vec![42]], &[4, 19, 30]);
    g.current = 1;
    g.phase = Phase::AiTurn;
    g.turn_number = 10;
    g.play_ace(1, 0, HUMAN);
    let mut ui = UiState::default();
    ui.screen = Screen::Game;
    ui.game = g;
    ui.overlay = None;
    ui.selected_card = None;
    ui.plan = None;
    ui.bottom_selected.clear();
    ui
}

fn scene_plan() -> UiState {
    let g = plain_game([vec![41, 5], vec![25], vec![32], vec![46]], &[10, 13, 30]);
    let mut ui = UiState::default();
    ui.screen = Screen::Game;
    ui.game = g;
    ui.overlay = None;
    ui.selected_card = None;
    ui.plan = Some(TargetPlan {
        source: PlaySource::BlackPair {
            indices: [0, 1],
            spell: BlackSpell::KirottuFireball,
        },
        kind: TargetKind::BlackMagic,
        need: 2,
        chosen: vec![1],
    });
    ui.bottom_selected.clear();
    ui
}

/// Script a deterministic Morvan turn (Ace of Spades at Selene) and return
/// the capture needed to replay it in the animation showcase scenes.
fn scripted_morvan_turn() -> (Game, Game, Vec<LogEntry>, Vec<Game>, Vec<Beat>) {
    let mut g = base_fixture();
    g.players[0].hand = vec![card(50), card(25)]; // Q♣, K♥
    g.players[1].hand = vec![card(0), card(41)]; // A♠, 3♣
    g.players[2].hand = vec![card(32)]; // 7♦
    g.players[3].hand = vec![card(46)]; // 8♣
    g.discard = vec![card(13), card(10), card(18), card(30)];
    g.players[0].hp = 4;
    g.players[1].hp = 4;
    g.players[2].hp = 3;
    g.players[2].shield_8 = true;
    g.players[3].hp = 5;
    g.human_notes.insert(1, card(25));
    g.log.clear();
    g.log.push(LogEntry {
        turn: 5,
        text: "Selene plays 8 of Diamonds and raises an Octet Ward — immune to all spells until their next turn.".into(),
        kind: LogKind::Spell,
    });
    g.log.push(LogEntry {
        turn: 6,
        text: "You draw a card. (Deck: hidden from this chronicle.)".into(),
        kind: LogKind::Info,
    });
    refill_deck(&mut g);
    g.current = 1;
    g.phase = Phase::AiTurn;
    g.turn_number = 6;
    g.awaiting = None;
    for p in &mut g.players {
        p.shield_8 = p.id == 2;
    }

    let before = g.clone();
    let start = before.log.len();
    g.begin_log_capture();
    // Script the move directly so the showcase always shows Morvan casting
    // Ace of Spades at Selene, regardless of AI target heuristics.
    g.play_ace(1, 0, 2);
    let snaps = g.take_log_capture();
    let logs = g.log[start..].to_vec();
    let beats = presentation::build_beats(&before, &logs, &snaps);
    (before, g, logs, snaps, beats)
}

/// Match state after a five-round classic: You 3, Morvan 1, Selene 0, Azrael 1.
fn fixture_final_match() -> MatchState {
    use crate::ui::RoundRecord;
    MatchState {
        round_number: 5,
        round_wins: [3, 1, 0, 1],
        history: vec![
            RoundRecord { round: 1, winners: vec![HUMAN] },
            RoundRecord { round: 2, winners: vec![1] },
            RoundRecord { round: 3, winners: vec![HUMAN] },
            RoundRecord { round: 4, winners: vec![3] },
            RoundRecord { round: 5, winners: vec![HUMAN] },
        ],
        decided: true,
        match_winners: vec![HUMAN],
    }
}

/// Match state after Round 2: Morvan drew first blood, You answered.
fn fixture_two_rounds() -> MatchState {
    use crate::ui::RoundRecord;
    MatchState {
        round_number: 2,
        round_wins: [1, 1, 0, 0],
        history: vec![
            RoundRecord { round: 1, winners: vec![1] },
            RoundRecord { round: 2, winners: vec![HUMAN] },
        ],
        decided: false,
        match_winners: Vec::new(),
    }
}

/// A fuller discard pile for the discard-list modal screenshot.
fn discard_fixture() -> Game {
    let mut g = base_fixture();
    g.players[0].hand = vec![card(50), card(25)]; // Q♣, K♥
    g.players[1].hand = vec![card(32)]; // 7♦
    g.players[2].hand = vec![card(46)]; // 8♣
    g.players[3].hand = vec![card(27)]; // 2♥
    g.discard = vec![
        card(0),  // A♠
        card(13), // A♥
        card(41), // 3♣
        card(9),  // 10♠
        card(10), // J♠
        card(11), // Pata Q
        card(12), // K♠
        card(22), // 10♥
        card(35), // 9♦
        card(48), // 10♣
        card(52), // Joker
        card(53), // Joker
        card(30), // 5♦
        card(18), // 6♥
        card(20), // 8♥
    ];
    refill_deck(&mut g);
    g.log.push(LogEntry {
        turn: 6,
        text: "You place Six of Hearts on the bottom of the deck.".into(),
        kind: LogKind::Spell,
    });
    g
}

/// Morvan and Selene compare hands; the chronicle only records that a secret
/// comparison happened, never the cards or the tie.
fn secret_compare_fixture() -> Game {
    let mut g = base_fixture();
    g.players[0].hand = vec![card(50), card(25)]; // Q♣, K♥
    g.players[1].hand = vec![card(1), card(12)]; // 2♠, K♠
    g.players[2].hand = vec![card(38)]; // K♦
    g.players[3].hand = vec![card(46)]; // 8♣
    g.discard = vec![card(13), card(10), card(18), card(30)];
    refill_deck(&mut g);
    g.log.clear();
    g.log.push(LogEntry {
        turn: 5,
        text: "Azrael plays 8 of Clubs and raises an Octet Ward.".into(),
        kind: LogKind::Spell,
    });
    g.current = 1;
    g.phase = Phase::AiTurn;
    g.turn_number = 6;
    g.awaiting = None;
    // Both hold a King: a tie, so neither drops. Only Morvan and Selene learn
    // each other's card; the chronicle gets the secret-comparison line.
    g.play_two(1, 0, 2);
    g
}

fn apply_scene(ui: &mut UiState, scene: usize) {
    ui.selected_card = None;
    ui.plan = None;
    ui.bottom_selected.clear();
    ui.ai_pending_serial = None;
    match scene {
        0 => {
            ui.screen = Screen::Menu;
            ui.overlay = None;
        }
        1 => {
            ui.screen = Screen::Menu;
            ui.overlay = Some(Overlay::Rules {
                page: 0,
                from: RulesFrom::MainMenu,
            });
        }
        2 => {
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.game = showcase_board();
        }
        3 => {
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.game = showcase_board();
            ui.selected_card = Some(0); // Ace of Spades -> target mode
        }
        4 => {
            ui.screen = Screen::Game;
            ui.overlay = None;
            let mut g = showcase_board();
            g.players[0].hand = vec![card(41), card(5)]; // 3♣, 6♠
            refill_deck(&mut g);
            ui.game = g;
            ui.overlay = Some(Overlay::BlackSpells { indices: [0, 1] });
        }
        5 => {
            ui.screen = Screen::Game;
            ui.overlay = None;
            let mut g = showcase_board();
            g.players[0].hand = vec![card(41), card(52)]; // 3♣, Joker
            g.discard.push(card(26)); // A♦ so two Aces are discarded
            refill_deck(&mut g);
            ui.game = g;
            ui.overlay = Some(Overlay::JokerSpells { idx: 1 });
        }
        6 => {
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.game = showcase_board();
            ui.selected_card = Some(0);
            ui.overlay = Some(Overlay::Guess {
                mode: GuessMode::Own {
                    source: PlaySource::Card(0),
                    target: 1,
                },
            });
        }
        7 => {
            ui.screen = Screen::Game;
            ui.overlay = Some(Overlay::Rules {
                page: 3,
                from: RulesFrom::Game,
            });
            ui.game = showcase_board();
        }
        8 => {
            ui.screen = Screen::Game;
            ui.overlay = Some(Overlay::Log { page: 0 });
            ui.game = showcase_board();
        }
        9 => {
            ui.screen = Screen::Game;
            ui.overlay = Some(Overlay::GameMenu);
            ui.game = showcase_board();
        }
        10 => {
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.game = end_fixture();
            ui.match_state = fixture_final_match();
        }
        11 => {
            ui.screen = Screen::Game;
            ui.overlay = Some(Overlay::Rules {
                page: 5,
                from: RulesFrom::End,
            });
            ui.game = end_fixture();
            ui.match_state = fixture_final_match();
        }
        12 => {
            let s = scene_ten_return();
            *ui = s;
        }
        13 => {
            let s = scene_reveal();
            *ui = s;
        }
        14 => {
            let s = scene_revenge();
            *ui = s;
        }
        15 => {
            let s = scene_plan();
            *ui = s;
        }
        16 => {
            ui.start_new_game();
            presentation::start_game_show(ui);
            // The screenshot is taken ~0.45s after the scene is applied, so
            // start the round banner immediately to catch it fully settled.
            for fx in &mut ui.pending_fx {
                match fx {
                    FxRequest::Popup { delay, .. } | FxRequest::FadeIn { delay, .. } => {
                        *delay = 0.0;
                    }
                    _ => {}
                }
            }
            for (_, delay) in &mut ui.pending_sounds {
                *delay = 0.0;
            }
            return;
        }
        17 => {
            // CPU fireball cast beat: popup, card flight and projectile.
            let (before, after, logs, snaps, beats) = scripted_morvan_turn();
            assert!(beats.len() >= 2, "scripted Morvan turn should cast and hit");
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.game = after;
            ui.sync_visuals_to_game();
            ui.hp_display = [
                before.players[0].hp as f32,
                before.players[1].hp as f32,
                before.players[2].hp as f32,
                before.players[3].hp as f32,
            ];
            presentation::begin_ai_presentation(ui, before, &logs, &snaps);
            ui.presentation.gap = 0.06;
            return;
        }
        18 => {
            // Fireball damage beat: damage popup, floating -1 HP, burst ring and screen tint.
            let (_before, after, logs, snaps, beats) = scripted_morvan_turn();
            let hit_at = beats
                .iter()
                .position(|b| b.text.contains("fire damage"))
                .expect("scripted Morvan turn should deal fire damage");
            assert!(hit_at >= 1, "the cast comes before the damage beat");
            let cast_snapshot = beats[hit_at - 1].snapshot.clone();
            let rest_logs = logs[hit_at..].to_vec();
            let rest_snaps = snaps[hit_at..].to_vec();
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.game = after;
            ui.sync_visuals_to_game();
            ui.hp_display = [
                cast_snapshot.players[0].hp as f32,
                cast_snapshot.players[1].hp as f32,
                cast_snapshot.players[2].hp as f32,
                cast_snapshot.players[3].hp as f32,
            ];
            // Two earlier beats are still on screen as toast cards, so the
            // impact frame shows the three-card scrolling feed in action.
            ui.pending_fx.push(FxRequest::Toast {
                delay: 0.0,
                kicker: "STEP 1/6 · FIREBALL · MORVAN".into(),
                text: "Morvan plays Ace of Spades and casts Fireball at Selene!".into(),
                tone: BeatTone::Damage,
            });
            ui.pending_fx.push(FxRequest::Toast {
                delay: 0.01,
                kicker: "STEP 2/6 · FIREBALL IMPACT · MORVAN".into(),
                text: "The Fireball hits Selene! They give up Seven of Diamonds.".into(),
                tone: BeatTone::Damage,
            });
            presentation::begin_ai_presentation(ui, cast_snapshot, &rest_logs, &rest_snaps);
            ui.presentation.total = 6;
            ui.presentation.step = 2;
            ui.presentation.gap = 0.06;
            return;
        }
        19 => {
            // Between rounds: the round summary with scoreboard and NEXT ROUND.
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.game = end_fixture();
            ui.match_state = fixture_two_rounds();
        }
        20 => {
            // Clicking the discard pile opens the full discard list.
            ui.screen = Screen::Game;
            ui.overlay = Some(Overlay::DiscardPile { page: 0 });
            ui.game = discard_fixture();
        }
        21 => {
            // Two CPU rivals compare hands: the chronicle keeps the cards secret.
            ui.screen = Screen::Game;
            ui.overlay = Some(Overlay::Log { page: 0 });
            ui.game = secret_compare_fixture();
        }
        _ => {}
    }
    ui.sync_visuals_to_game();
}

pub fn devshot_system(
    mut commands: Commands,
    time: Res<Time>,
    mut ui: ResMut<UiState>,
    capturing: Query<(), With<Capturing>>,
    mut st: Local<ShotState>,
) {
    if std::env::var("VELEHO_AUTOSHOT").is_err() || st.done {
        return;
    }
    st.elapsed += time.delta_secs();
    if st.elapsed < 2.2 {
        return;
    }
    if !st.started {
        st.started = true;
        apply_scene(&mut ui, 0);
        st.shot_taken = false;
        st.waited_after_shot = 0.0;
        st.last_shot_at = st.elapsed;
    }
    if st.scene >= SHOT_NAMES.len() {
        st.done = true;
        std::process::exit(0);
    }
    if !st.shot_taken {
        if st.elapsed - st.last_shot_at > 0.45 {
            let _ = std::fs::create_dir_all("docs/shots");
            let path = format!("docs/shots/{}", SHOT_NAMES[st.scene]);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
            st.shot_taken = true;
            st.waited_after_shot = 0.0;
        }
    } else {
        st.waited_after_shot += time.delta_secs();
        if capturing.is_empty() && st.waited_after_shot > 0.45 {
            st.scene += 1;
            if st.scene < SHOT_NAMES.len() {
                apply_scene(&mut ui, st.scene);
                st.shot_taken = false;
                st.last_shot_at = st.elapsed;
            } else {
                st.done = true;
                std::process::exit(0);
            }
        }
    }
}
