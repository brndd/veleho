//! Modal overlays: rules, pause menu, chronicle, pair/Joker spell choosers,
//! guess prompts, peeks, Pata Q confirmation and the end-of-game summary.

use bevy::prelude::*;
use bevy::ui::widget::NodeImageMode;

use crate::game::*;
use crate::rules::{RULES, RULES_PAGE_COUNT};
use crate::ui::*;

pub const LOG_PER_PAGE: usize = 11;

pub fn spawn_overlays(board: &mut ChildSpawnerCommands, f: &Fonts, art: &Art, ui: &UiState) {
    // Engine pauses that need the human brain take precedence.
    if ui.screen == Screen::Game {
        match &ui.game.awaiting {
            Some(Await::Reveal {
                title,
                subtitle,
                card,
                footer,
            }) => {
                spawn_reveal(board, f, art, title, subtitle, *card, footer);
                return;
            }
            Some(Await::RevengeGuess { attacker }) => {
                spawn_guess_modal(
                    board,
                    f,
                    art,
                    ui,
                    &GuessMode::Revenge {
                        attacker: *attacker,
                    },
                );
                return;
            }
            _ => {}
        }
    }

    if let Some(overlay) = &ui.overlay {
        match overlay {
            Overlay::Rules { page, from } => spawn_rules(board, f, ui, *page, *from),
            Overlay::GameMenu => spawn_game_menu(board, f),
            Overlay::Log { page } => spawn_log(board, f, ui, *page),
            Overlay::BlackSpells { indices } => {
                spawn_black_spells(board, f, art, ui, *indices)
            }
            Overlay::RedSpells { indices } => spawn_red_spells(board, f, art, ui, *indices),
            Overlay::JokerSpells { idx } => spawn_joker_spells(board, f, ui, *idx),
            Overlay::Guess { mode } => spawn_guess_modal(board, f, art, ui, mode),
            Overlay::ConfirmPataQ { idx } => spawn_confirm_pata_q(board, f, *idx),
        }
        return;
    }

    if ui.screen == Screen::Game && ui.game.phase == Phase::GameOver {
        spawn_end_modal(board, f, art, ui);
    }
}

fn backdrop_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Px(1600.0),
        height: Val::Px(1000.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn modal_node(width: f32, height: f32) -> (Node, BackgroundColor, BorderColor, BorderRadius) {
    (
        Node {
            width: Val::Px(width),
            height: Val::Px(height),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(10.0),
            padding: UiRect::px(26.0, 26.0, 22.0, 20.0),
            border: UiRect::all(Val::Px(2.4)),
            
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgba_u8(10, 17, 29, 252)),
        BorderColor(Color::srgb_u8(202, 160, 82)),
        BorderRadius::all(Val::Px(20.0)),
    )
}

fn spawn_backdrop(board: &mut ChildSpawnerCommands, alpha: u8, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    board
        .spawn((
            backdrop_node(),
            BackgroundColor(Color::srgba_u8(2, 5, 11, alpha)),
        ))
        .with_children(build);
}

fn small_close_button(row: &mut ChildSpawnerCommands, f: &Fonts, action: Action, text: &str, width: f32) {
    text_button(
        row,
        action,
        &ButtonLook {
            radius: 9.0,
            border_w: 1.6,
            ..ButtonLook::secondary()
        },
        Node {
            width: Val::Px(width),
            height: Val::Px(38.0),
            ..default()
        },
        text,
        &f.heading_bold,
        14.0,
    );
}

// ---------------------------------------------------------------------------
// RULES
// ---------------------------------------------------------------------------
fn spawn_rules(board: &mut ChildSpawnerCommands, f: &Fonts, _ui: &UiState, page: usize, _from: RulesFrom) {
    let page = page.min(RULES_PAGE_COUNT - 1);
    let pg = &RULES[page];
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(1320.0, 884.0)).with_children(|m| {
            // Header
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(68.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexEnd,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|head| {
                head.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(3.0),
                    ..default()
                })
                .with_children(|h| {
                    label(h, pg.kicker, &f.heading_bold, 13.5, GOLD);
                    label(h, pg.title, &f.title, 38.0, GOLD_BRIGHT);
                });
                h_spacer_row(head, |r| {
                    label(
                        r,
                        format!("PAGE {} OF {}", page + 1, RULES_PAGE_COUNT),
                        &f.heading_bold,
                        13.0,
                        MUTED,
                    );
                });
            });

            // Divider
            m.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(1.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(202, 160, 82, 120)),
            ));

            // Two columns of sections.
            let sections = pg.sections;
            let split = (sections.len() + 1) / 2;
            let cols = [&sections[..split], &sections[split..]];
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(28.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|body| {
                for col_sections in cols {
                    body.spawn(Node {
                        width: Val::Px(618.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(9.0),
                        ..default()
                    })
                    .with_children(|col| {
                        for (heading, text) in col_sections {
                            col.spawn(Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(1.0),
                                ..default()
                            })
                            .with_children(|sec| {
                                label(sec, *heading, &f.heading_bold, 18.5, GOLD_BRIGHT);
                                label_w(
                                    sec,
                                    *text,
                                    &f.body,
                                    17.6,
                                    Color::srgba_u8(230, 216, 190, 246),
                                    616.0,
                                    JustifyText::Left,
                                );
                            });
                        }
                    });
                }
            });

            // Footer navigation
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(44.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|foot| {
                if page > 0 {
                    small_close_button(foot, f, Action::RulesNav(-1), "PREVIOUS", 142.0);
                } else {
                    disabled_button(
                        foot,
                        Node {
                            width: Val::Px(142.0),
                            height: Val::Px(38.0),
                            ..default()
                        },
                        "PREVIOUS",
                        &f.heading_bold,
                        14.0,
                    );
                }
                foot.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(7.0),
                    ..default()
                })
                .with_children(|dots| {
                    for i in 0..RULES_PAGE_COUNT {
                        dots.spawn((
                            Node {
                                width: Val::Px(if i == page { 22.0 } else { 8.0 }),
                                height: Val::Px(8.0),
                                
                                ..default()
                            },
                            BackgroundColor(if i == page {
                                GOLD_BRIGHT
                            } else {
                                Color::srgba_u8(140, 108, 58, 145)
                            }),
                            BorderRadius::all(Val::Px(4.0)),
                        ));
                    }
                });
                foot.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|r| {
                    if page + 1 < RULES_PAGE_COUNT {
                        small_close_button(r, f, Action::RulesNav(1), "NEXT", 118.0);
                    } else {
                        disabled_button(
                            r,
                            Node {
                                width: Val::Px(118.0),
                                height: Val::Px(38.0),
                                ..default()
                            },
                            "NEXT",
                            &f.heading_bold,
                            14.0,
                        );
                    }
                    text_button(
                        r,
                        Action::CloseRules,
                        &ButtonLook {
                            radius: 9.0,
                            ..ButtonLook::primary()
                        },
                        Node {
                            width: Val::Px(146.0),
                            height: Val::Px(40.0),
                            ..default()
                        },
                        "CLOSE",
                        &f.heading_black,
                        15.0,
                    );
                });
            });
        });
    });
}

