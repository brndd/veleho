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
    "13_reclaim_return.png",
    "14_queens_gaze_reveal.png",
    "15_duel_wager.png",
    "16_cursed_fireball_targeting.png",
    "17_fresh_game.png",
    "18_cpu_fireball_cast.png",
    "19_cpu_fireball_impact.png",
    "20_round_complete.png",
    "21_discard_pile.png",
    "22_secret_exchange.png",
    "23_cursed_fireball_volley.png",
    "24_rules_court.png",
    "25_queens_command.png",
    "26_kings_hex.png",
    "27_pair_choice.png",
    "28_protection_magic_choices.png",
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
        p.ward = 0;
        p.fire_shield = false;
        p.fire_shield_bonus = 0;
        p.court_ward = false;
        p.stoked_this_turn = false;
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
    g.heat = 0;
    g.hex = None;
    g.winners.clear();
    g.end_reason = None;
    g.ai_memory = vec![AiMemory::default(); 4];
    g.human_notes.clear();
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
    g.heat = 1;
    // You: Fireball, the 2♥ gifted by Morvan, a black pair (4♣ + 6♣) and Jack's Guess.
    g.players[0].hand = vec![card(0), card(14), card(44), card(42), card(10)];
    // Morvan: 8♣ given to him (SEEN) plus three hidden cards.
    g.players[1].hand = vec![card(25), card(30), card(46), card(11)];
    g.players[1].hp = 7;
    g.players[1].fire_shield = true;
    // Selene: wounded, warded and behind Court Ward; holds the duel-won 4♥.
    g.players[2].hand = vec![card(16), card(47), card(9), card(50)];
    g.players[2].hp = 5;
    g.players[2].ward = 3;
    g.players[2].court_ward = true;
    // Azrael: wounded by Selene's duel, holding a Joker.
    g.players[3].hand = vec![card(6), card(53), card(26), card(40)];
    g.players[3].hp = 7;
    g.discard = vec![
        card(22),
        card(49),
        card(13),
        card(27),
        card(2),
        card(18),
    ];
    g.human_notes.insert(1, vec![card(46)]);
    g.log.push(LogEntry {
        turn: 4,
        text: "You give Eight of Clubs to Morvan; Morvan gives you Two of Hearts in the King's Gift.".into(),
        kind: LogKind::Spell,
        projectiles: Vec::new(),
    });
    g.log.push(LogEntry {
        turn: 5,
        text: "Selene plays 2 of Diamonds and challenges Azrael to a duel!".into(),
        kind: LogKind::Spell,
        projectiles: Vec::new(),
    });
    g.log.push(LogEntry {
        turn: 5,
        text: "Selene wagers Four of Hearts; Azrael wagers Three of Spades.".into(),
        kind: LogKind::Spell,
        projectiles: Vec::new(),
    });
    g.log.push(LogEntry {
        turn: 5,
        text: "Selene wins the duel! Azrael discards Three of Spades.".into(),
        kind: LogKind::Spell,
        projectiles: Vec::new(),
    });
    g.log.push(LogEntry {
        turn: 5,
        text: "Azrael takes 3 fire damage from the duel. (7/10 HP)".into(),
        kind: LogKind::Damage,
        projectiles: Vec::new(),
    });
    g.log.push(LogEntry {
        turn: 5,
        text: "Selene plays 8 of Diamonds and raises an Octet Ward. (+3 Ward → 3 Ward)".into(),
        kind: LogKind::Spell,
        projectiles: Vec::new(),
    });
    g.log.push(LogEntry {
        turn: 6,
        text: "You draw a card. (31 left in the deck.)".into(),
        kind: LogKind::Info,
        projectiles: Vec::new(),
    });
    refill_deck(&mut g);
    g
}

