//! Modal overlays: rules, pause menu, chronicle, pair/Joker spell choosers,
//! guess prompts, peeks, Cursed Queen confirmation and the end-of-game summary.

use bevy::picking::hover::Hovered;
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
                cards,
                footer,
            }) => {
                spawn_reveal(board, f, art, title, subtitle, cards, footer);
                return;
            }
            Some(Await::Wager {
                opponent,
                human_is_caster,
                ..
            }) => {
                spawn_wager_modal(board, f, art, ui, *opponent, *human_is_caster);
                return;
            }
            Some(Await::Steal {
                target,
                cards,
                replacement,
            }) => {
                spawn_steal_modal(board, f, art, ui, *target, cards, *replacement);
                return;
            }
            Some(Await::Command {
                caster,
                highest,
                damage,
            }) => {
                spawn_command_modal(board, f, art, ui, *caster, *highest, *damage);
                return;
            }
            Some(Await::KingGift {
                opponent,
                human_is_caster,
                ..
            }) => {
                spawn_king_gift_modal(board, f, art, ui, *opponent, *human_is_caster);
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
            Overlay::PairSelect { color } => spawn_pair_select(board, f, art, ui, *color),
            Overlay::BlackSpells { pair } => spawn_black_spells(board, f, art, ui, *pair),
            Overlay::RedSpells { pair } => spawn_red_spells(board, f, art, ui, *pair),
            Overlay::JokerSpells { idx } => spawn_joker_spells(board, f, ui, *idx),
            Overlay::Guess { source, target } => {
                spawn_guess_modal(board, f, art, ui, source, *target)
            }
        }
        return;
    }

    if ui.screen == Screen::Game
        && ui.game.phase == Phase::GameOver
        && !ui.is_presenting()
        && ui.end_screen_ready
    {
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
                label(h, "VELEHO 3.0 · CINDER GAMBIT", &f.heading_bold, 13.5, GOLD);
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
    cards: [Card; 2],
    title: &str,
    kicker: &str,
    info_line: &str,
    note: &str,
) {
    m.spawn(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(14.0),
        ..default()
    })
    .with_children(|top| {
        for card in cards {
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
                740.0,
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

fn short_card_label(card: Card) -> String {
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

fn pip_tier_color(pip_sum: i32) -> Color {
    match pip_tier(pip_sum) {
        1 => CYAN,
        2 => GOLD_BRIGHT,
        _ => Color::srgb_u8(255, 160, 98),
    }
}

/// Pair picker: every legal two-card pair for the chosen colour, sorted by
/// pip sum, with a preview of what those pips do to each spell.
fn spawn_pair_select(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    color: PairColor,
) {
    let game = ui.view();
    let pairs = game.pair_infos_for(HUMAN, color);
    if pairs.is_empty() {
        return;
    }
    let hand = &game.players[HUMAN].hand;
    let (kicker, note) = match color {
        PairColor::Black => (
            "BLACK MAGIC · SPADES & CLUBS",
            "Choose the two cards to spend. High pips (13–17) make Cursed Fireball hit harder; low pips (4–8) reduce Lesser Evil and Rogue's Heist self-damage. You keep every other card.",
        ),
        PairColor::Red => (
            "PROTECTION MAGIC · HEARTS & DIAMONDS",
            "Choose the two cards to spend. Higher pips strengthen Fire Shield, Mending Bubble and Court Ward, while low pips preserve your strongest cards. You keep every other card.",
        ),
    };
    let modal_w = 1180.0;
    let cols: usize = if pairs.len() > 24 { 5 } else { 4 };
    let gap = 10.0;
    let inner_w = modal_w - 52.0;
    let tile_w = (inner_w - gap * (cols as f32 - 1.0)) / cols as f32;
    let tile_h = 86.0;
    let rows = (pairs.len() + cols - 1) / cols;
    let grid_h = rows as f32 * tile_h + rows.saturating_sub(1) as f32 * 8.0;
    let modal_h = (228.0 + grid_h).max(500.0).min(948.0);
    let text_w = tile_w - 16.0 - 71.0 - 5.0;
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(modal_w, modal_h)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|h| {
                label(h, kicker, &f.heading_bold, 12.5, GOLD);
                label(h, "CHOOSE YOUR PAIR", &f.title, 36.0, GOLD_BRIGHT);
                label_w(
                    h,
                    note,
                    &f.body,
                    16.0,
                    Color::srgba_u8(216, 202, 176, 240),
                    inner_w,
                    Justify::Left,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_content: AlignContent::FlexStart,
                column_gap: Val::Px(gap),
                row_gap: Val::Px(8.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|grid| {
                for info in pairs {
                    let cards = [hand[info.indices[0]], hand[info.indices[1]]];
                    let tier_col = pip_tier_color(info.pip_sum);
                    let look = ButtonLook {
                        bg: Color::srgba_u8(17, 29, 47, 246),
                        hover_bg: Color::srgba_u8(29, 49, 78, 250),
                        border: tier_col.with_alpha(0.65),
                        hover_border: GOLD_BRIGHT,
                        text: BONE,
                        radius: 11.0,
                        border_w: 1.8,
                    };
                    let preview = match color {
                        PairColor::Black => format!(
                            "Blast {} · Self-cost {}",
                            cursed_fireball_damage(info.pip_sum),
                            pip_sum_damage(info.pip_sum)
                        ),
                        PairColor::Red => format!(
                            "Reflect +{} · Heal {} · Ward {}",
                            fire_shield_reflect_bonus(info.pip_sum),
                            mending_bubble_heal(info.pip_sum),
                            court_ward_bonus_ward(info.pip_sum)
                        ),
                    };
                    spawn_button(
                        grid,
                        Action::ChoosePair {
                            color,
                            indices: info.indices,
                        },
                        &look,
                        Node {
                            width: Val::Px(tile_w),
                            height: Val::Px(tile_h),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            padding: UiRect::px(8.0, 8.0, 5.0, 5.0),
                            column_gap: Val::Px(5.0),
                            ..default()
                        },
                        |b| {
                            b.spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(3.0),
                                ..default()
                            })
                            .with_children(|imgs| {
                                for card in cards {
                                    imgs.spawn((
                                        Node {
                                            width: Val::Px(34.0),
                                            height: Val::Px(48.0),
                                            flex_shrink: 0.0,
                                            border: UiRect::all(Val::Px(1.5)),
                                            overflow: Overflow::clip(),
                                            border_radius: BorderRadius::all(Val::Px(6.0)),
                                            ..default()
                                        },
                                        BorderColor::all(tier_col),
                                        BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
                                        ImageNode {
                                            image: art.cards[card.id as usize].clone(),
                                            image_mode: NodeImageMode::Stretch,
                                            ..default()
                                        },
                                    ));
                                }
                            });
                            b.spawn(Node {
                                flex_grow: 1.0,
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(1.0),
                                ..default()
                            })
                            .with_children(|txt| {
                                label_w(
                                    txt,
                                    format!(
                                        "{} + {}",
                                        short_card_label(cards[0]),
                                        short_card_label(cards[1])
                                    ),
                                    &f.sans_bold,
                                    11.0,
                                    BONE,
                                    text_w,
                                    Justify::Left,
                                );
                                label(
                                    txt,
                                    format!(
                                        "{} PIPS · {}",
                                        info.pip_sum,
                                        pip_tier_label(info.pip_sum)
                                    ),
                                    &f.heading_bold,
                                    10.3,
                                    tier_col,
                                );
                                label_w(
                                    txt,
                                    preview,
                                    &f.sans,
                                    10.2,
                                    MUTED,
                                    text_w,
                                    Justify::Left,
                                );
                            });
                        },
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
                    "Pips add both cards: Ace = 1, 2–10 = face value, Joker = 3.",
                    &f.sans,
                    12.8,
                    MUTED,
                );
                small_close_button(foot, f, Action::CloseOverlay, "BACK", 126.0);
            });
        });
    });
}

fn spawn_black_spells(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    pair: [usize; 2],
) {
    let game = ui.view();
    let Some(info) = game.pair_info_for_indices(HUMAN, PairColor::Black, pair) else {
        return;
    };
    let hand = &game.players[HUMAN].hand;
    let cards = [hand[info.indices[0]], hand[info.indices[1]]];
    let pip = info.pip_sum;
    let blast = cursed_fireball_damage(pip);
    let pip_cost = pip_sum_damage(pip);
    let multiple = game.pair_infos_for(HUMAN, PairColor::Black).len() > 1;
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(980.0, 676.0)).with_children(|m| {
            spawn_pair_header(
                m,
                f,
                art,
                cards,
                "BLACK MAGIC",
                "BLACK MAGIC · SPADES & CLUBS",
                &format!(
                    "{} PIPS · {} TIER  ·  CURSED FIREBALL {}  ·  SELF-COST {}",
                    pip,
                    pip_tier_label(pip),
                    blast,
                    pip_cost
                ),
                &format!(
                    "Spending {} + {}. High pips power Cursed Fireball; low pips reduce Lesser Evil and Rogue's Heist self-damage. Self-damage is paid first (Ward absorbs it); the spell still resolves if you fall.",
                    cards[0].name(),
                    cards[1].name()
                ),
            );
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                padding: UiRect::px(0.0, 0.0, 4.0, 0.0),
                ..default()
            })
            .with_children(|list| {
                for spell in BlackSpell::ALL {
                    let available = game.black_spell_available_for_pair(HUMAN, spell, info.indices);
                    let desc = spell.description_for(pip);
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
                    "Targets must be living and not behind Court Ward.",
                    &f.sans,
                    12.8,
                    MUTED,
                );
                foot.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|buttons| {
                    if multiple {
                        small_close_button(
                            buttons,
                            f,
                            Action::ChangePair(PairColor::Black),
                            "CHANGE PAIR",
                            164.0,
                        );
                    }
                    small_close_button(buttons, f, Action::CloseOverlay, "BACK", 118.0);
                });
            });
        });
    });
}