fn h_spacer_row(row: &mut ChildSpawnerCommands, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    row.spawn(Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(12.0),
        margin: UiRect::px(0.0, 0.0, 0.0, 6.0),
        ..default()
    })
    .with_children(|r| build(r));
}

// ---------------------------------------------------------------------------
// PAUSE MENU
// ---------------------------------------------------------------------------
fn spawn_game_menu(board: &mut ChildSpawnerCommands, f: &Fonts) {
    spawn_backdrop(board, 190, |b| {
        b.spawn(modal_node(480.0, 600.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(3.0),
                margin: UiRect::px(0.0, 0.0, 8.0, 4.0),
                ..default()
            })
            .with_children(|h| {
                label(h, "VELEHO 2.0", &f.heading_bold, 13.5, GOLD);
                label(h, "PAUSED", &f.title, 46.0, GOLD_BRIGHT);
                label_w(
                    h,
                    "The ritual waits. No fireball will fly until you return.",
                    &f.body_italic,
                    19.0,
                    MUTED,
                    410.0,
                    JustifyText::Center,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|list| {
                let entries = [
                    (Action::Resume, "RESUME THE RITUAL", true, false),
                    (
                        Action::OpenRules {
                            from: RulesFrom::GameMenu,
                        },
                        "RULES OF PLAY",
                        false,
                        false,
                    ),
                    (Action::Restart, "RESTART · NEW SHUFFLE", false, false),
                    (Action::MainMenu, "MAIN MENU", false, false),
                    (Action::Quit, "QUIT GAME", false, true),
                ];
                for (action, text, primary, quit) in entries {
                    let look = if primary {
                        ButtonLook {
                            radius: 10.0,
                            ..ButtonLook::primary()
                        }
                    } else if quit {
                        ButtonLook {
                            radius: 10.0,
                            border_w: 1.5,
                            ..ButtonLook::ghost()
                        }
                    } else {
                        ButtonLook {
                            radius: 10.0,
                            ..ButtonLook::secondary()
                        }
                    };
                    text_button(
                        list,
                        action,
                        &look,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(50.0),
                            ..default()
                        },
                        text,
                        if primary {
                            &f.heading_black
                        } else {
                            &f.heading_bold
                        },
                        17.5,
                    );
                }
            });
            m.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            label(
                m,
                "TIP · Press Esc to resume or cancel a selection.",
                &f.sans,
                13.3,
                Color::srgba_u8(160, 146, 124, 200),
            );
        });
    });
}