fn end_fixture() -> Game {
    let mut g = showcase_board();
    g.phase = Phase::GameOver;
    g.end_reason = Some(EndReason::SoleSurvivor);
    g.turn_number = 22;
    g.current = 3;
    g.winners = vec![HUMAN];
    g.heat = 2;
    g.players[0].alive = true;
    g.players[0].hand = vec![card(0), card(17)];
    g.players[0].hp = 4;
    g.players[0].final_card = Some(card(0));
    g.players[0].final_hp = 4;
    g.players[0].ward = 0;
    g.players[0].fire_shield = false;
    g.players[0].fire_shield_bonus = 0;
    g.players[0].court_ward = false;
    g.players[0].eliminated_reason = None;
    g.players[1].alive = false;
    g.players[1].hand.clear();
    g.players[1].hp = 0;
    g.players[1].final_card = Some(card(25));
    g.players[1].final_hp = 0;
    g.players[1].ward = 0;
    g.players[1].fire_shield = false;
    g.players[1].fire_shield_bonus = 0;
    g.players[1].eliminated_reason = Some("the Fireball reduced them to 0 HP".into());
    g.players[2].alive = false;
    g.players[2].hand.clear();
    g.players[2].hp = 2;
    g.players[2].final_card = Some(card(11));
    g.players[2].final_hp = 2;
    g.players[2].ward = 0;
    g.players[2].court_ward = false;
    g.players[2].eliminated_reason = Some("Cursed Queen was forced out by Lesser Evil".into());
    g.players[3].alive = false;
    g.players[3].hand.clear();
    g.players[3].hp = 0;
    g.players[3].final_card = Some(card(53));
    g.players[3].final_hp = 0;
    g.players[3].eliminated_reason = Some("the Ninth Wave reduced them to 0 HP".into());
    g.discard = vec![
        card(11),
        card(25),
        card(53),
        card(0),
        card(13),
        card(14),
        card(10),
        card(5),
        card(46),
        card(22),
    ];
    g.human_notes.clear();
    g.log.push(LogEntry {
        turn: 22,
        text: "The ritual ends: Last Wizard Standing.".into(),
        kind: LogKind::System,
        projectiles: Vec::new(),
    });
    g.log.push(LogEntry {
        turn: 22,
        text: "You win the ritual!".into(),
        kind: LogKind::Good,
        projectiles: Vec::new(),
    });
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

fn ui_with_game(g: Game) -> UiState {
    let mut ui = UiState::default();
    ui.screen = Screen::Game;
    ui.game = g;
    ui.overlay = None;
    ui.selected_card = None;
    ui.plan = None;
    ui.bottom_selected.clear();
    ui
}

/// Human played Reclaim: the bottom-selection prompt with Cursed Queen marked.
fn scene_reclaim_return() -> UiState {
    let hands = [
        vec![22, 11, 5, 29, 49], // 10♥, Cursed Queen, 6♠, 4♦, J♣
        vec![25, 30, 46, 8],
        vec![32, 16, 47, 10],
        vec![26, 4, 40, 18],
    ];
    let mut g = plain_game(hands, &[13, 14, 2]);
    g.play_ten(HUMAN, 0);
    let qs_idx = g.players[HUMAN]
        .hand
        .iter()
        .position(|c| c.is_cursed_queen())
        .unwrap_or(0);
    let mut ui = ui_with_game(g);
    ui.bottom_selected = vec![qs_idx];
    ui
}

/// Human played Queen's Gaze: Morvan's whole hand is revealed.
fn scene_reveal() -> UiState {
    let hands = [
        vec![37, 30, 5, 49, 28], // Q♦ (Queen's Gaze) first
        vec![25, 45, 46, 11],    // K♥, 7♣, 8♣, Cursed Queen
        vec![32, 16, 47, 10],
        vec![26, 4, 40, 18],
    ];
    let mut g = plain_game(hands, &[13, 14, 2, 33]);
    g.turn_number = 9;
    g.play_court(HUMAN, 0, Some(1), None);
    ui_with_game(g)
}

/// Human played Duel: choosing a hidden wager against Morvan.
fn scene_wager() -> UiState {
    let hands = [
        vec![14, 12, 29, 49, 20], // 2♥, K♠, 4♦, J♣, 8♥
        vec![25, 30, 46, 11],
        vec![32, 16, 47, 10],
        vec![26, 4, 40, 18],
    ];
    let mut g = plain_game(hands, &[13, 22, 2, 33]);
    g.turn_number = 8;
    g.play_two(HUMAN, 0, 1);
    ui_with_game(g)
}

fn scene_plan() -> UiState {
    let mut g = plain_game(
        [vec![44, 42, 0, 14, 10], vec![25, 30, 46, 11], vec![32, 16, 47, 10], vec![26, 4, 40, 18]],
        &[13, 22, 2, 33],
    );
    g.turn_number = 8;
    let mut ui = ui_with_game(g);
    ui.plan = Some(TargetPlan {
        source: PlaySource::BlackPair(BlackSpell::CursedFireball, [0, 1]),
        kind: TargetKind::BlackMagic,
        need: 2,
        chosen: vec![1],
    });
    ui
}

/// Script a deterministic Morvan turn (Ace of Spades at Selene).
fn scripted_morvan_turn() -> (Game, Game, Vec<LogEntry>, Vec<Game>, Vec<Beat>) {
    let mut g = base_fixture();
    g.players[0].hand = vec![card(50), card(25), card(8), card(17), card(40)]; // Q♣, K♥, 9♠, 5♥, 2♣
    g.players[1].hand = vec![card(0), card(41), card(28), card(18)]; // A♠, 3♣, 3♦, 6♥
    g.players[2].hand = vec![card(32), card(16), card(47), card(10)]; // 7♦, 4♥, 9♣, J♠
    g.players[3].hand = vec![card(46), card(4), card(26), card(22)]; // 8♣, 5♠, A♦, 10♥
    g.discard = vec![card(13), card(9), card(30), card(33)];
    g.heat = 1;
    g.players[0].hp = 8;
    g.players[1].hp = 8;
    g.players[2].hp = 5;
    g.players[3].hp = 7;
    g.players[2].ward = 1;
    refill_deck(&mut g);
    g.current = 1;
    g.phase = Phase::AiTurn;
    g.turn_number = 6;
    g.awaiting = None;

    let before = g.clone();
    let start = before.log.len();
    g.begin_log_capture();
    // Script the move directly so the showcase always shows Morvan's Fireball
    // landing on Selene regardless of AI target heuristics.
    g.play_ace(1, 0, 2);
    let snaps = g.take_log_capture();
    let logs = g.log[start..].to_vec();
    let beats = presentation::build_beats(&before, &logs, &snaps);
    (before, g, logs, snaps, beats)
}

/// Script a human Cursed Fireball at Morvan and Selene: three shadow
/// projectiles leave the human hand for the caster and both targets.
fn scripted_cursed_fireball_volley() -> (Game, Game, Vec<LogEntry>, Vec<Game>, Vec<Beat>) {
    let mut g = plain_game(
        [
            vec![42, 44, 0, 14, 8], // 4♣, 6♣, A♠, 2♥, 9♠
            vec![25, 45, 46, 11],
            vec![32, 16, 47, 10],
            vec![26, 4, 40, 18],
        ],
        &[13, 22, 2, 33],
    );
    g.turn_number = 9;
    g.heat = 1;
    g.current = HUMAN;
    g.phase = Phase::HumanTurn;
    g.awaiting = None;
    let before = g.clone();
    let start = before.log.len();
    g.begin_log_capture();
    g.play_black_pair(HUMAN, BlackSpell::CursedFireball, &[1, 2], [0, 1]);
    let snaps = g.take_log_capture();
    let logs = g.log[start..].to_vec();
    let beats = presentation::build_beats(&before, &logs, &snaps);
    assert!(
        beats.first().is_some_and(|b| b.visual.projectiles.len() == 3),
        "Cursed Fireball volley should throw three projectiles"
    );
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
    g.players[0].hand = vec![card(50), card(25), card(8), card(40), card(17)];
    g.players[1].hand = vec![card(32), card(45), card(46), card(18)];
    g.players[2].hand = vec![card(47), card(16), card(23), card(28)];
    g.players[3].hand = vec![card(26), card(4), card(22), card(6)];
    g.discard = vec![
        card(0),  // A♠
        card(13), // A♥
        card(41), // 3♣
        card(9),  // 10♠
        card(10), // J♠
        card(11), // Cursed Queen
        card(12), // K♠
        card(1),  // 2♠
        card(35), // 9♦
        card(48), // 10♣
        card(52), // Joker
        card(53), // Joker
        card(30), // 5♦
        card(19), // 7♥
        card(20), // 8♥
    ];
    refill_deck(&mut g);
    g.log.push(LogEntry {
        turn: 6,
        text: "You place 6 of Hearts on the bottom of the deck.".into(),
        kind: LogKind::Spell,
        projectiles: Vec::new(),
    });
    g
}

/// Two CPU rivals exchange a King's Gift in secret; a public duel reveal is
/// shown for contrast. The chronicle never leaks the exchanged cards.
fn secret_exchange_fixture() -> Game {
    let mut g = base_fixture();
    g.players[0].hand = vec![card(50), card(12), card(8), card(40), card(17)];
    g.players[1].hand = vec![card(25), card(1), card(44), card(46)]; // K♥, 2♠, 6♣, 8♣
    g.players[2].hand = vec![card(38), card(5), card(19), card(28)]; // K♦, 6♠, 7♥, 3♦
    g.players[3].hand = vec![card(26), card(4), card(22), card(6)]; // A♦, 5♠, 10♥, 7♠
    g.discard = vec![card(13), card(9), card(33), card(2)];
    refill_deck(&mut g);
    g.log.clear();
    // A public duel snippet right before, to contrast hidden vs revealed info.
    g.log.push(LogEntry {
        turn: 6,
        text: "Azrael wagers 10 of Hearts; Selene wagers 7 of Hearts.".into(),
        kind: LogKind::Spell,
        projectiles: Vec::new(),
    });
    g.log.push(LogEntry {
        turn: 6,
        text: "Azrael wins the duel! Selene discards 7 of Hearts.".into(),
        kind: LogKind::Spell,
        projectiles: Vec::new(),
    });
    g.current = 1;
    g.phase = Phase::AiTurn;
    g.turn_number = 7;
    g.play_court(1, 0, Some(2), None);
    g
}

/// Morvan's Queen's Command has just hit the human: the edict modal asks
/// whether to yield the highest card or take 2 fire damage.
fn scene_queens_command() -> UiState {
    let hands = [
        vec![25, 37, 10, 42, 38], // K♥ (highest), Q♦, J♠, 4♣, K♦
        vec![50, 17, 46, 39, 1],  // Q♣, 5♥, 8♣, A♣, 2♠
        vec![22, 47, 6, 33],      // 10♥, 9♣, 7♠, 8♦
        vec![40, 41, 28, 16],     // 2♣, 3♣, 3♦, 4♥
    ];
    let mut g = plain_game(hands, &[13, 14, 2, 31]);
    g.turn_number = 8;
    g.heat = 1;
    g.players[HUMAN].hp = 8;
    g.players[1].hp = 6;
    g.players[2].hp = 9;
    g.players[3].hp = 7;
    g.players[2].ward = 2;
    g.players[3].fire_shield = true;
    g.current = 1;
    g.phase = Phase::AiTurn;
    g.play_court(1, 0, Some(HUMAN), None); // Queen's Command -> Await::Command
    ui_with_game(g)
}

/// Pair-selection mode: 3♣ leads Cursed Fireball, 10♠ is chosen as the
/// partner (13 pips, high tier, blast 4), and the black face card K♠ is
/// dimmed because face cards cannot join a pair.
fn scene_pair_choice() -> UiState {
    let mut g = plain_game(
        [
            vec![41, 0, 45, 9, 12], // 3♣, A♠, 7♣, 10♠, K♠
            vec![25, 30, 46, 11],
            vec![32, 16, 47, 10],
            vec![26, 4, 40, 18],
        ],
        &[13, 22, 2, 33],
    );
    g.turn_number = 8;
    g.heat = 1;
    g.players[HUMAN].hp = 8;
    g.players[1].hp = 6;
    g.players[2].hp = 7;
    g.players[3].hp = 7;
    let mut ui = ui_with_game(g);
    ui.selected_card = Some(0);
    ui.pair_mode = Some(PairMode {
        magic_idx: 0,
        spell: PairSpell::Black(BlackSpell::CursedFireball),
        partner: Some(3),
    });
    ui
}

/// Protection Magic choices after selecting 7♥, with a legal red partner
/// (10♥) and a Joker among the hand cards.
fn scene_protection_spells() -> UiState {
    let mut g = plain_game(
        [
            vec![19, 22, 41, 0, 52], // 7♥, 10♥, 3♣, A♠, Joker
            vec![25, 30, 46, 11],
            vec![32, 16, 47, 10],
            vec![26, 4, 40, 18],
        ],
        &[12, 29, 2, 33],
    );
    g.turn_number = 8;
    g.heat = 1;
    g.players[HUMAN].hp = 5;
    g.players[1].hp = 7;
    g.players[2].hp = 6;
    g.players[3].hp = 8;
    let mut ui = ui_with_game(g);
    ui.selected_card = Some(0);
    ui
}

/// King's Hex is live on Selene; the human is back on turn with four unique
/// face cards in hand (K♣ Standard selected) and a Hexed rival on the board.
fn scene_kings_hex() -> UiState {
    let hands = [
        vec![51, 25, 38, 12, 37], // K♣, K♥, K♦, K♠, Q♦
        vec![50, 23, 46, 30, 1],  // Q♣, J♥, 8♣, 5♦, 2♠
        vec![24, 49, 22, 47, 6],  // Q♥, J♣, 10♥, 9♣, 7♠
        vec![40, 41, 28, 33, 16], // 2♣, 3♣, 3♦, 8♦, 4♥
    ];
    let mut g = plain_game(hands, &[13, 14, 2, 31, 32]);
    g.turn_number = 9;
    g.heat = 1;
    g.players[HUMAN].hp = 8;
    g.players[1].hp = 6;
    g.players[2].hp = 6;
    g.players[3].hp = 7;
    g.players[HUMAN].ward = 2;
    // Cast King's Hex on Selene (index 3 is K♠).
    g.play_court(HUMAN, 3, Some(2), None);
    // Present the next human turn while the Hex is still live on Selene.
    g.current = HUMAN;
    g.phase = Phase::HumanTurn;
    g.turn_number = 13;
    g.awaiting = None;
    g.queue.clear();
    g.players[2].ward = 2;
    g.players[1].court_ward = true;
    let mut ui = ui_with_game(g);
    ui.selected_card = Some(0); // K♣ King's Standard
    ui
}

fn apply_scene(ui: &mut UiState, scene: usize) {
    ui.selected_card = None;
    ui.pair_mode = None;
    ui.plan = None;
    ui.bottom_selected.clear();
    ui.ai_pending_serial = None;
    match scene {
        0 => {
            ui.screen = Screen::Menu;
            ui.overlay = None;
            ui.match_state = MatchState::default();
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
            ui.match_state = MatchState::default();
            ui.game = showcase_board();
        }
        3 => {
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.game = showcase_board();
            ui.selected_card = Some(0); // Ace of Spades -> Fireball targeting
        }
        4 => {
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.game = showcase_board();
            ui.selected_card = Some(3); // 4♣: black spell choices in the action panel
        }
        5 => {
            ui.screen = Screen::Game;
            ui.overlay = None;
            let mut g = showcase_board();
            g.players[0].hand = vec![card(41), card(52), card(0), card(24), card(14)]; // 3♣, Joker, ...
            refill_deck(&mut g);
            ui.game = g;
            ui.selected_card = Some(1);
            ui.overlay = Some(Overlay::JokerSpells { idx: 1 });
        }
        6 => {
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.game = showcase_board();
            ui.selected_card = Some(4); // Jack of Spades
            ui.overlay = Some(Overlay::Guess {
                source: PlaySource::Card(4),
                target: 1,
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
                page: 0,
                from: RulesFrom::End,
            });
            ui.game = end_fixture();
            ui.match_state = fixture_final_match();
        }
        12 => {
            let s = scene_reclaim_return();
            *ui = s;
        }
        13 => {
            let s = scene_reveal();
            *ui = s;
        }
        14 => {
            let s = scene_wager();
            *ui = s;
        }
        15 => {
            let s = scene_plan();
            *ui = s;
        }
        16 => {
            ui.match_state = MatchState::default();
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
            ui.match_state = MatchState::default();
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
            // Fireball damage beat: damage popup, floating HP loss, burst ring,
            // screen tint and three floating toast cards in the feed.
            let (_before, after, logs, snaps, beats) = scripted_morvan_turn();
            let hit_at = beats
                .iter()
                .position(|b| b.text.contains("fire damage"))
                .expect("scripted Morvan turn should deal fire damage");
            assert!(hit_at >= 1, "the cast comes before the damage beat");
            let cast_snapshot = beats[hit_at - 1].snapshot.clone();
            let cast_text = beats[hit_at - 1].text.clone();
            let rest_logs = logs[hit_at..].to_vec();
            let rest_snaps = snaps[hit_at..].to_vec();
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.game = after;
            ui.match_state = MatchState::default();
            ui.sync_visuals_to_game();
            ui.hp_display = [
                cast_snapshot.players[0].hp as f32,
                cast_snapshot.players[1].hp as f32,
                cast_snapshot.players[2].hp as f32,
                cast_snapshot.players[3].hp as f32,
            ];
            // Two earlier beats are still on screen as toast cards, so the
            // impact frame shows the feed in action beneath the live beat.
            ui.pending_fx.push(FxRequest::Toast {
                delay: 0.0,
                kicker: "STEP 1/4 · DRAW · MORVAN".into(),
                text: "Morvan draws a card. (33 left in the deck.)".into(),
                tone: BeatTone::Draw,
            });
            ui.pending_fx.push(FxRequest::Toast {
                delay: 0.01,
                kicker: "STEP 2/4 · FIREBALL · MORVAN".into(),
                text: cast_text,
                tone: BeatTone::Damage,
            });
            presentation::begin_ai_presentation(ui, cast_snapshot, &rest_logs, &rest_snaps);
            ui.presentation.total = 4;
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
            // Two CPU rivals exchange a King's Gift in secret: the chronicle
            // only says that cards were exchanged.
            ui.screen = Screen::Game;
            ui.overlay = Some(Overlay::Log { page: 0 });
            ui.game = secret_exchange_fixture();
        }
        22 => {
            // Cursed Fireball volley: three shadow projectiles leave the
            // human hand for the caster (self-cost) and both chosen rivals.
            let (_before, _after, _logs, snaps, beats) = scripted_cursed_fireball_volley();
            ui.screen = Screen::Game;
            ui.overlay = None;
            ui.match_state = MatchState::default();
            ui.game = snaps[0].clone();
            ui.selected_card = None;
            ui.plan = None;
            ui.bottom_selected.clear();
            ui.sync_visuals_to_game();
            presentation::apply_human_beats(ui, &beats);
            return;
        }
        23 => {
            // Rules: the unique court cards and the Joker.
            ui.screen = Screen::Game;
            ui.overlay = Some(Overlay::Rules {
                page: 2,
                from: RulesFrom::Game,
            });
            ui.game = showcase_board();
        }
        24 => {
            // Queen's Command targets the human: yield the highest card or take 2.
            let s = scene_queens_command();
            *ui = s;
        }
        25 => {
            // King's Hex on Selene + four unique face cards in the human hand.
            let s = scene_kings_hex();
            *ui = s;
        }
        26 => {
            // Inline pair selection: lifted 3♣ + chosen 10♠, 13-pip preview,
            // eligible partners bright and ineligible K♠ dimmed.
            let s = scene_pair_choice();
            *ui = s;
        }
        27 => {
            // Protection Magic choices after selecting 7♥.
            let s = scene_protection_spells();
            *ui = s;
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