fn spawn_red_spells(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    pair: [usize; 2],
) {
    let game = ui.view();
    let Some(info) = game.pair_info_for_indices(HUMAN, PairColor::Red, pair) else {
        return;
    };
    let hand = &game.players[HUMAN].hand;
    let cards = [hand[info.indices[0]], hand[info.indices[1]]];
    let pip = info.pip_sum;
    let multiple = game.pair_infos_for(HUMAN, PairColor::Red).len() > 1;
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(980.0, 676.0)).with_children(|m| {
            spawn_pair_header(
                m,
                f,
                art,
                cards,
                "PROTECTION MAGIC",
                "PROTECTION MAGIC · HEARTS & DIAMONDS",
                &format!(
                    "{} PIPS · {} TIER  ·  REFLECT +{}  ·  HEAL {}  ·  WARD {}",
                    pip,
                    pip_tier_label(pip),
                    fire_shield_reflect_bonus(pip),
                    mending_bubble_heal(pip),
                    court_ward_bonus_ward(pip)
                ),
                &format!(
                    "Spending {} + {}. Higher pips strengthen all three protections: Fire Shield reflects more, Mending Bubble heals more, and Court Ward grants bonus Ward. Fire Shield and Court Ward cannot be stacked while active.",
                    cards[0].name(),
                    cards[1].name()
                ),
            );
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|list| {
                for spell in RedSpell::ALL {
                    let available = game.red_spell_available_for_pair(HUMAN, spell, info.indices);
                    let desc = spell.description_for(pip);
                    spawn_spell_option(
                        list,
                        f,
                        available,
                        Some(Action::ChooseRedSpell(spell)),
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
                    "Fire Shield and Court Ward last until your next turn; Mending Bubble heals at once.",
                    &f.sans,
                    12.8,
                    MUTED,
                );
                foot.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|buttons| {
                    if multiple {
                        small_close_button(
                            buttons,
                            f,
                            Action::ChangePair(PairColor::Red),
                            "CHANGE PAIR",
                            164.0,
                        );
                    }
                    small_close_button(buttons, f, Action::CloseOverlay, "BACK", 118.0);
                });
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
    let hand = &game.players[HUMAN].hand;
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(960.0, 492.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(1.0),
                ..default()
            })
            .with_children(|h| {
                label(h, "MASTER VELEHO · JOKER", &f.heading_bold, 12.5, GOLD);
                label(h, "WEAVE ANY BASIC SPELL", &f.title, 36.0, GOLD_BRIGHT);
                label_w(
                    h,
                    "Play the Joker as any basic spell below — court cards are unique and cannot be borrowed. It is spent as a Joker; Stoke is free once per turn. Pair options are on the card panel.",
                    &f.body_italic,
                    15.2,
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
                column_gap: Val::Px(9.0),
                row_gap: Val::Px(7.0),
                padding: UiRect::px(0.0, 0.0, 6.0, 0.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|grid| {
                for copy in CopySpell::ALL {
                    let available = match copy {
                        CopySpell::Stoke => !game.players[HUMAN].stoked_this_turn,
                        CopySpell::Eight | CopySpell::Nine | CopySpell::Ten => true,
                        CopySpell::Two => {
                            hand.len() >= 2
                                && !game.valid_targets(HUMAN, TargetKind::Duel).is_empty()
                        }
                        CopySpell::Ace => {
                            !game.valid_targets(HUMAN, TargetKind::Fireball).is_empty()
                        }
                    };
                    let name = copy.name();
                    let desc = copy_blurb(copy);
                    let w = 294.0;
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
                                height: Val::Px(112.0),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(1.0),
                                padding: UiRect::px(12.0, 12.0, 5.0, 5.0),
                                ..default()
                            },
                            |c| {
                                label(c, name, &f.heading_black, 16.6, GOLD_BRIGHT);
                                label_w(
                                    c,
                                    desc,
                                    &f.sans,
                                    11.0,
                                    Color::srgba_u8(220, 206, 180, 236),
                                    270.0,
                                    Justify::Left,
                                );
                            },
                        );
                    } else {
                        grid.spawn((
                            Node {
                                width: Val::Px(w),
                                height: Val::Px(112.0),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(1.0),
                                padding: UiRect::px(12.0, 12.0, 5.0, 5.0),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(11.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba_u8(10, 14, 22, 155)),
                            BorderColor::all(Color::srgba_u8(92, 80, 66, 130)),
                        ))
                        .with_children(|c| {
                            label(c, name, &f.heading_black, 16.6, Color::srgba_u8(150, 138, 120, 155));
                            let why = if matches!(copy, CopySpell::Stoke)
                                && game.players[HUMAN].stoked_this_turn
                            {
                                "Already stoked this turn."
                            } else {
                                "No legal target right now."
                            };
                            label_w(
                                c,
                                why,
                                &f.sans,
                                11.0,
                                Color::srgba_u8(136, 124, 108, 150),
                                270.0,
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
                let kept: Vec<String> = hand
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != idx)
                    .map(|(_, c)| c.name())
                    .collect();
                let kept_txt = if kept.is_empty() {
                    "—".to_string()
                } else {
                    truncate_chars(&kept.join(", "), 70)
                };
                label(
                    foot,
                    &format!("Kept in hand: {}", kept_txt),
                    &f.heading_bold,
                    11.6,
                    MUTED,
                );
                small_close_button(foot, f, Action::CloseOverlay, "BACK", 126.0);
            });
        });
    });
}

// ---------------------------------------------------------------------------
// AWAY-FROM-HAND CARD PICKERS (duel wager, theft, gift)
// ---------------------------------------------------------------------------
fn picker_card_width(n: usize) -> f32 {
    match n {
        0..=4 => 136.0,
        5 => 122.0,
        6 => 104.0,
        _ => 88.0,
    }
}

fn spawn_pick_card(
    row: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    action: Action,
    card: Card,
    w: f32,
    accent: Color,
    caption: &str,
) {
    let image_h = (w - 16.0) * 1.4 * 1.02;
    let h = image_h + 48.0;
    let look = ButtonLook {
        bg: Color::srgba_u8(13, 20, 33, 248),
        hover_bg: Color::srgba_u8(27, 42, 66, 250),
        border: Color::srgba_u8(164, 124, 62, 210),
        hover_border: accent,
        text: BONE,
        radius: 12.0,
        border_w: 2.0,
    };
    spawn_button(
        row,
        action,
        &look,
        Node {
            width: Val::Px(w),
            height: Val::Px(h),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(4.0),
            padding: UiRect::px(7.0, 7.0, 6.0, 5.0),
            flex_shrink: 0.0,
            overflow: Overflow::clip(),
            ..default()
        },
        |b| {
            b.spawn((
                Node {
                    width: Val::Px(w - 16.0),
                    height: Val::Px(image_h),
                    flex_shrink: 0.0,
                    border: UiRect::all(Val::Px(1.6)),
                    border_radius: BorderRadius::all(Val::Px(7.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BorderColor::all(if card.is_cursed_queen() {
                    Color::srgb_u8(255, 150, 180)
                } else {
                    Color::srgba_u8(200, 166, 96, 200)
                }),
                ImageNode {
                    image: art.cards[card.id as usize].clone(),
                    image_mode: NodeImageMode::Stretch,
                    ..default()
                },
            ));
            label(
                b,
                caption,
                &f.heading_bold,
                if w >= 120.0 { 10.6 } else { 9.2 },
                if card.is_cursed_queen() {
                    Color::srgb_u8(255, 170, 190)
                } else {
                    GOLD_BRIGHT
                },
            );
        },
    );
}

fn wager_caption(card: Card) -> String {
    if card.is_cursed_queen() {
        "STR 15 · CANNOT LOSE".to_string()
    } else {
        format!("STR {}", card.strength())
    }
}

fn spawn_wager_modal(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    opponent: usize,
    human_is_caster: bool,
) {
    let game = ui.view();
    let hand = &game.players[HUMAN].hand;
    let oname = game.players[opponent].name.clone();
    let (kicker, title) = if human_is_caster {
        ("DUEL OF HIDDEN WAGERS", format!("YOU CHALLENGED {}", oname.to_uppercase()))
    } else {
        ("DUEL OF HIDDEN WAGERS", format!("{} CHALLENGES YOU", oname.to_uppercase()))
    };
    let n = hand.len();
    let w = picker_card_width(n);
    let total_w = n as f32 * w + (n.saturating_sub(1)) as f32 * 10.0;
    let modal_w = (total_w + 120.0).clamp(760.0, 1240.0);
    spawn_backdrop(board, 212, |b| {
        b.spawn(modal_node(modal_w, 700.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(3.0),
                ..default()
            })
            .with_children(|h| {
                label(h, kicker, &f.heading_bold, 13.0, GOLD);
                label(h, &title, &f.title, 38.0, GOLD_BRIGHT);
                label_w(
                    h,
                    &format!(
                        "{} has already sealed a wager face down. Choose one of your cards to wager: higher strength wins; the loser discards their wager and takes 2 fire damage. Ties do nothing.",
                        oname
                    ),
                    &f.body,
                    17.0,
                    Color::srgba_u8(228, 214, 188, 242),
                    modal_w - 100.0,
                    Justify::Center,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|row| {
                for (idx, card) in hand.iter().copied().enumerate() {
                    let cap = wager_caption(card);
                    spawn_pick_card(
                        row,
                        f,
                        art,
                        Action::ChooseWager(idx),
                        card,
                        w,
                        CYAN,
                        &cap,
                    );
                }
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(34.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|foot| {
                label(
                    foot,
                    "Ace = 1 (weakest) · J = 11 · Q = 12 · K = 13 · Joker = 14 · Cursed Queen = 15",
                    &f.heading_bold,
                    12.2,
                    MUTED,
                );
            });
        });
    });
}

fn spawn_steal_modal(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    target: usize,
    cards: &[Card],
    replacement: bool,
) {
    let game = ui.view();
    let tname = game.players[target].name.clone();
    let n = cards.len();
    let w = picker_card_width(n);
    let total_w = n as f32 * w + (n.saturating_sub(1)) as f32 * 10.0;
    let modal_w = (total_w + 120.0).clamp(760.0, 1240.0);
    let (kicker, title, subtitle, footer) = if replacement {
        (
            "KING'S RANSOM · OPEN THEFT",
            format!("TAKE FROM {}'S HAND", tname.to_uppercase()),
            "The King names his price from their open hand. Choose one card to take into your own hand; its owner then draws a replacement from the deck.",
            "Stealing Cursed Queen is safe — you hold it, and they draw a replacement.",
        )
    } else {
        (
            "ROGUE'S HEIST · PIP-SUM THEFT",
            format!("STEAL FROM {}'S HAND", tname.to_uppercase()),
            "The heist reveals their whole hand to you. Choose one card to take into your own hand — the rest stay with them.",
            "Stealing Cursed Queen makes you its holder — safe, but it clogs your hand and cannot be played.",
        )
    };
    spawn_backdrop(board, 212, |b| {
        b.spawn(modal_node(modal_w, 700.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(3.0),
                ..default()
            })
            .with_children(|h| {
                label(h, kicker, &f.heading_bold, 13.0, GOLD);
                label(h, &title, &f.title, 38.0, GOLD_BRIGHT);
                label_w(
                    h,
                    subtitle,
                    &f.body,
                    17.0,
                    Color::srgba_u8(228, 214, 188, 242),
                    modal_w - 100.0,
                    Justify::Center,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|row| {
                for (idx, card) in cards.iter().copied().enumerate() {
                    let cap = if card.is_cursed_queen() {
                        "CURSED QUEEN · CURSE RISK".to_string()
                    } else if replacement {
                        format!("{} · STR {}", truncate_chars(&card.name(), 12).to_uppercase(), card.strength())
                    } else {
                        truncate_chars(&card.name(), 16).to_uppercase()
                    };
                    spawn_pick_card(
                        row,
                        f,
                        art,
                        Action::ChooseSteal(idx),
                        card,
                        w,
                        CYAN,
                        &cap,
                    );
                }
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(34.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|foot| {
                label(
                    foot,
                    footer,
                    &f.sans,
                    12.6,
                    MUTED,
                );
            });
        });
    });
}

/// Queen of Clubs · Queen's Command targeting the human: choose between
/// yielding the highest card and taking fire damage.
fn spawn_command_modal(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    caster: usize,
    highest: Card,
    damage: i32,
) {
    let game = ui.view();
    let cname = game.players[caster].name.clone();
    let hname = card_title(highest);
    let card_w = 170.0;
    let card_h = card_w * 1.4;
    spawn_backdrop(board, 214, |b| {
        b.spawn(modal_node(940.0, 716.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|h| {
                label(h, "QUEEN OF CLUBS · AN EDICT", &f.heading_bold, 13.0, GOLD);
                label(h, "QUEEN'S COMMAND", &f.title, 38.0, GOLD_BRIGHT);
                label_w(
                    h,
                    &format!(
                        "{} commands you to submit. Yield your highest card, or refuse and take {} fire damage.",
                        cname, damage
                    ),
                    &f.body,
                    17.0,
                    Color::srgba_u8(228, 214, 188, 242),
                    820.0,
                    Justify::Center,
                );
            });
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
                // Their highest card is shown so the price is clear.
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(6.0),
                    width: Val::Px(card_w + 40.0),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn((
                        Node {
                            width: Val::Px(card_w),
                            height: Val::Px(card_h),
                            border: UiRect::all(Val::Px(2.4)),
                            overflow: Overflow::clip(),
                            border_radius: BorderRadius::all(Val::Px(12.0)),
                            ..default()
                        },
                        BorderColor::all(if highest.is_cursed_queen() {
                            Color::srgb_u8(255, 150, 180)
                        } else {
                            CYAN
                        }),
                        BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
                        ImageNode {
                            image: art.cards[highest.id as usize].clone(),
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                    ));
                    label(col, "YOUR HIGHEST CARD", &f.heading_bold, 11.8, CYAN);
                    label(
                        col,
                        &hname,
                        &f.heading_black,
                        15.5,
                        if highest.is_cursed_queen() {
                            Color::srgb_u8(255, 150, 180)
                        } else {
                            CYAN
                        },
                    );
                    label(
                        col,
                        &format!("STR {}", highest.strength()),
                        &f.sans_bold,
                        12.2,
                        MUTED,
                    );
                });

                // The two possible answers.
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    row_gap: Val::Px(10.0),
                    width: Val::Px(384.0),
                    ..default()
                })
                .with_children(|col| {
                    let discard_cursed = highest.is_cursed_queen();
                    let discard_look = if discard_cursed {
                        ButtonLook {
                            bg: Color::srgb_u8(74, 24, 34),
                            hover_bg: Color::srgb_u8(116, 36, 48),
                            border: Color::srgb_u8(222, 108, 120),
                            hover_border: Color::srgb_u8(255, 186, 190),
                            text: Color::srgb_u8(255, 226, 226),
                            radius: 10.0,
                            border_w: 2.0,
                        }
                    } else {
                        ButtonLook {
                            radius: 10.0,
                            ..ButtonLook::secondary()
                        }
                    };
                    text_button(
                        col,
                        Action::CommandDiscard,
                        &discard_look,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(58.0),
                            ..default()
                        },
                        if discard_cursed {
                            "YIELD CURSED QUEEN · ELIMINATED"
                        } else {
                            "YIELD · DISCARD YOUR HIGHEST CARD"
                        },
                        &f.heading_black,
                        14.0,
                    );
                    label_w(
                        col,
                        if discard_cursed {
                            "Discarding Cursed Queen triggers its curse: you are eliminated. Refuse instead."
                        } else {
                            "Safe: no fire damage, but you lose the card shown on the left."
                        },
                        &f.sans_bold,
                        12.0,
                        if discard_cursed {
                            Color::srgb_u8(255, 156, 156)
                        } else {
                            MUTED
                        },
                        384.0,
                        Justify::Left,
                    );
                    text_button(
                        col,
                        Action::CommandTakeDamage,
                        &ButtonLook {
                            radius: 10.0,
                            bg: Color::srgb_u8(118, 46, 22),
                            hover_bg: Color::srgb_u8(168, 72, 30),
                            border: Color::srgb_u8(238, 158, 82),
                            hover_border: Color::srgb_u8(255, 228, 176),
                            text: Color::srgb_u8(255, 242, 218),
                            border_w: 2.0,
                        },
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(58.0),
                            ..default()
                        },
                        &format!("REFUSE · TAKE {} FIRE DAMAGE", damage),
                        &f.heading_black,
                        15.0,
                    );
                    let mut tip = format!(
                        "Keeps your hand intact. Fire Shield can turn this {} fire damage back; King's Hex adds 1 if you are hexed.",
                        damage
                    );
                    if game.players[HUMAN].fire_shield {
                        tip = format!(
                            "Your Fire Shield will prevent the {} fire damage and turn it back on {}!",
                            damage, cname
                        );
                    } else if game.hex_target() == Some(HUMAN) {
                        tip = format!(
                            "You are Hexed: the {} fire damage becomes {}!",
                            damage,
                            damage + HEX_BONUS
                        );
                    }
                    label_w(
                        col,
                        &tip,
                        &f.sans_bold,
                        12.0,
                        MUTED,
                        384.0,
                        Justify::Left,
                    );
                });
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(38.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|foot| {
                label(
                    foot,
                    "A refused Queen's Command lets the damage resolve through Ward, Fire Shield and King's Hex as usual.",
                    &f.sans,
                    12.0,
                    MUTED,
                );
            });
        });
    });
}

fn spawn_king_gift_modal(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    opponent: usize,
    human_is_caster: bool,
) {
    let game = ui.view();
    let hand = &game.players[HUMAN].hand;
    let oname = game.players[opponent].name.clone();
    let n = hand.len();
    let w = picker_card_width(n);
    let total_w = n as f32 * w + (n.saturating_sub(1)) as f32 * 10.0;
    let modal_w = (total_w + 120.0).clamp(760.0, 1240.0);
    let sub = if human_is_caster {
        format!("{} has sealed one of their cards. Choose one of yours to give, and you will receive theirs in return.", oname)
    } else {
        format!("{} sealed a King's Gift with you and has already chosen a card. Choose one of yours to give in return.", oname)
    };
    spawn_backdrop(board, 212, |b| {
        b.spawn(modal_node(modal_w, 700.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(3.0),
                ..default()
            })
            .with_children(|h| {
                label(h, "KING'S GIFT · HIDDEN SWAP", &f.heading_bold, 13.0, GOLD);
                label(h, "CHOOSE A CARD TO GIVE", &f.title, 38.0, GOLD_BRIGHT);
                label_w(
                    h,
                    &sub,
                    &f.body,
                    17.0,
                    Color::srgba_u8(228, 214, 188, 242),
                    modal_w - 100.0,
                    Justify::Center,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|row| {
                for (idx, card) in hand.iter().copied().enumerate() {
                    let cap = if card.is_cursed_queen() {
                        "GIVE CURSED QUEEN · DUMP THE CURSE".to_string()
                    } else if card.is_joker() {
                        "JOKER · STR 14".to_string()
                    } else {
                        format!("{} · STR {}", truncate_chars(&card.name(), 13).to_uppercase(), card.strength())
                    };
                    spawn_pick_card(
                        row,
                        f,
                        art,
                        Action::ChooseGift(idx),
                        card,
                        w,
                        CYAN,
                        &cap,
                    );
                }
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(34.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|foot| {
                label(
                    foot,
                    "Giving Cursed Queen is safe and passes the curse. Receiving it is safe too — but you may have been handed a burden.",
                    &f.sans,
                    12.6,
                    MUTED,
                );
            });
        });
    });
}

// ---------------------------------------------------------------------------
// GUESS PROMPT
// ---------------------------------------------------------------------------
fn spawn_guess_modal(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    _source: &PlaySource,
    target: usize,
) {
    let game = ui.view();
    let name = game.players[target].name.clone();
    let kicker = "JACK OF SPADES · NAME A RANK";
    let subtitle = format!(
        "Name a card {} may hold. Hit: they discard it and take 2 fire damage. Miss: you take 1 fire damage (Fool's Revenge). No Jacks; the Cursed Queen and Joker each need their own guess.",
        name
    );
    let known = game.human_notes.get(&target).cloned().unwrap_or_default();
    let hand_len = game.players[target].hand.len();
    let shown_known = known.len().min(hand_len);

    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(1040.0, 700.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(3.0),
                ..default()
            })
            .with_children(|h| {
                label(h, kicker, &f.heading_bold, 13.0, GOLD);
                label(h, &format!("JACK'S GUESS · {}", name.to_uppercase()), &f.title, 36.0, GOLD_BRIGHT);
                label_w(
                    h,
                    &subtitle,
                    &f.body,
                    16.0,
                    Color::srgba_u8(228, 214, 188, 242),
                    930.0,
                    Justify::Center,
                );
            });

            // Known cards take the spotlight: large face-up cards that can be
            // hovered to inspect. The panel sits above the guess grid in local
            // Z order so an enlarged card can float over the buttons below.
            m.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::px(14.0, 14.0, 7.0, 10.0),
                    border: UiRect::all(Val::Px(1.8)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(15, 43, 60, 235)),
                BorderColor::all(Color::srgba_u8(116, 208, 238, 195)),
                ZIndex(5),
            ))
            .with_children(|panel| {
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    })
                    .with_children(|row| {
                        label(
                            row,
                            &format!(
                                "KNOWN IN {}'S HAND · {}/{} SEEN",
                                name.to_uppercase(),
                                shown_known,
                                hand_len
                            ),
                            &f.heading_bold,
                            13.0,
                            CYAN,
                        );
                        if shown_known > 0 {
                            label(
                                row,
                                "HOVER A CARD TO ENLARGE IT",
                                &f.heading_bold,
                                9.8,
                                Color::srgba_u8(178, 218, 234, 220),
                            );
                        }
                    });

                if shown_known > 0 {
                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            flex_wrap: FlexWrap::Wrap,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            column_gap: Val::Px(10.0),
                            row_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|cards_row| {
                            for card in known.iter().take(shown_known) {
                                let cursed = card.is_cursed_queen();
                                cards_row.spawn((
                                    Node {
                                        width: Val::Px(88.0),
                                        height: Val::Px(123.0),
                                        flex_shrink: 0.0,
                                        border: UiRect::all(Val::Px(2.0)),
                                        overflow: Overflow::clip(),
                                        border_radius: BorderRadius::all(Val::Px(8.0)),
                                        ..default()
                                    },
                                    BorderColor::all(if cursed {
                                        Color::srgb_u8(255, 150, 180)
                                    } else {
                                        CYAN
                                    }),
                                    BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
                                    ImageNode {
                                        image: art.cards[card.id as usize].clone(),
                                        image_mode: NodeImageMode::Stretch,
                                        ..default()
                                    },
                                    Hovered::default(),
                                    HoverZoom {
                                        amount: 0.0,
                                        zoom: 2.05,
                                        lift: 4.0,
                                        hover_z: 50,
                                        rest_z: 1,
                                    },
                                    UiTransform::IDENTITY,
                                    ZIndex(1),
                                ));
                            }
                        });
                } else {
                    label(
                        panel,
                        &format!(
                            "No cards from {}'s hand are known yet. Use Queen's Gaze, King's Ransom, a duel wager, King's Gift or Rogue's Heist to learn them.",
                            name
                        ),
                        &f.body_italic,
                        15.5,
                        Color::srgba_u8(196, 222, 232, 228),
                    );
                }
            });

            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                align_content: AlignContent::Center,
                column_gap: Val::Px(10.0),
                row_gap: Val::Px(10.0),
                padding: UiRect::px(8.0, 8.0, 4.0, 4.0),
                ..default()
            })
            .with_children(|grid| {
                for guess in Guess::ALL {
                    let is_cursed = guess == Guess::CursedQueen;
                    let look = if is_cursed {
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
                            width: Val::Px(if is_cursed { 178.0 } else { 150.0 }),
                            height: Val::Px(52.0),
                            ..default()
                        },
                        guess.label().to_uppercase(),
                        &f.heading_black,
                        15.5,
                    );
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
                label(
                    foot,
                    "No Jacks · Cursed Queen and Joker need exact guesses · Discarded Cursed Queen = curse",
                    &f.sans,
                    12.0,
                    MUTED,
                );
                small_close_button(foot, f, Action::CancelGuess, "CANCEL", 136.0);
            });
        });
    });
}