// ---------------------------------------------------------------------------
// CHRONICLE / LOG
// ---------------------------------------------------------------------------
fn spawn_log(board: &mut ChildSpawnerCommands, f: &Fonts, ui: &UiState, page: usize) {
    let log = &ui.game.log;
    let total = log.len();
    let max_page = total.saturating_sub(1) / LOG_PER_PAGE;
    let page = page.min(max_page);
    let end = total.saturating_sub(page * LOG_PER_PAGE);
    let start = end.saturating_sub(LOG_PER_PAGE);

    spawn_backdrop(board, 195, |b| {
        b.spawn(modal_node(960.0, 790.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexEnd,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|head| {
                head.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    ..default()
                })
                .with_children(|h| {
                    label(h, "EVERY OMEN, GUESS AND FIREBALL", &f.heading_bold, 13.0, GOLD);
                    label(h, "CHRONICLE", &f.title, 37.0, GOLD_BRIGHT);
                });
                label(
                    head,
                    format!(
                        "PAGE {} OF {}  ·  {} ENTRIES",
                        page + 1,
                        max_page.max(0) + 1,
                        total
                    ),
                    &f.heading_bold,
                    13.0,
                    MUTED,
                );
            });
            m.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(1.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(202, 160, 82, 110)),
            ));
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                overflow: Overflow::clip(),
                padding: UiRect::px(0.0, 0.0, 3.0, 2.0),
                ..default()
            })
            .with_children(|list| {
                for entry in log[start..end].iter().rev() {
                    list.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::FlexStart,
                            column_gap: Val::Px(10.0),
                            padding: UiRect::px(10.0, 10.0, 6.0, 6.0),
                            
                            ..default()
                        },
                        BackgroundColor(Color::srgba_u8(255, 255, 255, 8)),
                        BorderRadius::all(Val::Px(8.0)),
                    ))
                    .with_children(|row| {
                        row.spawn((
                            Node {
                                width: Val::Px(40.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            children![(
                                Text::new(format!("T{}", entry.turn)),
                                TextFont {
                                    font: f.heading_bold.clone(),
                                    font_size: 12.5,
                                    ..default()
                                },
                                TextColor(GOLD_DIM),
                                TextLayout::new_with_justify(JustifyText::Left),
                            )],
                        ));
                        label_w(
                            row,
                            &entry.text,
                            &f.sans_medium,
                            14.4,
                            log_kind_color(entry.kind),
                            820.0,
                            JustifyText::Left,
                        );
                    });
                }
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(44.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|foot| {
                if page == 0 {
                    disabled_button(
                        foot,
                        Node {
                            width: Val::Px(124.0),
                            height: Val::Px(38.0),
                            ..default()
                        },
                        "NEWER",
                        &f.heading_bold,
                        14.0,
                    );
                } else {
                    small_close_button(foot, f, Action::LogNewer, "NEWER", 124.0);
                }
                label(
                    foot,
                    "Newest entries appear at the top.",
                    &f.body_italic,
                    16.5,
                    MUTED,
                );
                foot.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(10.0),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|r| {
                    if page + 1 <= max_page && total > 0 {
                        small_close_button(r, f, Action::LogOlder, "OLDER", 118.0);
                    } else {
                        disabled_button(
                            r,
                            Node {
                                width: Val::Px(118.0),
                                height: Val::Px(38.0),
                                ..default()
                            },
                            "OLDER",
                            &f.heading_bold,
                            14.0,
                        );
                    }
                    text_button(
                        r,
                        Action::CloseOverlay,
                        &ButtonLook {
                            radius: 9.0,
                            ..ButtonLook::primary()
                        },
                        Node {
                            width: Val::Px(130.0),
                            height: Val::Px(40.0),
                            ..default()
                        },
                        "CLOSE",
                        &f.heading_black,
                        15.0,
                    );
                });
            });
        });
    });
}

// ---------------------------------------------------------------------------
// SPELL CHOOSERS
// ---------------------------------------------------------------------------
fn spawn_pair_header(
    m: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    indices: [usize; 2],
    title: &str,
    kicker: &str,
    info_line: &str,
    note: &str,
) {
    let hand = &ui.game.players[HUMAN].hand;
    m.spawn(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(14.0),
        ..default()
    })
    .with_children(|top| {
        for idx in indices {
            if let Some(card) = hand.get(idx).copied() {
                top.spawn((
                    Node {
                        width: Val::Px(66.0),
                        height: Val::Px(92.0),
                        flex_shrink: 0.0,
                        border: UiRect::all(Val::Px(2.0)),
                        
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BorderColor(GOLD_DIM),
                    BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
                    BorderRadius::all(Val::Px(8.0)),
                    ImageNode {
                        image: art.cards[card.id as usize].clone(),
                        image_mode: NodeImageMode::Stretch,
                        ..default()
                    },
                ));
            }
        }
        top.spawn(Node {
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(2.0),
            ..default()
        })
        .with_children(|txt| {
            label(txt, kicker, &f.heading_bold, 12.5, GOLD);
            label(txt, title, &f.title, 34.0, GOLD_BRIGHT);
            label(txt, info_line, &f.heading_bold, 14.0, CYAN);
            label_w(
                txt,
                note,
                &f.body_italic,
                16.5,
                Color::srgba_u8(208, 192, 164, 232),
                760.0,
                JustifyText::Left,
            );
        });
    });
}

