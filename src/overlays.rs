//! Modal overlays: rules, pause menu, chronicle, pair/Joker spell choosers,
//! guess prompts, peeks, Pata Q confirmation and the end-of-game summary.

use bevy::prelude::*;
use bevy::ui::widget::NodeImageMode;

use crate::game::*;
use crate::rules::{RULES, RULES_PAGE_COUNT};
use crate::ui::*;

pub const LOG_PER_PAGE: usize = 8;
pub const DISCARD_PER_PAGE: usize = 15;

pub fn spawn_overlays(board: &mut ChildSpawnerCommands, f: &Fonts, art: &Art, ui: &UiState) {
    // Engine pauses that need the human brain take precedence. They appear
    // once any CPU-turn replay has finished.
    if ui.screen == Screen::Game && !ui.is_presenting() {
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
            Overlay::GameMenu => spawn_game_menu(board, f, ui),
            Overlay::Log { page } => spawn_log(board, f, ui, *page),
            Overlay::DiscardPile { page } => spawn_discard_pile(board, f, art, ui, *page),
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

    if ui.screen == Screen::Game && ui.game.phase == Phase::GameOver && !ui.is_presenting() {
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

fn modal_node(width: f32, height: f32) -> (Node, BackgroundColor, BorderColor) {
    (
        Node {
            width: Val::Px(width),
            height: Val::Px(height),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(10.0),
            padding: UiRect::px(26.0, 26.0, 22.0, 20.0),
            border: UiRect::all(Val::Px(2.4)),
            
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(Val::Px(20.0)),
            ..default()
        },
        BackgroundColor(Color::srgba_u8(10, 17, 29, 252)),
        BorderColor::all(Color::srgb_u8(202, 160, 82)),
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
            height: Val::Px(42.0),
            ..default()
        },
        text,
        &f.heading_bold,
        13.5,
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
                height: Val::Px(84.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexEnd,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|head| {
                head.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(1.0),
                    ..default()
                })
                .with_children(|h| {
                    label(h, pg.kicker, &f.heading_bold, 12.5, GOLD);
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
                        row_gap: Val::Px(11.0),
                        ..default()
                    })
                    .with_children(|col| {
                        for (heading, text) in col_sections {
                            // Reserve enough vertical room for the wrapped copy.
                            // (Text layout rounding at 0.9× window scale can
                            // otherwise let a third line overlap the next heading.)
                            let chars = text.chars().count() as f32;
                            let est_lines = (chars / 58.0).ceil().max(1.0);
                            let min_h = 36.0 + est_lines * 27.0;
                            col.spawn(Node {
                                width: Val::Percent(100.0),
                                min_height: Val::Px(min_h),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(1.0),
                                ..default()
                            })
                            .with_children(|sec| {
                                label(sec, *heading, &f.heading_bold, 19.0, GOLD_BRIGHT);
                                label_w(
                                    sec,
                                    *text,
                                    &f.body,
                                    17.4,
                                    Color::srgba_u8(230, 216, 190, 246),
                                    616.0,
                                    Justify::Left,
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
                                
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(if i == page {
                                GOLD_BRIGHT
                            } else {
                                Color::srgba_u8(140, 108, 58, 145)
                            }),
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
fn spawn_game_menu(board: &mut ChildSpawnerCommands, f: &Fonts, ui: &UiState) {
    spawn_backdrop(board, 190, |b| {
        b.spawn(modal_node(480.0, 640.0)).with_children(|m| {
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
                    "Paused. No fireball flies until you return.",
                    &f.body_italic,
                    19.0,
                    MUTED,
                    410.0,
                    Justify::Center,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(7.0),
                ..default()
            })
            .with_children(|list| {
                let entries: Vec<(Action, String, bool, bool)> = vec![
                    (Action::Resume, "RESUME THE RITUAL".into(), true, false),
                    (
                        Action::OpenRules {
                            from: RulesFrom::GameMenu,
                        },
                        "RULES OF PLAY".into(),
                        false,
                        false,
                    ),
                    (
                        Action::ToggleSound,
                        format!("SOUND EFFECTS · {}", if ui.sound_on { "ON" } else { "OFF" }),
                        false,
                        false,
                    ),
                    (Action::Restart, "RESTART · NEW MATCH".into(), false, false),
                    (Action::MainMenu, "MAIN MENU".into(), false, false),
                    (Action::Quit, "QUIT GAME".into(), false, true),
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
                            height: Val::Px(46.0),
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
    let log = &ui.view().log;
    let total = log.len();
    let max_page = total.saturating_sub(1) / LOG_PER_PAGE;
    let page = page.min(max_page);
    let end = total.saturating_sub(page * LOG_PER_PAGE);
    let start = end.saturating_sub(LOG_PER_PAGE);

    spawn_backdrop(board, 195, |b| {
        b.spawn(modal_node(1000.0, 820.0)).with_children(|m| {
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
                    label(h, "FULL HISTORY", &f.heading_bold, 12.5, GOLD);
                    label(h, "CHRONICLE", &f.title, 37.0, GOLD_BRIGHT);
                });
                label(
                    head,
                    format!("PAGE {} / {}", page + 1, max_page.max(0) + 1),
                    &f.heading_bold,
                    12.5,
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
                            
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba_u8(255, 255, 255, 8)),
                    ))
                    .with_children(|row| {
                        row.spawn((
                            Node {
                                width: Val::Px(46.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            children![(
                                Text::new(format!("T{}", entry.turn)),
                                TextFont {
                                    font: f.heading_bold.clone().into(),
                                    font_size: FontSize::Px(readable_size(12.5)),
                                    ..default()
                                },
                                TextColor(GOLD_DIM),
                                TextLayout::justify(Justify::Left),
                            )],
                        ));
                        label_w(
                            row,
                            &entry.text,
                            &f.sans_medium,
                            13.4,
                            log_kind_color(entry.kind),
                            866.0,
                            Justify::Left,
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
                    "Newest first.",
                    &f.body_italic,
                    14.5,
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
// DISCARD PILE
// ---------------------------------------------------------------------------
fn spawn_discard_pile(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    page: usize,
) {
    let game = ui.view();
    let total = game.discard.len();
    let max_page = total.saturating_sub(1) / DISCARD_PER_PAGE;
    let page = page.min(max_page);
    let start = page * DISCARD_PER_PAGE;
    let end = (start + DISCARD_PER_PAGE).min(total);
    // Newest first: entry index (1-based pile position, oldest = 1).
    let entries: Vec<(usize, crate::game::Card)> = game
        .discard
        .iter()
        .enumerate()
        .rev()
        .skip(start)
        .take(end.saturating_sub(start))
        .map(|(i, c)| (i + 1, *c))
        .collect();

    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(1220.0, 820.0)).with_children(|m| {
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
                    row_gap: Val::Px(0.0),
                    ..default()
                })
                .with_children(|h| {
                    label(h, "EVERY CARD GIVEN UP THIS ROUND", &f.heading_bold, 12.5, GOLD);
                    label(h, "DISCARD PILE", &f.title, 37.0, GOLD_BRIGHT);
                });
                label(
                    head,
                    if total == 0 {
                        "EMPTY".to_string()
                    } else {
                        format!("{} CARD{}  ·  NEWEST FIRST", total, if total == 1 { "" } else { "S" })
                    },
                    &f.heading_bold,
                    12.5,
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
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_content: AlignContent::FlexStart,
                justify_content: JustifyContent::FlexStart,
                column_gap: Val::Px(10.0),
                row_gap: Val::Px(8.0),
                padding: UiRect::px(2.0, 2.0, 6.0, 2.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|grid| {
                if entries.is_empty() {
                    grid.spawn(Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(420.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_children(|empty| {
                        label(
                            empty,
                            "The discard pile is empty.",
                            &f.body_italic,
                            18.0,
                            MUTED,
                        );
                    });
                    return;
                }
                for (order, card) in entries {
                    let newest = order == total;
                    let oldest = order == 1;
                    let tag = if newest {
                        "NEWEST".to_string()
                    } else if oldest {
                        "OLDEST".to_string()
                    } else {
                        "DISCARDED".to_string()
                    };
                    grid.spawn((
                        Node {
                            width: Val::Px(283.0),
                            height: Val::Px(93.0),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(11.0),
                            padding: UiRect::px(9.0, 9.0, 7.0, 7.0),
                            border: UiRect::all(Val::Px(if newest { 2.2 } else { 1.2 })),
                            border_radius: BorderRadius::all(Val::Px(12.0)),
                            ..default()
                        },
                        BackgroundColor(if newest {
                            Color::srgba_u8(38, 34, 26, 235)
                        } else {
                            Color::srgba_u8(18, 24, 36, 225)
                        }),
                        BorderColor::all(if newest {
                            GOLD_BRIGHT
                        } else {
                            Color::srgba_u8(120, 104, 82, 130)
                        }),
                    ))
                    .with_children(|item| {
                        item.spawn((
                            Node {
                                width: Val::Px(50.0),
                                height: Val::Px(70.0),
                                flex_shrink: 0.0,
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(6.0)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BorderColor::all(if newest {
                                GOLD_BRIGHT
                            } else {
                                Color::srgba_u8(160, 132, 84, 170)
                            }),
                            BackgroundColor(Color::srgba_u8(4, 7, 12, 255)),
                            ImageNode {
                                image: art.cards[card.id as usize].clone(),
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                        ));
                        item.spawn(Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::Center,
                            row_gap: Val::Px(2.0),
                            overflow: Overflow::clip(),
                            ..default()
                        })
                        .with_children(|txt| {
                            label_w(
                                txt,
                                card.name(),
                                &f.body_semibold,
                                14.8,
                                if newest { GOLD_BRIGHT } else { BONE },
                                198.0,
                                Justify::Left,
                            );
                            label(
                                txt,
                                format!("#{order} · {tag}"),
                                &f.sans_bold,
                                9.6,
                                if newest { AMBER } else { MUTED },
                            );
                        });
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
                            height: Val::Px(40.0),
                            ..default()
                        },
                        "NEWER",
                        &f.heading_bold,
                        13.0,
                    );
                } else {
                    small_close_button(foot, f, Action::DiscardNewer, "NEWER", 124.0);
                }
                label(
                    foot,
                    format!(
                        "PAGE {} OF {}  ·  NEWEST AT TOP",
                        page + 1,
                        max_page.max(0) + 1
                    ),
                    &f.heading_bold,
                    11.8,
                    MUTED,
                );
                foot.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(10.0),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|r| {
                    if page < max_page && total > 0 {
                        small_close_button(r, f, Action::DiscardOlder, "OLDER", 118.0);
                    } else {
                        disabled_button(
                            r,
                            Node {
                                width: Val::Px(118.0),
                                height: Val::Px(40.0),
                                ..default()
                            },
                            "OLDER",
                            &f.heading_bold,
                            13.0,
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
                            height: Val::Px(42.0),
                            ..default()
                        },
                        "CLOSE",
                        &f.heading_black,
                        14.0,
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
    let hand = &ui.view().players[HUMAN].hand;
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
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BorderColor::all(GOLD_DIM),
                    BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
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
                16.0,
                Color::srgba_u8(208, 192, 164, 232),
                790.0,
                Justify::Left,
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
                height: Val::Px(112.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(2.0),
                padding: UiRect::px(18.0, 18.0, 8.0, 8.0),
                ..default()
            },
            |b| {
                b.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::FlexEnd,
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
                    16.2,
                    Color::srgba_u8(228, 216, 194, 242),
                    860.0,
                    Justify::Left,
                );
            },
        );
    } else {
        list.spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(112.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(2.0),
                padding: UiRect::px(18.0, 18.0, 8.0, 8.0),
                border: UiRect::all(Val::Px(1.5)),
                
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(10, 14, 22, 155)),
            BorderColor::all(Color::srgba_u8(92, 80, 66, 130)),
        ))
        .with_children(|b| {
            b.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexEnd,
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
                16.2,
                Color::srgba_u8(140, 130, 114, 150),
                860.0,
                Justify::Left,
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
    let game = ui.view();
    let pip = game.pair_info(HUMAN).map(|p| p.pip_sum).unwrap_or(0);
    let pip_cost = pip_sum_damage(pip);
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(960.0, 660.0)).with_children(|m| {
            spawn_pair_header(
                m,
                f,
                art,
                ui,
                indices,
                "BLACK MAGIC",
                "BLACK MAGIC · SPADES & CLUBS",
                &format!(
                    "PIP SUM {}  ·  SELF-DAMAGE {} HP  ·  JOKER = 3",
                    pip, pip_cost
                ),
                "Self-damage applies first. The spell still resolves if you fall.",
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
                            "{} (Pip sum {} = {} HP.)",
                            spell.description(),
                            pip,
                            pip_cost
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
                    "Needs a living target not behind 8 Ward or Bubble Shield.",
                    &f.sans,
                    12.8,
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
    let game = ui.view();
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(960.0, 660.0)).with_children(|m| {
            spawn_pair_header(
                m,
                f,
                art,
                ui,
                indices,
                "PROTECTION MAGIC",
                "PROTECTION MAGIC · HEARTS & DIAMONDS",
                "TWO RED CARDS  ·  ONE WARD",
                "No self-damage. A ward you already hold cannot be stacked.",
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
                    "Bubble Shield lasts the round. The others expire next turn.",
                    &f.sans,
                    12.8,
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
    let game = ui.view();
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(960.0, 700.0)).with_children(|m| {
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
                    "Borrows one spell. Spent as a Joker, never an Ace. A copied J or 10 follows the real card's rules.",
                    &f.body_italic,
                    15.5,
                    Color::srgba_u8(212, 196, 168, 238),
                    890.0,
                    Justify::Left,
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
                                height: Val::Px(100.0),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(1.0),
                                padding: UiRect::px(15.0, 15.0, 6.0, 6.0),
                                ..default()
                            },
                            |c| {
                                label(c, name, &f.heading_black, 19.0, GOLD_BRIGHT);
                                label_w(
                                    c,
                                    desc,
                                    &f.sans,
                                    12.3,
                                    Color::srgba_u8(220, 206, 180, 236),
                                    408.0,
                                    Justify::Left,
                                );
                            },
                        );
                    } else {
                        grid.spawn((
                            Node {
                                width: Val::Px(w),
                                height: Val::Px(100.0),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(1.0),
                                padding: UiRect::px(15.0, 15.0, 6.0, 6.0),
                                border: UiRect::all(Val::Px(1.5)),
                                
                                border_radius: BorderRadius::all(Val::Px(11.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba_u8(10, 14, 22, 155)),
                            BorderColor::all(Color::srgba_u8(92, 80, 66, 130)),
                        ))
                        .with_children(|c| {
                            label(c, name, &f.heading_black, 19.0, Color::srgba_u8(150, 138, 120, 155));
                            label_w(
                                c,
                                "No legal target right now.",
                                &f.sans,
                                12.3,
                                Color::srgba_u8(136, 124, 108, 150),
                                408.0,
                                Justify::Left,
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
                    format!("Kept safe: {}", partner),
                    &f.heading_bold,
                    12.2,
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
    let game = ui.view();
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
                    "{}Name {}'s hand card. No Jacks. Guess Pata Q or Joker exactly.",
                    if is_joker { "Joker copies Jack. " } else { "" },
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
                    "{}'s Fireball hit your Jack. Guess their last card — or skip.",
                    name
                ),
                *attacker,
                false,
            )
        }
    };
    let seen = game.human_notes.get(&subject).copied();

    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(980.0, 640.0)).with_children(|m| {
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
                    17.0,
                    Color::srgba_u8(228, 214, 188, 242),
                    890.0,
                    Justify::Center,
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
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba_u8(20, 62, 82, 225)),
                    BorderColor::all(Color::srgba_u8(126, 226, 255, 190)),
                ))
                .with_children(|chip| {
                    chip.spawn((
                        Node {
                            width: Val::Px(34.0),
                            height: Val::Px(48.0),
                            
                            overflow: Overflow::clip(),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        ImageNode {
                            image: art.cards[card.id as usize].clone(),
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                    ));
                    label(
                        chip,
                        format!("SEEN · {}", card.name().to_uppercase()),
                        &f.heading_bold,
                        13.0,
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
                            width: Val::Px(152.0),
                            height: Val::Px(56.0),
                            ..default()
                        },
                        guess.label().to_uppercase(),
                        &f.heading_black,
                        16.0,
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
                    "No Jack guesses · Guess Pata Q or Joker exactly",
                    &f.sans,
                    12.2,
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
                    "Playing Pata Q eliminates you at once. It is also the strongest card in the game.",
                    &f.body_semibold,
                    17.0,
                    BONE,
                    560.0,
                    Justify::Center,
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
                        width: Val::Px(250.0),
                        height: Val::Px(48.0),
                        ..default()
                    },
                    "NO · KEEP IT SAFE",
                    &f.heading_black,
                    14.0,
                );
                text_button(
                    r,
                    Action::ConfirmPataQ(idx),
                    &ButtonLook {
                        radius: 10.0,
                        ..ButtonLook::danger()
                    },
                    Node {
                        width: Val::Px(250.0),
                        height: Val::Px(48.0),
                        ..default()
                    },
                    "PLAY PATA Q",
                    &f.heading_black,
                    14.0,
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
        b.spawn(modal_node(700.0, 840.0)).with_children(|m| {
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
                    Justify::Center,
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
                        border_radius: BorderRadius::all(Val::Px(16.0)),
                        ..default()
                    },
                    BorderColor::all(CYAN),
                    BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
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
                    16.0,
                    Color::srgba_u8(202, 186, 160, 232),
                    540.0,
                    Justify::Center,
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
// END-OF-ROUND / END-OF-MATCH SUMMARY
// ---------------------------------------------------------------------------
fn short_name(pid: usize) -> &'static str {
    if pid == HUMAN {
        "You"
    } else {
        PLAYER_SETUP[pid].0
    }
}

fn spawn_round_history(row: &mut ChildSpawnerCommands, f: &Fonts, ms: &MatchState) {
    row.spawn(Node {
        width: Val::Percent(100.0),
        height: Val::Px(56.0),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Stretch,
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(8.0),
        ..default()
    })
    .with_children(|strip| {
        for idx in 0..MAX_ROUNDS as usize {
            let round = (idx + 1) as u32;
            let (who, bg, border, fg) = match ms.history.get(idx) {
                Some(rec) if rec.winners.is_empty() => (
                    "No winner".to_string(),
                    Color::srgba_u8(70, 62, 56, 60),
                    Color::srgba_u8(120, 106, 92, 130),
                    MUTED,
                ),
                Some(rec) => {
                    let names: Vec<&str> = rec
                        .winners
                        .iter()
                        .map(|&p| short_name(p))
                        .collect();
                    if rec.winners.contains(&HUMAN) {
                        (
                            names.join(" + "),
                            Color::srgba_u8(146, 102, 38, 62),
                            Color::srgba_u8(190, 148, 76, 190),
                            Color::srgb_u8(250, 224, 164),
                        )
                    } else {
                        (
                            names.join(" + "),
                            Color::srgba_u8(92, 28, 32, 62),
                            Color::srgba_u8(150, 56, 50, 170),
                            Color::srgb_u8(246, 172, 154),
                        )
                    }
                }
                None if ms.decided => (
                    "Not needed".to_string(),
                    Color::srgba_u8(42, 36, 30, 20),
                    Color::srgba_u8(110, 96, 78, 70),
                    MUTED_DIM,
                ),
                None => (
                    "Upcoming".to_string(),
                    Color::srgba_u8(42, 36, 30, 30),
                    Color::srgba_u8(110, 96, 78, 90),
                    MUTED_DIM,
                ),
            };
            strip
                .spawn((
                    Node {
                        flex_grow: 1.0,
                        height: Val::Px(52.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(1.0),
                        border: UiRect::all(Val::Px(1.2)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        ..default()
                    },
                    BackgroundColor(bg),
                    BorderColor::all(border),
                ))
                .with_children(|pill| {
                    label(pill, format!("ROUND {round}"), &f.heading_bold, 10.2, MUTED);
                    label_w(
                        pill,
                        who,
                        &f.heading_bold,
                        12.6,
                        fg,
                        196.0,
                        Justify::Center,
                    );
                });
        }
    });
}

fn spawn_round_pips(p: &mut ChildSpawnerCommands, wins: u32) {
    p.spawn(Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(8.0),
        margin: UiRect::px(0.0, 0.0, 2.0, 2.0),
        ..default()
    })
    .with_children(|r| {
        for i in 0..ROUNDS_TO_WIN {
            let filled = i < wins;
            r.spawn((
                Node {
                    width: Val::Px(22.0),
                    height: Val::Px(22.0),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Percent(50.0)),
                    ..default()
                },
                BackgroundColor(if filled {
                    GOLD_BRIGHT
                } else {
                    Color::srgba_u8(255, 255, 255, 14)
                }),
                BorderColor::all(if filled {
                    Color::srgb_u8(255, 242, 206)
                } else {
                    Color::srgba_u8(170, 150, 118, 85)
                }),
            ));
        }
    });
}

fn round_result_label(reason: Option<EndReason>) -> String {
    reason
        .map(|r| r.headline().to_uppercase())
        .unwrap_or_else(|| "THE RITUAL ENDS".to_string())
}

/// Intermediate round summary: scoreboard, round history and a NEXT ROUND button.
fn spawn_round_summary(board: &mut ChildSpawnerCommands, f: &Fonts, art: &Art, ui: &UiState) {
    let game = ui.view();
    let ms = &ui.match_state;
    let winners = &game.winners;
    let human_won = winners.contains(&HUMAN);
    let round = ms.round_number;
    let reason = game.end_reason.unwrap_or(EndReason::EveryoneFell);

    let headline = if winners.is_empty() {
        "NO ONE SURVIVES"
    } else if human_won && winners.len() > 1 {
        "ROUND SHARED"
    } else if human_won {
        "ROUND WON"
    } else {
        "ROUND LOST"
    };
    let headline_col = if human_won {
        GOLD_BRIGHT
    } else if winners.is_empty() {
        Color::srgb_u8(196, 184, 168)
    } else {
        Color::srgb_u8(246, 136, 114)
    };
    let sub = if winners.is_empty() {
        format!(
            "No wizard survived Round {round}. Nobody earns a round win — the score is unchanged."
        )
    } else if human_won {
        if winners.len() > 1 {
            let others: Vec<&str> = winners
                .iter()
                .filter(|&&w| w != HUMAN)
                .map(|&w| short_name(w))
                .collect();
            format!(
                "You share Round {round} with {}. Ties count as victories, so both earn a round win.",
                others.join(" and ")
            )
        } else {
            match reason {
                EndReason::SoleSurvivor => {
                    format!("You are the last wizard standing in Round {round}.")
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
    } else if winners.len() > 1 {
        let names: Vec<String> = winners
            .iter()
            .map(|&w| game.players[w].name.clone())
            .collect();
        format!(
            "{} share Round {round}. Ties count as victories for both.",
            names.join(" and ")
        )
    } else {
        let w = winners[0];
        match reason {
            EndReason::SoleSurvivor => {
                format!("{} is the last wizard standing. Your candle goes out.", game.players[w].name)
            }
            _ => format!(
                "{} wins Round {round} with {}. The losers take a 2-HP shot.",
                game.players[w].name,
                game.players[w]
                    .final_card
                    .map(|c| c.name())
                    .unwrap_or_else(|| "no card".into())
            ),
        }
    };

    spawn_backdrop(board, 210, |b| {
        b.spawn(modal_node(1180.0, 840.0)).with_children(|m| {
            // Header.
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
                    format!(
                        "BEST OF FIVE  ·  ROUND {} OF {}  ·  {}",
                        round,
                        MAX_ROUNDS,
                        round_result_label(Some(reason))
                    ),
                    &f.heading_bold,
                    12.8,
                    GOLD,
                );
                label(h, headline, &f.title_black, 50.0, headline_col);
                label_w(
                    h,
                    &sub,
                    &f.body_semibold,
                    18.5,
                    Color::srgba_u8(226, 212, 186, 242),
                    1040.0,
                    Justify::Center,
                );
            });

            // Round history strip.
            spawn_round_history(m, f, ms);

            // Scoreboard cards.
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|row| {
                for pid in 0..4 {
                    let p = &game.players[pid];
                    let wins = ms.round_wins[pid];
                    let took_round = winners.contains(&pid);
                    let border = if took_round {
                        GOLD_BRIGHT
                    } else if pid == HUMAN {
                        CYAN_DIM
                    } else {
                        Color::srgba_u8(132, 102, 58, 165)
                    };
                    let bw = if took_round { 3.0 } else { 2.0 };
                    row.spawn((
                        Node {
                            width: Val::Px(268.0),
                            height: Val::Px(352.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(3.0),
                            padding: UiRect::px(10.0, 10.0, 11.0, 9.0),
                            border: UiRect::all(Val::Px(bw)),
                            border_radius: BorderRadius::all(Val::Px(16.0)),
                            ..default()
                        },
                        BackgroundColor(if took_round {
                            Color::srgba_u8(23, 31, 43, 250)
                        } else {
                            Color::srgba_u8(8, 13, 23, 246)
                        }),
                        BorderColor::all(border),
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
                                width: Val::Px(82.0),
                                height: Val::Px(82.0),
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
                            if took_round { GOLD_BRIGHT } else { BONE },
                        );
                        label(card, &p.title, &f.body_italic, 15.0, MUTED);

                        let (status_txt, s_bg, s_fg) = if took_round {
                            (
                                format!("TAKES ROUND {round}"),
                                Color::srgb_u8(224, 182, 98),
                                Color::srgb_u8(32, 20, 9),
                            )
                        } else if winners.is_empty() {
                            (
                                "NO WINNER".to_string(),
                                Color::srgba_u8(68, 62, 58, 235),
                                Color::srgb_u8(218, 206, 188),
                            )
                        } else {
                            (
                                "ROUND OVER".to_string(),
                                Color::srgba_u8(60, 48, 46, 235),
                                Color::srgb_u8(200, 184, 164),
                            )
                        };
                        card.spawn((
                            Node {
                                padding: UiRect::px(10.0, 10.0, 3.0, 3.0),
                                margin: UiRect::px(0.0, 0.0, 5.0, 3.0),
                                border_radius: BorderRadius::all(Val::Px(10.0)),
                                ..default()
                            },
                            BackgroundColor(s_bg),
                        ))
                        .with_children(|chip| {
                            label(chip, status_txt, &f.heading_black, 12.2, s_fg);
                        });

                        spawn_round_pips(card, wins);
                        card.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::FlexEnd,
                            column_gap: Val::Px(7.0),
                            ..default()
                        })
                        .with_children(|score| {
                            label(score, format!("{wins}"), &f.title_black, 44.0, GOLD_BRIGHT);
                            label(
                                score,
                                format!("/ {ROUNDS_TO_WIN}  ROUND WINS"),
                                &f.heading_bold,
                                11.8,
                                MUTED,
                            );
                        });

                        let needed = ms.wins_needed(pid);
                        let note = if wins >= ROUNDS_TO_WIN {
                            "Match winner".to_string()
                        } else if needed == 1 {
                            "One more round win takes the match.".to_string()
                        } else {
                            format!(
                                "Needs {needed} more round win{} to take the match.",
                                if needed == 1 { "" } else { "s" }
                            )
                        };
                        label_w(
                            card,
                            note,
                            &f.body_semibold,
                            15.2,
                            if took_round {
                                Color::srgba_u8(240, 222, 178, 240)
                            } else {
                                Color::srgba_u8(176, 162, 140, 220)
                            },
                            240.0,
                            Justify::Center,
                        );
                    });
                }
            });

            // Footer.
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
                    Action::NextRound,
                    &ButtonLook {
                        radius: 10.0,
                        ..ButtonLook::primary()
                    },
                    Node {
                        width: Val::Px(320.0),
                        height: Val::Px(48.0),
                        ..default()
                    },
                    "NEXT ROUND  ·  FRESH DEAL",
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

/// Final match summary: series score, every round's winner and a NEW MATCH button.
fn spawn_match_summary(board: &mut ChildSpawnerCommands, f: &Fonts, art: &Art, ui: &UiState) {
    let game = ui.view();
    let ms = &ui.match_state;
    let winners = &ms.match_winners;
    let human_won = winners.contains(&HUMAN);

    let headline = if winners.is_empty() {
        "THE DARKNESS WINS"
    } else if human_won {
        if winners.len() > 1 {
            "TIE VICTORY"
        } else {
            "MATCH VICTORY"
        }
    } else {
        "MATCH DEFEAT"
    };
    let headline_col = if human_won {
        GOLD_BRIGHT
    } else if winners.is_empty() {
        Color::srgb_u8(196, 184, 168)
    } else {
        Color::srgb_u8(246, 136, 114)
    };
    let sub = if winners.is_empty() {
        "Nobody won a single round across the match. The darkness claims the best-of-five.".to_string()
    } else if human_won {
        let human_wins = ms.round_wins[HUMAN];
        if winners.len() > 1 {
            let others: Vec<&str> = winners
                .iter()
                .filter(|&&w| w != HUMAN)
                .map(|&w| short_name(w))
                .collect();
            format!(
                "You share the best-of-five match with {} — {} round wins apiece. Ties count as victories.",
                others.join(" and "),
                human_wins
            )
        } else {
            let runner_up = (0..4)
                .filter(|&p| p != HUMAN)
                .map(|p| ms.round_wins[p])
                .max()
                .unwrap_or(0);
            format!(
                "You claim the best-of-five match with {} round wins (best reply: {}). The other wizards owe a shot.",
                human_wins, runner_up
            )
        }
    } else {
        let names: Vec<String> = winners
            .iter()
            .map(|&w| game.players[w].name.clone())
            .collect();
        let best = ms.round_wins[winners[0]];
        format!(
            "{} {} the best-of-five match with {} round wins. Your candle goes out.",
            names.join(" and "),
            if winners.len() > 1 { "claim" } else { "claims" },
            best
        )
    };

    spawn_backdrop(board, 218, |b| {
        b.spawn(modal_node(1236.0, 884.0)).with_children(|m| {
            // Header.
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
                    format!(
                        "BEST OF FIVE  ·  MATCH COMPLETE  ·  {} ROUND{} PLAYED",
                        ms.history.len(),
                        if ms.history.len() == 1 { "" } else { "S" }
                    ),
                    &f.heading_bold,
                    12.8,
                    GOLD,
                );
                label(h, headline, &f.title_black, 54.0, headline_col);
                label_w(
                    h,
                    &sub,
                    &f.body_semibold,
                    19.0,
                    Color::srgba_u8(226, 212, 186, 242),
                    1080.0,
                    Justify::Center,
                );
            });

            // Round history strip.
            spawn_round_history(m, f, ms);

            // Series scoreboard cards.
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(14.0),
                ..default()
            })
            .with_children(|row| {
                for pid in 0..4 {
                    let p = &game.players[pid];
                    let wins = ms.round_wins[pid];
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
                            height: Val::Px(430.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(4.0),
                            padding: UiRect::px(11.0, 11.0, 12.0, 10.0),
                            border: UiRect::all(Val::Px(bw)),
                            border_radius: BorderRadius::all(Val::Px(16.0)),
                            ..default()
                        },
                        BackgroundColor(if is_winner {
                            Color::srgba_u8(23, 31, 43, 250)
                        } else {
                            Color::srgba_u8(8, 13, 23, 246)
                        }),
                        BorderColor::all(border),
                    ))
                    .with_children(|card| {
                        card.spawn((
                            ImageNode {
                                image: art.portraits[pid].clone(),
                                color: if is_winner {
                                    Color::WHITE
                                } else {
                                    Color::srgba(0.56, 0.56, 0.62, 0.95)
                                },
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                            Node {
                                width: Val::Px(94.0),
                                height: Val::Px(94.0),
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
                            24.0,
                            if is_winner { GOLD_BRIGHT } else { BONE },
                        );
                        label(card, &p.title, &f.body_italic, 15.5, MUTED);

                        let (status_txt, s_bg, s_fg) = if is_winner {
                            (
                                if winners.len() > 1 {
                                    "CO-MATCH WINNER".to_string()
                                } else {
                                    "MATCH WINNER".to_string()
                                },
                                Color::srgb_u8(224, 182, 98),
                                Color::srgb_u8(32, 20, 9),
                            )
                        } else if wins > 0 {
                            (
                                "RUNNER-UP".to_string(),
                                Color::srgba_u8(72, 62, 58, 235),
                                Color::srgb_u8(224, 212, 194),
                            )
                        } else {
                            (
                                "NO ROUND WINS".to_string(),
                                Color::srgba_u8(56, 46, 44, 235),
                                Color::srgb_u8(196, 180, 160),
                            )
                        };
                        card.spawn((
                            Node {
                                padding: UiRect::px(11.0, 11.0, 3.0, 3.0),
                                margin: UiRect::px(0.0, 0.0, 6.0, 4.0),
                                border_radius: BorderRadius::all(Val::Px(10.0)),
                                ..default()
                            },
                            BackgroundColor(s_bg),
                        ))
                        .with_children(|chip| {
                            label(chip, status_txt, &f.heading_black, 12.5, s_fg);
                        });

                        spawn_round_pips(card, wins);
                        card.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::FlexEnd,
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|score| {
                            label(score, format!("{wins}"), &f.title_black, 56.0, GOLD_BRIGHT);
                            label(
                                score,
                                format!("/ {ROUNDS_TO_WIN}  ROUND WINS"),
                                &f.heading_bold,
                                12.4,
                                MUTED,
                            );
                        });

                        let won_rounds: Vec<String> = ms
                            .history
                            .iter()
                            .filter(|r| r.winners.contains(&pid))
                            .map(|r| format!("R{}", r.round))
                            .collect();
                        let rounds_note = if won_rounds.is_empty() {
                            "No rounds won this match.".to_string()
                        } else {
                            format!("Rounds won: {}", won_rounds.join(", "))
                        };
                        label_w(
                            card,
                            rounds_note,
                            &f.body_semibold,
                            16.2,
                            if is_winner {
                                Color::srgba_u8(240, 222, 178, 240)
                            } else {
                                Color::srgba_u8(186, 172, 148, 225)
                            },
                            244.0,
                            Justify::Center,
                        );
                    });
                }
            });

            // Footer.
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
                    "NEW MATCH",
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

fn spawn_end_modal(board: &mut ChildSpawnerCommands, f: &Fonts, art: &Art, ui: &UiState) {
    if ui.match_state.decided {
        spawn_match_summary(board, f, art, ui);
    } else {
        spawn_round_summary(board, f, art, ui);
    }
}