// ---------------------------------------------------------------------------
// REVEAL (Queen's Gaze — the target's whole hand)
// ---------------------------------------------------------------------------
fn spawn_reveal(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    title: &str,
    subtitle: &str,
    cards: &[Card],
    footer: &str,
) {
    let n = cards.len().max(1);
    let card_w: f32 = match n {
        1 => 150.0,
        2 => 142.0,
        3 => 128.0,
        4 => 112.0,
        5 => 98.0,
        6 => 86.0,
        _ => 76.0,
    };
    let card_h = card_w * 1.4;
    spawn_backdrop(board, 205, |b| {
        b.spawn(modal_node(940.0, 704.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(3.0),
                ..default()
            })
            .with_children(|h| {
                label(h, "A SECRET REVEALED · ONLY YOU SEE THIS", &f.heading_bold, 12.5, GOLD);
                label(h, title, &f.title, 36.0, GOLD_BRIGHT);
                label_w(
                    h,
                    subtitle,
                    &f.body_italic,
                    18.5,
                    BONE,
                    800.0,
                    Justify::Center,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|mid| {
                mid.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::FlexStart,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|row| {
                    for card in cards {
                        row.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(4.0),
                            width: Val::Px(card_w),
                            ..default()
                        })
                        .with_children(|col| {
                            col.spawn((
                                Node {
                                    width: Val::Px(card_w),
                                    height: Val::Px(card_h),
                                    border: UiRect::all(Val::Px(2.4)),
                                    overflow: Overflow::clip(),
                                    border_radius: BorderRadius::all(Val::Px(12.0)),
                                    ..default()
                                },
                                BorderColor::all(if card.is_cursed_queen() {
                                    Color::srgb_u8(255, 150, 180)
                                } else {
                                    CYAN
                                }),
                                BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
                                ImageNode {
                                    image: art.cards[card.id as usize].clone(),
                                    image_mode: NodeImageMode::Stretch,
                                    ..default()
                                },
                            ));
                            let caption = if let Some(court) = card.court() {
                                court.name().to_string()
                            } else {
                                truncate_chars(&card.name(), 18)
                            };
                            label_w(
                                col,
                                &caption,
                                &f.sans_bold,
                                if card_w >= 110.0 { 12.2 } else { 9.6 },
                                if card.is_cursed_queen() {
                                    Color::srgb_u8(255, 150, 180)
                                } else {
                                    BONE
                                },
                                card_w + 8.0,
                                Justify::Center,
                            );
                        });
                    }
                });
                label_w(
                    mid,
                    footer,
                    &f.body,
                    16.0,
                    Color::srgba_u8(202, 186, 160, 232),
                    700.0,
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
                    "You are the last wizard standing with {} HP.",
                    game.players[HUMAN].final_hp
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
                "{} is the last wizard standing with {} HP. Your candle goes out.",
                game.players[w].name,
                game.players[w].final_hp.max(0)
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
                "You claim the best-of-five match with {} round wins (best reply: {}). The circle bows to the Oldest and Wisest.",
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