fn spawn_spell_option(
    list: &mut ChildSpawnerCommands,
    f: &Fonts,
    enabled: bool,
    action: Option<Action>,
    name: &str,
    subtitle: &str,
    description: &str,
) {
    if enabled {
        let action = action.expect("enabled option needs an action");
        let look = ButtonLook {
            bg: Color::srgba_u8(17, 29, 47, 246),
            hover_bg: Color::srgba_u8(29, 49, 78, 250),
            border: Color::srgba_u8(164, 124, 62, 210),
            hover_border: GOLD_BRIGHT,
            text: BONE,
            radius: 12.0,
            border_w: 1.8,
        };
        spawn_button(
            list,
            action,
            &look,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(96.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(2.0),
                padding: UiRect::px(16.0, 16.0, 7.0, 7.0),
                ..default()
            },
            |b| {
                b.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Baseline,
                    column_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|r| {
                    label(r, name, &f.heading_black, 21.0, GOLD_BRIGHT);
                    label(r, subtitle, &f.body_italic, 16.5, MUTED);
                });
                label_w(
                    b,
                    description,
                    &f.body,
                    17.2,
                    Color::srgba_u8(228, 216, 194, 242),
                    820.0,
                    JustifyText::Left,
                );
            },
        );
    } else {
        list.spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(96.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(2.0),
                padding: UiRect::px(16.0, 16.0, 7.0, 7.0),
                border: UiRect::all(Val::Px(1.5)),
                
                ..default()
            },
            BackgroundColor(Color::srgba_u8(10, 14, 22, 155)),
            BorderColor(Color::srgba_u8(92, 80, 66, 130)),
            BorderRadius::all(Val::Px(12.0)),
        ))
        .with_children(|b| {
            b.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Baseline,
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|r| {
                label(r, name, &f.heading_black, 21.0, Color::srgba_u8(150, 138, 120, 155));
                label(r, subtitle, &f.body_italic, 16.5, Color::srgba_u8(130, 118, 104, 150));
                label(r, "· NOT AVAILABLE", &f.heading_bold, 11.5, Color::srgba_u8(160, 120, 96, 170));
            });
            label_w(
                b,
                description,
                &f.body,
                17.2,
                Color::srgba_u8(140, 130, 114, 150),
                820.0,
                JustifyText::Left,
            );
        });
    }
}

fn spawn_black_spells(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    indices: [usize; 2],
) {
    let game = &ui.game;
    let pip = game.pair_info(HUMAN).map(|p| p.pip_sum).unwrap_or(0);
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(920.0, 610.0)).with_children(|m| {
            spawn_pair_header(
                m,
                f,
                art,
                ui,
                indices,
                "BLACK MAGIC",
                "BLACK MAGIC · SPADES & CLUBS",
                &format!("PIP SUM  {}  ·  JOKER COUNTS AS 3", pip),
                "Two black cards, one dark bargain. You pay the self-damage first; the spell still resolves if you fall. Choose a spell:",
            );
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(9.0),
                padding: UiRect::px(0.0, 0.0, 4.0, 0.0),
                ..default()
            })
            .with_children(|list| {
                for spell in BlackSpell::ALL {
                    let available = game.black_spell_targets_available(HUMAN, spell);
                    let desc = match spell {
                        BlackSpell::Pikkupaha | BlackSpell::VeijariHeitto => format!(
                            "{} (Your pip sum: {}.)",
                            spell.description(),
                            pip
                        ),
                        _ => spell.description().to_string(),
                    };
                    spawn_spell_option(
                        list,
                        f,
                        available,
                        Some(Action::ChooseBlackSpell(spell)),
                        spell.name(),
                        spell.subtitle(),
                        &desc,
                    );
                }
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(42.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|foot| {
                label(
                    foot,
                    "Black magic cannot target an 8 Ward, a Bubble Shield or a dead wizard.",
                    &f.sans,
                    13.4,
                    MUTED,
                );
                small_close_button(foot, f, Action::CloseOverlay, "BACK", 126.0);
            });
        });
    });
}

fn spawn_red_spells(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    indices: [usize; 2],
) {
    let game = &ui.game;
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(920.0, 610.0)).with_children(|m| {
            spawn_pair_header(
                m,
                f,
                art,
                ui,
                indices,
                "PROTECTION MAGIC",
                "PROTECTION MAGIC · HEARTS & DIAMONDS",
                "TWO RED CARDS  ·  ONE LASTING WARD",
                "Two red cards weave a shield around you. Playing the pair is free of fire damage. A ward you already hold cannot be stacked. Choose a spell:",
            );
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(9.0),
                ..default()
            })
            .with_children(|list| {
                for spell in RedSpell::ALL {
                    let available = game.red_spell_available(HUMAN, spell);
                    spawn_spell_option(
                        list,
                        f,
                        available,
                        Some(Action::ChooseRedSpell(spell)),
                        spell.name(),
                        spell.subtitle(),
                        spell.description(),
                    );
                }
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(42.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|foot| {
                label(
                    foot,
                    "Bubble Shield is permanent · 8 and Hovin turva expire at the start of your next turn.",
                    &f.sans,
                    13.4,
                    MUTED,
                );
                small_close_button(foot, f, Action::CloseOverlay, "BACK", 126.0);
            });
        });
    });
}

fn spawn_joker_spells(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    ui: &UiState,
    idx: usize,
) {
    let game = &ui.game;
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(950.0, 668.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|h| {
                label(h, "MASTER VELEHO · JOKER", &f.heading_bold, 13.0, GOLD);
                label(h, "WEAVE A SPELL", &f.title, 38.0, GOLD_BRIGHT);
                label_w(
                    h,
                    "The Joker borrows the spell of one card. It is spent as a Joker — never as an Ace — and cannot copy 9 or a pair spell by itself. A copied J or 10 follows every rule of the real card.",
                    &f.body_italic,
                    17.5,
                    Color::srgba_u8(212, 196, 168, 238),
                    880.0,
                    JustifyText::Left,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_content: AlignContent::FlexStart,
                column_gap: Val::Px(10.0),
                row_gap: Val::Px(9.0),
                padding: UiRect::px(0.0, 0.0, 6.0, 0.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|grid| {
                for copy in CopySpell::ALL {
                    let available = match copy.target_kind() {
                        None => true,
                        Some(kind) => !game.valid_targets(HUMAN, kind).is_empty(),
                    };
                    let name = copy.name();
                    let desc = copy_blurb(copy);
                    let w = 438.0;
                    if available {
                        let look = ButtonLook {
                            bg: Color::srgba_u8(17, 29, 47, 246),
                            hover_bg: Color::srgba_u8(29, 49, 78, 250),
                            border: Color::srgba_u8(164, 124, 62, 210),
                            hover_border: GOLD_BRIGHT,
                            text: BONE,
                            radius: 11.0,
                            border_w: 1.8,
                        };
                        spawn_button(
                            grid,
                            Action::ChooseJokerCopy(copy),
                            &look,
                            Node {
                                width: Val::Px(w),
                                height: Val::Px(86.0),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(1.0),
                                padding: UiRect::px(13.0, 13.0, 5.0, 5.0),
                                ..default()
                            },
                            |c| {
                                label(c, name, &f.heading_black, 19.0, GOLD_BRIGHT);
                                label_w(
                                    c,
                                    desc,
                                    &f.sans,
                                    13.1,
                                    Color::srgba_u8(220, 206, 180, 236),
                                    410.0,
                                    JustifyText::Left,
                                );
                            },
                        );
                    } else {
                        grid.spawn((
                            Node {
                                width: Val::Px(w),
                                height: Val::Px(86.0),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(1.0),
                                padding: UiRect::px(13.0, 13.0, 5.0, 5.0),
                                border: UiRect::all(Val::Px(1.5)),
                                
                                ..default()
                            },
                            BackgroundColor(Color::srgba_u8(10, 14, 22, 155)),
                            BorderColor(Color::srgba_u8(92, 80, 66, 130)),
                            BorderRadius::all(Val::Px(11.0)),
                        ))
                        .with_children(|c| {
                            label(c, name, &f.heading_black, 19.0, Color::srgba_u8(150, 138, 120, 155));
                            label_w(
                                c,
                                "No legal target for this spell right now.",
                                &f.sans,
                                13.1,
                                Color::srgba_u8(136, 124, 108, 150),
                                410.0,
                                JustifyText::Left,
                            );
                        });
                    }
                }
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(42.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|foot| {
                let other = if idx == 0 {
                    game.players[HUMAN].hand.get(1).copied()
                } else {
                    game.players[HUMAN].hand.first().copied()
                };
                let partner = other.map(|c| c.name()).unwrap_or_else(|| "—".into());
                label(
                    foot,
                    format!("Kept safe in hand: {}", partner),
                    &f.heading_bold,
                    13.0,
                    MUTED,
                );
                small_close_button(foot, f, Action::CloseOverlay, "BACK", 126.0);
            });
        });
    });
}

// ---------------------------------------------------------------------------
// GUESS PROMPTS
// ---------------------------------------------------------------------------
fn spawn_guess_modal(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    mode: &GuessMode,
) {
    let game = &ui.game;
    let (title, kicker, subtitle, subject, own_mode) = match mode {
        GuessMode::Own { source, target } => {
            let name = game.players[*target].name.clone();
            let is_joker = matches!(source, PlaySource::JokerCopy { .. });
            (
                "JACK'S GUESS".to_string(),
                if is_joker {
                    "THE JOKER BORROWS JACK'S EYE"
                } else {
                    "JACK'S GUESS"
                },
                format!(
                    "{}Name the hand card of {}. You cannot guess a Jack; Pata Q must be guessed separately.",
                    if is_joker { "The Joker copies Jack. " } else { "" },
                    name
                ),
                *target,
                true,
            )
        }
        GuessMode::Revenge { attacker } => {
            let name = game.players[*attacker].name.clone();
            (
                "NARRIN KOSTO".to_string(),
                "THE FOOL'S REVENGE",
                format!(
                    "You caught {}'s Fireball with a Jack. Guess {}'s remaining hand card — or decline. A wrong guess keeps their card secret.",
                    name, name
                ),
                *attacker,
                false,
            )
        }
    };
    let seen = game.human_notes.get(&subject).copied();

    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(950.0, 604.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|h| {
                label(h, kicker, &f.heading_bold, 13.5, GOLD);
                label(h, &title, &f.title, 42.0, GOLD_BRIGHT);
                label_w(
                    h,
                    &subtitle,
                    &f.body,
                    19.0,
                    Color::srgba_u8(228, 214, 188, 242),
                    850.0,
                    JustifyText::Center,
                );
            });

            if let Some(card) = seen {
                m.spawn((
                    Node {
                        align_self: AlignSelf::Center,
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        padding: UiRect::px(10.0, 14.0, 6.0, 6.0),
                        border: UiRect::all(Val::Px(1.5)),
                        
                        margin: UiRect::px(0.0, 0.0, 2.0, 2.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba_u8(20, 62, 82, 225)),
                    BorderColor(Color::srgba_u8(126, 226, 255, 190)),
                    BorderRadius::all(Val::Px(10.0)),
                ))
                .with_children(|chip| {
                    chip.spawn((
                        Node {
                            width: Val::Px(34.0),
                            height: Val::Px(48.0),
                            
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        ImageNode {
                            image: art.cards[card.id as usize].clone(),
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                        BorderRadius::all(Val::Px(4.0)),
                    ));
                    label(
                        chip,
                        format!("YOU HAVE SEEN THIS CARD · {}", card.name().to_uppercase()),
                        &f.heading_bold,
                        15.0,
                        CYAN,
                    );
                });
            }

            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                align_content: AlignContent::Center,
                column_gap: Val::Px(10.0),
                row_gap: Val::Px(10.0),
                padding: UiRect::px(10.0, 10.0, 6.0, 6.0),
                ..default()
            })
            .with_children(|grid| {
                for guess in Guess::ALL {
                    let is_pata = guess == Guess::PataQ;
                    let look = if is_pata {
                        ButtonLook {
                            bg: Color::srgb_u8(70, 26, 56),
                            hover_bg: Color::srgb_u8(110, 38, 78),
                            border: Color::srgb_u8(204, 106, 168),
                            hover_border: Color::srgb_u8(255, 190, 228),
                            text: Color::srgb_u8(255, 228, 244),
                            radius: 10.0,
                            border_w: 2.0,
                        }
                    } else {
                        ButtonLook::secondary()
                    };
                    text_button(
                        grid,
                        Action::Guess(guess),
                        &look,
                        Node {
                            width: Val::Px(146.0),
                            height: Val::Px(54.0),
                            ..default()
                        },
                        guess.label().to_uppercase(),
                        &f.heading_black,
                        18.5,
                    );
                }
            });

            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(46.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|foot| {
                label(
                    foot,
                    "Queen does not catch Pata Q · No Jack guesses · Any guess catches a Joker",
                    &f.sans,
                    13.0,
                    MUTED,
                );
                if own_mode {
                    small_close_button(foot, f, Action::CancelGuess, "CANCEL", 136.0);
                } else {
                    text_button(
                        foot,
                        Action::SkipRevenge,
                        &ButtonLook {
                            radius: 9.0,
                            border_w: 1.6,
                            ..ButtonLook::ghost()
                        },
                        Node {
                            width: Val::Px(170.0),
                            height: Val::Px(38.0),
                            ..default()
                        },
                        "SKIP GUESS",
                        &f.heading_bold,
                        14.0,
                    );
                }
            });
        });
    });
}

// ---------------------------------------------------------------------------
// CONFIRM PATA Q
// ---------------------------------------------------------------------------
fn spawn_confirm_pata_q(board: &mut ChildSpawnerCommands, f: &Fonts, idx: usize) {
    spawn_backdrop(board, 202, |b| {
        b.spawn(modal_node(680.0, 420.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                margin: UiRect::px(0.0, 0.0, 6.0, 4.0),
                ..default()
            })
            .with_children(|h| {
                label(h, "PATA Q · QUEEN OF SPADES", &f.heading_bold, 13.5, GOLD);
                label(h, "PLAY PATA Q?", &f.title, 44.0, Color::srgb_u8(255, 122, 108));
                label_w(
                    h,
                    "Pata Q is the highest card in the game — and its curse destroys anyone who plays it. You will be eliminated immediately. Are you certain?",
                    &f.body_semibold,
                    20.0,
                    BONE,
                    590.0,
                    JustifyText::Center,
                );
            });
            m.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(50.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(14.0),
                ..default()
            })
            .with_children(|r| {
                text_button(
                    r,
                    Action::CloseOverlay,
                    &ButtonLook {
                        radius: 10.0,
                        ..ButtonLook::primary()
                    },
                    Node {
                        width: Val::Px(230.0),
                        height: Val::Px(46.0),
                        ..default()
                    },
                    "NO · KEEP IT SAFE",
                    &f.heading_black,
                    16.0,
                );
                text_button(
                    r,
                    Action::ConfirmPataQ(idx),
                    &ButtonLook {
                        radius: 10.0,
                        ..ButtonLook::danger()
                    },
                    Node {
                        width: Val::Px(230.0),
                        height: Val::Px(46.0),
                        ..default()
                    },
                    "PLAY PATA Q",
                    &f.heading_black,
                    16.0,
                );
            });
        });
    });
}

// ---------------------------------------------------------------------------
// REVEAL (peek from Queen / Queen's Gaze)
// ---------------------------------------------------------------------------
fn spawn_reveal(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    title: &str,
    subtitle: &str,
    card: Card,
    footer: &str,
) {
    spawn_backdrop(board, 205, |b| {
        b.spawn(modal_node(660.0, 800.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|h| {
                label(h, "A SECRET REVEALED", &f.heading_bold, 13.0, GOLD);
                label(h, title, &f.title, 37.0, GOLD_BRIGHT);
                label_w(
                    h,
                    subtitle,
                    &f.body_italic,
                    20.0,
                    BONE,
                    590.0,
                    JustifyText::Center,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|mid| {
                mid.spawn((
                    Node {
                        width: Val::Px(232.0),
                        height: Val::Px(325.0),
                        border: UiRect::all(Val::Px(3.0)),
                        
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BorderColor(CYAN),
                    BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
                    BorderRadius::all(Val::Px(16.0)),
                ))
                .with_children(|frame| {
                    frame.spawn((
                        ImageNode {
                            image: art.cards[card.id as usize].clone(),
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                        fill(),
                    ));
                });
                if card.is_pata_q() {
                    label(
                        mid,
                        "PATA Q · THE HIGHEST CARD",
                        &f.heading_black,
                        22.0,
                        Color::srgb_u8(255, 134, 118),
                    );
                } else if card.is_joker() {
                    label(mid, "MASTER VELEHO", &f.heading_black, 22.0, GOLD_BRIGHT);
                } else {
                    label(mid, &card.name(), &f.heading_bold, 21.5, GOLD_BRIGHT);
                }
                label_w(
                    mid,
                    footer,
                    &f.body,
                    17.5,
                    Color::srgba_u8(202, 186, 160, 232),
                    520.0,
                    JustifyText::Center,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|r| {
                text_button(
                    r,
                    Action::AckReveal,
                    &ButtonLook {
                        radius: 10.0,
                        ..ButtonLook::primary()
                    },
                    Node {
                        width: Val::Px(270.0),
                        height: Val::Px(46.0),
                        ..default()
                    },
                    "CONTINUE",
                    &f.heading_black,
                    17.0,
                );
            });
        });
    });
}

// ---------------------------------------------------------------------------
// END-OF-GAME SUMMARY
// ---------------------------------------------------------------------------
fn spawn_end_modal(board: &mut ChildSpawnerCommands, f: &Fonts, art: &Art, ui: &UiState) {
    let game = &ui.game;
    let winners = &game.winners;
    let human_won = winners.contains(&HUMAN);
    let reason = game.end_reason.unwrap_or(EndReason::EveryoneFell);

    let headline = if winners.is_empty() {
        "THE DARKNESS WINS"
    } else if human_won {
        if winners.len() > 1 {
            "TIE VICTORY"
        } else {
            "VICTORY"
        }
    } else {
        "DEFEAT"
    };
    let headline_col = if human_won {
        GOLD_BRIGHT
    } else if winners.is_empty() {
        Color::srgb_u8(196, 184, 168)
    } else {
        Color::srgb_u8(246, 136, 114)
    };

    let sub = if winners.is_empty() {
        "No wizard survived the final spell. There is no winner.".to_string()
    } else if human_won {
        if winners.len() > 1 {
            let others: Vec<String> = winners
                .iter()
                .filter(|&&w| w != HUMAN)
                .map(|&w| game.players[w].name.clone())
                .collect();
            format!(
                "You share the win with {}. Ties count as victories.",
                others.join(" and ")
            )
        } else {
            match reason {
                EndReason::SoleSurvivor => {
                    "You are the last wizard standing. The ritual is yours.".to_string()
                }
                _ => format!(
                    "You hold the highest surviving hand card ({}). The other wizards take the loser's shot.",
                    game.players[HUMAN]
                        .final_card
                        .map(|c| c.name())
                        .unwrap_or_else(|| "no card".into())
                ),
            }
        }
    } else {
        let w = winners[0];
        match reason {
            EndReason::SoleSurvivor => {
                format!("{} is the last wizard standing. Your candle goes out.", game.players[w].name)
            }
            _ => format!(
                "{} wins with {}. The losers take a 2-HP shot.",
                game.players[w].name,
                game.players[w]
                    .final_card
                    .map(|c| c.name())
                    .unwrap_or_else(|| "no card".into())
            ),
        }
    };

    spawn_backdrop(board, 218, |b| {
        b.spawn(modal_node(1236.0, 884.0)).with_children(|m| {
            // Header
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|h| {
                label(
                    h,
                    format!("{}  ·  {}", reason.headline().to_uppercase(), reason.detail().to_uppercase()),
                    &f.heading_bold,
                    12.8,
                    GOLD,
                );
                label(h, headline, &f.title_black, 56.0, headline_col);
                label_w(
                    h,
                    &sub,
                    &f.body_semibold,
                    19.0,
                    Color::srgba_u8(226, 212, 186, 242),
                    1080.0,
                    JustifyText::Center,
                );
            });

            // Player result cards.
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(14.0),
                padding: UiRect::px(0.0, 0.0, 8.0, 6.0),
                ..default()
            })
            .with_children(|row| {
                for pid in 0..4 {
                    let p = &game.players[pid];
                    let is_winner = winners.contains(&pid);
                    let border = if is_winner {
                        GOLD_BRIGHT
                    } else if pid == HUMAN {
                        CYAN_DIM
                    } else {
                        Color::srgba_u8(132, 102, 58, 165)
                    };
                    let bw = if is_winner { 3.0 } else { 2.0 };
                    row.spawn((
                        Node {
                            width: Val::Px(274.0),
                            height: Val::Px(486.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(3.0),
                            padding: UiRect::px(11.0, 11.0, 10.0, 8.0),
                            border: UiRect::all(Val::Px(bw)),
                            
                            ..default()
                        },
                        BackgroundColor(if is_winner {
                            Color::srgba_u8(23, 31, 43, 250)
                        } else {
                            Color::srgba_u8(8, 13, 23, 246)
                        }),
                        BorderColor(border),
                        BorderRadius::all(Val::Px(16.0)),
                    ))
                    .with_children(|card| {
                        card.spawn((
                            ImageNode {
                                image: art.portraits[pid].clone(),
                                color: if p.alive {
                                    Color::WHITE
                                } else {
                                    Color::srgba(0.42, 0.43, 0.5, 0.9)
                                },
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                            Node {
                                width: Val::Px(80.0),
                                height: Val::Px(80.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ));
                        label(
                            card,
                            if pid == HUMAN {
                                "YOU".to_string()
                            } else {
                                p.name.to_uppercase()
                            },
                            &f.heading_black,
                            23.0,
                            if is_winner { GOLD_BRIGHT } else { BONE },
                        );
                        label(card, &p.title, &f.body_italic, 15.5, MUTED);

                        // Status chip.
                        let (status_txt, s_bg, s_fg) = if is_winner {
                            ("WINNER", Color::srgb_u8(224, 182, 98), Color::srgb_u8(32, 20, 9))
                        } else if !p.alive {
                            if p.eliminated_reason.as_deref()
                                == Some("knocked out by the loser's shot")
                            {
                                (
                                    "OUT COLD · FINAL SHOT",
                                    Color::srgba_u8(144, 62, 28, 240),
                                    Color::srgb_u8(255, 214, 164),
                                )
                            } else {
                                (
                                    "ELIMINATED",
                                    Color::srgba_u8(126, 30, 34, 240),
                                    Color::srgb_u8(255, 198, 184),
                                )
                            }
                        } else {
                            (
                                "LOST THE SHOWDOWN",
                                Color::srgba_u8(72, 62, 58, 235),
                                Color::srgb_u8(224, 212, 194),
                            )
                        };
                        card.spawn((
                            Node {
                                padding: UiRect::px(10.0, 10.0, 3.0, 3.0),
                                
                                margin: UiRect::px(0.0, 0.0, 5.0, 4.0),
                                ..default()
                            },
                            BackgroundColor(s_bg),
                            BorderRadius::all(Val::Px(10.0)),
                        ))
                        .with_children(|chip| {
                            label(chip, status_txt, &f.heading_black, 12.5, s_fg);
                        });

                        // Final card.
                        if let Some(fc) = p.final_card {
                            card.spawn((
                                Node {
                                    width: Val::Px(120.0),
                                    height: Val::Px(168.0),
                                    flex_shrink: 0.0,
                                    border: UiRect::all(Val::Px(2.2)),
                                    
                                    overflow: Overflow::clip(),
                                    ..default()
                                },
                                BorderColor(if is_winner {
                                    GOLD_BRIGHT
                                } else {
                                    Color::srgba_u8(146, 116, 70, 205)
                                }),
                                BackgroundColor(Color::srgba_u8(4, 7, 12, 255)),
                                BorderRadius::all(Val::Px(10.0)),
                            ))
                            .with_children(|frame| {
                                frame.spawn((
                                    ImageNode {
                                        image: art.cards[fc.id as usize].clone(),
                                        image_mode: NodeImageMode::Stretch,
                                        ..default()
                                    },
                                    fill(),
                                ));
                            });
                            label_w(
                                card,
                                fc.name(),
                                &f.body_semibold,
                                17.0,
                                BONE,
                                242.0,
                                JustifyText::Center,
                            );
                        } else {
                            card.spawn((
                                Node {
                                    width: Val::Px(120.0),
                                    height: Val::Px(168.0),
                                    flex_shrink: 0.0,
                                    border: UiRect::all(Val::Px(1.5)),
                                    
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                },
                                BackgroundColor(Color::srgba_u8(13, 17, 26, 220)),
                                BorderColor(Color::srgba_u8(108, 92, 74, 150)),
                                BorderRadius::all(Val::Px(10.0)),
                            ))
                            .with_children(|slot| {
                                label(slot, "NO CARD", &f.heading_bold, 13.5, MUTED_DIM);
                            });
                            label(card, "—", &f.body_semibold, 17.0, MUTED);
                        }

                        let hp_col = hp_color(p.final_hp, p.max_hp);
                        label(
                            card,
                            format!("FINAL HP  {}/{}", p.final_hp, p.max_hp),
                            &f.heading_bold,
                            12.5,
                            hp_col,
                        );
                        let note = if is_winner && winners.len() > 1 {
                            "Tied for the highest card — both win.".to_string()
                        } else if is_winner {
                            "Holds the winning hand.".to_string()
                        } else if let Some(reason) = &p.eliminated_reason {
                            truncate_chars(reason, 44)
                        } else {
                            "Took the loser's shot.".to_string()
                        };
                        label_w(
                            card,
                            note,
                            &f.sans,
                            12.6,
                            Color::srgba_u8(190, 174, 148, 228),
                            246.0,
                            JustifyText::Center,
                        );
                    });
                }
            });

            // Footer buttons.
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(54.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(14.0),
                ..default()
            })
            .with_children(|r| {
                text_button(
                    r,
                    Action::StartGame,
                    &ButtonLook {
                        radius: 10.0,
                        ..ButtonLook::primary()
                    },
                    Node {
                        width: Val::Px(286.0),
                        height: Val::Px(48.0),
                        ..default()
                    },
                    "PLAY AGAIN",
                    &f.heading_black,
                    18.0,
                );
                text_button(
                    r,
                    Action::OpenRules {
                        from: RulesFrom::End,
                    },
                    &ButtonLook {
                        radius: 10.0,
                        ..ButtonLook::secondary()
                    },
                    Node {
                        width: Val::Px(148.0),
                        height: Val::Px(48.0),
                        ..default()
                    },
                    "RULES",
                    &f.heading_bold,
                    16.0,
                );
                text_button(
                    r,
                    Action::MainMenu,
                    &ButtonLook {
                        radius: 10.0,
                        ..ButtonLook::secondary()
                    },
                    Node {
                        width: Val::Px(196.0),
                        height: Val::Px(48.0),
                        ..default()
                    },
                    "MAIN MENU",
                    &f.heading_bold,
                    16.0,
                );
            });
        });
    });
}
