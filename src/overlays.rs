//! Modal overlays: rules, pause menu, chronicle, Joker spell chooser,
//! guess prompts, peeks, Cursed Queen confirmation and the end-of-game summary.

use bevy::picking::hover::Hovered;
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::{widget::NodeImageMode, ScrollPosition};
use bevy::ui_widgets::{Button, ScrollArea};

use crate::game::*;
use crate::layout::LayoutMetrics;
use crate::rules::{RULES, RULES_PAGE_COUNT};
use crate::ui::*;

pub fn spawn_overlays(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    layout: &LayoutMetrics,
) {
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
                spawn_reveal(board, f, art, layout, title, subtitle, cards, footer);
                return;
            }
            Some(Await::Wager {
                opponent,
                human_is_caster,
                ..
            }) => {
                spawn_wager_modal(board, f, art, ui, layout, *opponent, *human_is_caster);
                return;
            }
            Some(Await::Steal {
                target,
                cards,
                replacement,
            }) => {
                spawn_steal_modal(board, f, art, ui, layout, *target, cards, *replacement);
                return;
            }
            Some(Await::Command {
                caster,
                highest,
                damage,
            }) => {
                spawn_command_modal(board, f, art, ui, layout, *caster, *highest, *damage);
                return;
            }
            Some(Await::KingGift {
                opponent,
                human_is_caster,
                ..
            }) => {
                spawn_king_gift_modal(board, f, art, ui, layout, *opponent, *human_is_caster);
                return;
            }
            _ => {}
        }
    }

    if let Some(overlay) = &ui.overlay {
        match overlay {
            Overlay::Rules { page, from } => spawn_rules(board, f, ui, layout, *page, *from),
            Overlay::GameMenu => spawn_game_menu(board, f, ui, layout),
            Overlay::Log => spawn_log(board, f, ui, layout),
            Overlay::DiscardPile => spawn_discard_pile(board, f, art, ui, layout),
            Overlay::OpponentHand { pid } => spawn_opponent_hand(board, f, art, ui, layout, *pid),
            Overlay::JokerSpells { idx } => spawn_joker_spells(board, f, ui, layout, *idx),
            Overlay::Guess { source, target } => {
                spawn_guess_modal(board, f, art, ui, layout, source, *target)
            }
        }
        return;
    }

    if ui.screen == Screen::Game
        && ui.game.phase == Phase::GameOver
        && !ui.is_presenting()
        && ui.end_screen_ready
    {
        spawn_end_modal(board, f, art, ui, layout);
    }
}

fn backdrop_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

const MODAL_BORDER_W: f32 = 2.2;

fn modal_pad_x(compact: bool) -> f32 {
    if compact { 16.0 } else { 24.0 }
}

fn modal_pad_y(compact: bool) -> f32 {
    if compact { 12.0 } else { 20.0 }
}

fn modal_node(layout: &LayoutMetrics, ideal_w: f32, ideal_h: f32) -> (Node, BackgroundColor, BorderColor) {
    let (w, h) = layout.modal_size(ideal_w, ideal_h);
    let compact = layout.is_compact();
    let pad_x = modal_pad_x(compact);
    let pad_y = modal_pad_y(compact);
    (
        Node {
            width: Val::Px(w),
            height: Val::Px(h),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(if compact { 6.0 } else { 10.0 }),
            padding: UiRect::px(pad_x, pad_x, pad_y, pad_y - 2.0),
            border: UiRect::all(Val::Px(MODAL_BORDER_W)),
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(Val::Px(if compact { 14.0 } else { 20.0 })),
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
            GlobalZIndex(500),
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
fn spawn_rules(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    _ui: &UiState,
    layout: &LayoutMetrics,
    page: usize,
    _from: RulesFrom,
) {
    let page = page.min(RULES_PAGE_COUNT - 1);
    let pg = &RULES[page];
    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(layout, 1280.0, 780.0)).with_children(|m| {
            // Header
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexEnd,
                justify_content: JustifyContent::SpaceBetween,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|head| {
                head.spawn(Node {
                    flex_grow: 1.0,
                    min_width: Val::Px(0.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(1.0),
                    ..default()
                })
                .with_children(|h| {
                    label(h, pg.kicker, &f.heading_bold, if compact { 9.8 } else { 12.0 }, GOLD);
                    label(h, pg.title, &f.title, if compact || portrait { 24.0 } else { 34.0 }, GOLD_BRIGHT);
                });
                h_spacer_row(head, |r| {
                    label(
                        r,
                        format!("PAGE {}/{}", page + 1, RULES_PAGE_COUNT),
                        &f.heading_bold,
                        if compact { 10.6 } else { 12.5 },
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

            // Two flex columns on landscape, one column on portrait.
            let sections = pg.sections;
            let split = (sections.len() + 1) / 2;
            let cols: Vec<&[(&str, &str)]> = if portrait {
                vec![sections]
            } else {
                vec![&sections[..split], &sections[split..]]
            };
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: if portrait { FlexDirection::Column } else { FlexDirection::Row },
                column_gap: Val::Px(if compact { 18.0 } else { 26.0 }),
                row_gap: Val::Px(if portrait { 8.0 } else { 0.0 }),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|body| {
                for col_sections in cols {
                    body.spawn(Node {
                        flex_grow: 1.0,
                        flex_basis: if portrait { Val::Auto } else { Val::Px(0.0) },
                        min_width: Val::Px(0.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(if compact { 7.0 } else { 11.0 }),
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
                                label(
                                    sec,
                                    *heading,
                                    &f.heading_bold,
                                    if compact { 12.2 } else { 16.5 },
                                    GOLD_BRIGHT,
                                );
                                label_wrap(
                                    sec,
                                    *text,
                                    &f.body,
                                    if compact { 11.0 } else { 14.8 },
                                    Color::srgba_u8(230, 216, 190, 246),
                                    Justify::Left,
                                );
                            });
                        }
                    });
                }
            });

            // Footer navigation
            let foot_btn_h = if compact { 34.0 } else { 40.0 };
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(foot_btn_h + 2.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|foot| {
                if page > 0 {
                    small_close_button(foot, f, Action::RulesNav(-1), "PREVIOUS", if compact { 112.0 } else { 142.0 });
                } else {
                    disabled_button(
                        foot,
                        Node {
                            width: Val::Px(if compact { 112.0 } else { 142.0 }),
                            height: Val::Px(foot_btn_h),
                            ..default()
                        },
                        "PREVIOUS",
                        &f.heading_bold,
                        if compact { 11.4 } else { 13.5 },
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
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|r| {
                    if page + 1 < RULES_PAGE_COUNT {
                        small_close_button(r, f, Action::RulesNav(1), "NEXT", if compact { 92.0 } else { 118.0 });
                    } else {
                        disabled_button(
                            r,
                            Node {
                                width: Val::Px(if compact { 92.0 } else { 118.0 }),
                                height: Val::Px(foot_btn_h),
                                ..default()
                            },
                            "NEXT",
                            &f.heading_bold,
                            if compact { 11.4 } else { 13.5 },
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
                            width: Val::Px(if compact { 108.0 } else { 142.0 }),
                            height: Val::Px(foot_btn_h),
                            ..default()
                        },
                        "CLOSE",
                        &f.heading_black,
                        if compact { 12.2 } else { 14.5 },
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
fn spawn_game_menu(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    ui: &UiState,
    layout: &LayoutMetrics,
) {
    let compact = layout.is_compact();
    let btn_h = if compact { 42.0 } else { 48.0 };
    spawn_backdrop(board, 190, |b| {
        b.spawn(modal_node(layout, 480.0, 560.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                margin: UiRect::px(0.0, 0.0, 4.0, 2.0),
                ..default()
            })
            .with_children(|h| {
                label(h, "VELEHO 3.0", &f.heading_bold, if compact { 11.0 } else { 13.0 }, GOLD);
                label(h, "PAUSED", &f.title, if compact { 32.0 } else { 44.0 }, GOLD_BRIGHT);
                label_wrap(
                    h,
                    "Paused. No fireball flies until you return.",
                    &f.body_italic,
                    if compact { 14.0 } else { 17.5 },
                    MUTED,
                    Justify::Center,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(if compact { 5.0 } else { 7.0 }),
                ..default()
            })
            .with_children(|list| {
                let mut entries: Vec<(Action, String, bool, bool)> = vec![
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
                ];
                if fullscreen_button_supported() {
                    entries.push((
                        Action::ToggleFullscreen,
                        "FULLSCREEN".into(),
                        false,
                        false,
                    ));
                }
                entries.extend([
                    (Action::Restart, "RESTART · NEW MATCH".into(), false, false),
                    (Action::MainMenu, "MAIN MENU".into(), false, false),
                    (Action::Quit, "QUIT GAME".into(), false, true),
                ]);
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
                            height: Val::Px(btn_h),
                            ..default()
                        },
                        text,
                        if primary {
                            &f.heading_black
                        } else {
                            &f.heading_bold
                        },
                        if compact { 14.0 } else { 16.5 },
                    );
                }
            });
            m.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            label(
                m,
                "TIP · Press Esc to resume.",
                &f.sans,
                if compact { 10.8 } else { 12.6 },
                Color::srgba_u8(160, 146, 124, 200),
            );
        });
    });
}

// ---------------------------------------------------------------------------
// CHRONICLE / LOG
// ---------------------------------------------------------------------------
fn spawn_log(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    ui: &UiState,
    layout: &LayoutMetrics,
) {
    let compact = layout.is_compact();
    let log = &ui.view().log;
    let total = log.len();

    spawn_backdrop(board, 195, |b| {
        b.spawn(modal_node(layout, 1000.0, 760.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexEnd,
                justify_content: JustifyContent::SpaceBetween,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|head| {
                head.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(1.0),
                    ..default()
                })
                .with_children(|h| {
                    label(h, "FULL HISTORY", &f.heading_bold, if compact { 9.8 } else { 12.0 }, GOLD);
                    label(h, "CHRONICLE", &f.title, if compact { 25.0 } else { 35.0 }, GOLD_BRIGHT);
                });
                label(
                    head,
                    if total == 0 {
                        "EMPTY".to_string()
                    } else {
                        format!("{} ENTRIES · NEWEST FIRST", total)
                    },
                    &f.heading_bold,
                    if compact { 10.6 } else { 12.5 },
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
            m.spawn((
                ScrollArea,
                ScrollPosition(Vec2::ZERO),
                Node {
                    width: Val::Percent(100.0),
                    flex_grow: 1.0,
                    min_height: Val::Px(0.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(if compact { 3.0 } else { 5.0 }),
                    overflow: Overflow::scroll_y(),
                    padding: UiRect::px(0.0, 8.0, 2.0, 2.0),
                    ..default()
                },
            ))
            .with_children(|list| {
                if log.is_empty() {
                    list.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_grow: 1.0,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_children(|empty| {
                        label(empty, "The chronicle is empty.", &f.body_italic, 17.0, MUTED);
                    });
                    return;
                }
                for entry in log.iter().rev() {
                    list.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::FlexStart,
                            column_gap: Val::Px(8.0),
                            padding: UiRect::px(8.0, 8.0, if compact { 3.0 } else { 6.0 }, if compact { 3.0 } else { 6.0 }),
                            border_radius: BorderRadius::all(Val::Px(7.0)),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(Color::srgba_u8(255, 255, 255, 8)),
                    ))
                    .with_children(|row| {
                        row.spawn((
                            Node {
                                width: Val::Px(if compact { 36.0 } else { 44.0 }),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            children![(
                                Text::new(format!("T{}", entry.turn)),
                                TextFont {
                                    font: f.heading_bold.clone().into(),
                                    font_size: FontSize::Px(readable_size(if compact { 10.2 } else { 12.2 })),
                                    ..default()
                                },
                                TextColor(GOLD_DIM),
                                TextLayout::justify(Justify::Left),
                            )],
                        ));
                        label_wrap(
                            row,
                            &entry.text,
                            &f.sans_medium,
                            if compact { 10.6 } else { 13.0 },
                            log_kind_color(entry.kind),
                            Justify::Left,
                        );
                    });
                }
            });
            let foot_h = if compact { 34.0 } else { 40.0 };
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(foot_h + 2.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|foot| {
                label(foot, "Newest first · scroll to browse.", &f.body_italic, if compact { 11.6 } else { 14.0 }, MUTED);
                text_button(
                    foot,
                    Action::CloseOverlay,
                    &ButtonLook {
                        radius: 9.0,
                        ..ButtonLook::primary()
                    },
                    Node {
                        width: Val::Px(if compact { 100.0 } else { 130.0 }),
                        height: Val::Px(foot_h),
                        ..default()
                    },
                    "CLOSE",
                    &f.heading_black,
                    if compact { 12.0 } else { 14.5 },
                );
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
    layout: &LayoutMetrics,
) {
    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    let (modal_w, _modal_h) = layout.modal_size(1220.0, 760.0);
    let pad_x = modal_pad_x(compact);
    let scroll_gutter = 8.0;
    let inner_w = (modal_w - pad_x * 2.0 - MODAL_BORDER_W * 2.0 - scroll_gutter).max(240.0);
    let cols = if portrait { 3 } else { 5 };
    let gap_x = if compact { 6.0 } else { 10.0 };
    let item_w = ((inner_w - gap_x * (cols - 1) as f32) / cols as f32).floor().max(110.0);
    let item_h: f32 = if compact { 78.0 } else if portrait { 74.0 } else { 90.0 };
    let thumb_h: f32 = item_h - 14.0;
    let thumb_w = (thumb_h / 1.4).round();

    let game = ui.view();
    let total = game.discard.len();
    let entries: Vec<(usize, crate::game::Card)> = game
        .discard
        .iter()
        .enumerate()
        .rev()
        .map(|(i, c)| (i + 1, *c))
        .collect();

    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(layout, 1220.0, 760.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexEnd,
                justify_content: JustifyContent::SpaceBetween,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|head| {
                head.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(0.0),
                    ..default()
                })
                .with_children(|h| {
                    label(h, "DISCARDED THIS ROUND", &f.heading_bold, if compact { 9.8 } else { 12.0 }, GOLD);
                    label(h, "DISCARD PILE", &f.title, if compact || portrait { 25.0 } else { 35.0 }, GOLD_BRIGHT);
                });
                label(
                    head,
                    if total == 0 {
                        "EMPTY".to_string()
                    } else {
                        format!("{} CARD{} · NEWEST FIRST", total, if total == 1 { "" } else { "S" })
                    },
                    &f.heading_bold,
                    if compact { 10.2 } else { 12.0 },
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

            m.spawn((
                ScrollArea,
                ScrollPosition(Vec2::ZERO),
                Node {
                    width: Val::Percent(100.0),
                    flex_grow: 1.0,
                    min_height: Val::Px(0.0),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::px(0.0, scroll_gutter, 4.0, 2.0),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
            ))
            .with_children(|scroll| {
                if entries.is_empty() {
                    scroll
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_grow: 1.0,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        })
                        .with_children(|empty| {
                            label(empty, "The discard pile is empty.", &f.body_italic, 17.0, MUTED);
                        });
                    return;
                }
                scroll
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_shrink: 0.0,
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        align_content: AlignContent::FlexStart,
                        justify_content: JustifyContent::FlexStart,
                        column_gap: Val::Px(gap_x),
                        row_gap: Val::Px(if compact { 6.0 } else { 8.0 }),
                        ..default()
                    })
                    .with_children(|grid| {
                for (order, card) in entries {
                    let newest = order == total;
                    let oldest = order == 1;
                    let tag = if newest {
                        "NEWEST"
                    } else if oldest {
                        "OLDEST"
                    } else {
                        "DISCARDED"
                    };
                    grid.spawn((
                        Node {
                            width: Val::Px(item_w),
                            height: Val::Px(item_h),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(if compact { 6.0 } else { 9.0 }),
                            padding: UiRect::px(if compact { 6.0 } else { 8.0 }, if compact { 6.0 } else { 8.0 }, 5.0, 5.0),
                            border: UiRect::all(Val::Px(if newest { 2.0 } else { 1.2 })),
                            border_radius: BorderRadius::all(Val::Px(10.0)),
                            overflow: Overflow::clip(),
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
                                width: Val::Px(thumb_w),
                                height: Val::Px(thumb_h),
                                flex_shrink: 0.0,
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(5.0)),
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
                            Hovered::default(),
                            CardTooltip { card },
                        ));
                        item.spawn(Node {
                            flex_grow: 1.0,
                            min_width: Val::Px(0.0),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::Center,
                            row_gap: Val::Px(1.0),
                            overflow: Overflow::clip(),
                            ..default()
                        })
                        .with_children(|txt| {
                            label_wrap(
                                txt,
                                card.name(),
                                &f.body_semibold,
                                if compact { 10.6 } else { 13.8 },
                                if newest { GOLD_BRIGHT } else { BONE },
                                Justify::Left,
                            );
                            label(
                                txt,
                                format!("#{order} · {tag}"),
                                &f.sans_bold,
                                if compact { 8.0 } else { 9.2 },
                                if newest { AMBER } else { MUTED },
                            );
                        });
                    });
                }
                    });
            });

            let foot_h = if compact { 34.0 } else { 40.0 };
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(foot_h + 2.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|foot| {
                label(
                    foot,
                    "Newest first · scroll to browse.",
                    &f.body_italic,
                    if compact { 11.6 } else { 14.0 },
                    MUTED,
                );
                text_button(
                    foot,
                    Action::CloseOverlay,
                    &ButtonLook {
                        radius: 9.0,
                        ..ButtonLook::primary()
                    },
                    Node {
                        width: Val::Px(if compact { 100.0 } else { 130.0 }),
                        height: Val::Px(foot_h),
                        ..default()
                    },
                    "CLOSE",
                    &f.heading_black,
                    if compact { 12.0 } else { 14.0 },
                );
            });
        });
    });
}

// ---------------------------------------------------------------------------
// OPPONENT HAND
// ---------------------------------------------------------------------------
fn spawn_opponent_hand(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    layout: &LayoutMetrics,
    pid: usize,
) {
    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    let game = ui.view();
    let player = &game.players[pid];
    let known = game.human_notes.get(&pid).cloned().unwrap_or_default();
    let hand_len = player.hand.len();
    let seen_count = known.len().min(hand_len);
    let unseen = hand_len.saturating_sub(seen_count);
    let name = player.name.clone();

    let (modal_w, _) = layout.modal_size(1080.0, 700.0);
    let pad_x = modal_pad_x(compact);
    let scroll_gutter = 8.0;
    let inner_w =
        (modal_w - pad_x * 2.0 - MODAL_BORDER_W * 2.0 - scroll_gutter).max(200.0);
    let cols = if portrait {
        3
    } else if compact {
        4
    } else {
        5
    };
    let gap = if compact { 7.0 } else { 9.0 };
    let card_w = ((inner_w - gap * (cols - 1) as f32) / cols as f32)
        .floor()
        .clamp(72.0, 142.0);
    let card_h = (card_w * 1.4).round();

    spawn_backdrop(board, 205, |b| {
        b.spawn(modal_node(layout, 1080.0, 700.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|h| {
                label(
                    h,
                    "OPPONENT HAND · ONLY YOU SEE THIS",
                    &f.heading_bold,
                    if compact { 9.8 } else { 12.0 },
                    GOLD,
                );
                label(
                    h,
                    &format!("{}'S HAND", name.to_uppercase()),
                    &f.title,
                    if compact || portrait { 24.0 } else { 34.0 },
                    GOLD_BRIGHT,
                );
                let subtitle = if hand_len == 0 {
                    "Their hand is empty.".to_string()
                } else if unseen == 0 {
                    format!(
                        "All {} card{} are known to you.",
                        hand_len,
                        if hand_len == 1 { "" } else { "s" }
                    )
                } else {
                    format!(
                        "{} of {} cards seen · {} hidden",
                        seen_count, hand_len, unseen
                    )
                };
                label_wrap(
                    h,
                    &subtitle,
                    &f.body,
                    if compact { 12.6 } else { 16.5 },
                    Color::srgba_u8(228, 214, 188, 242),
                    Justify::Center,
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
            m.spawn((
                ScrollArea,
                ScrollPosition(Vec2::ZERO),
                Node {
                    width: Val::Percent(100.0),
                    flex_grow: 1.0,
                    min_height: Val::Px(0.0),
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::scroll_y(),
                    padding: UiRect::px(0.0, scroll_gutter, 4.0, 2.0),
                    ..default()
                },
            ))
            .with_children(|scroll| {
                if hand_len == 0 {
                    scroll
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_grow: 1.0,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        })
                        .with_children(|empty| {
                            label(empty, "Their hand is empty.", &f.body_italic, 17.0, MUTED);
                        });
                    return;
                }
                scroll
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_shrink: 0.0,
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        align_content: AlignContent::FlexStart,
                        justify_content: JustifyContent::Center,
                        column_gap: Val::Px(gap),
                        row_gap: Val::Px(gap),
                        ..default()
                    })
                    .with_children(|grid| {
                        for card in known.iter().take(seen_count) {
                            grid.spawn(Node {
                                width: Val::Px(card_w),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(4.0),
                                ..default()
                            })
                            .with_children(|tile| {
                                tile.spawn((
                                    Node {
                                        width: Val::Px(card_w),
                                        height: Val::Px(card_h),
                                        flex_shrink: 0.0,
                                        border: UiRect::all(Val::Px(2.0)),
                                        overflow: Overflow::clip(),
                                        border_radius: BorderRadius::all(Val::Px(9.0)),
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
                                    CardTooltip { card: *card },
                                ));
                                label_wrap(
                                    tile,
                                    card.name(),
                                    &f.sans_bold,
                                    if compact { 9.2 } else { 10.6 },
                                    BONE,
                                    Justify::Center,
                                );
                            });
                        }
                        if unseen > 0 {
                            grid.spawn(Node {
                                width: Val::Px(card_w),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(4.0),
                                ..default()
                            })
                            .with_children(|tile| {
                                tile.spawn((
                                    Node {
                                        width: Val::Px(card_w),
                                        height: Val::Px(card_h),
                                        flex_shrink: 0.0,
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        border: UiRect::all(Val::Px(1.5)),
                                        overflow: Overflow::clip(),
                                        border_radius: BorderRadius::all(Val::Px(9.0)),
                                        ..default()
                                    },
                                    BorderColor::all(Color::srgba_u8(170, 134, 76, 210)),
                                    BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
                                    ImageNode {
                                        image: art.card_back.clone(),
                                        color: Color::srgba(0.62, 0.64, 0.72, 1.0),
                                        image_mode: NodeImageMode::Stretch,
                                        ..default()
                                    },
                                ))
                                .with_children(|stack| {
                                    stack
                                        .spawn((
                                            Node {
                                                padding: UiRect::px(6.0, 6.0, 2.0, 2.0),
                                                border_radius: BorderRadius::all(Val::Px(6.0)),
                                                border: UiRect::all(Val::Px(1.0)),
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgba_u8(8, 14, 24, 232)),
                                            BorderColor::all(GOLD),
                                        ))
                                        .with_children(|b| {
                                            label(b, format!("×{unseen}"), &f.sans_bold, 11.5, GOLD_BRIGHT);
                                        });
                                });
                                label_wrap(
                                    tile,
                                    &format!("HIDDEN ×{}", unseen),
                                    &f.sans_bold,
                                    if compact { 9.2 } else { 10.6 },
                                    MUTED,
                                    Justify::Center,
                                );
                            });
                        }
                    });
            });
            let foot_h = if compact { 34.0 } else { 40.0 };
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(foot_h + 2.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|foot| {
                label(
                    foot,
                    "Only you can see these cards.",
                    &f.body_italic,
                    if compact { 11.6 } else { 14.0 },
                    MUTED,
                );
                text_button(
                    foot,
                    Action::CloseOverlay,
                    &ButtonLook {
                        radius: 9.0,
                        ..ButtonLook::primary()
                    },
                    Node {
                        width: Val::Px(if compact { 100.0 } else { 130.0 }),
                        height: Val::Px(foot_h),
                        ..default()
                    },
                    "CLOSE",
                    &f.heading_black,
                    if compact { 12.0 } else { 14.0 },
                );
            });
        });
    });
}

// ---------------------------------------------------------------------------
// SPELL CHOOSERS
// ---------------------------------------------------------------------------
fn spawn_joker_spells(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    ui: &UiState,
    layout: &LayoutMetrics,
    idx: usize,
) {
    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    let ideal_h = if portrait {
        600.0
    } else if compact {
        420.0
    } else {
        492.0
    };
    let (modal_w, _) = layout.modal_size(960.0, ideal_h);
    let pad_x = modal_pad_x(compact);
    let cols = if portrait { 2 } else { 3 };
    let gap = if compact { 7.0 } else { 9.0 };
    let row_gap = if compact { 6.0 } else { 8.0 };
    let inner_w = (modal_w - pad_x * 2.0 - MODAL_BORDER_W * 2.0).max(160.0);
    let card_w = ((inner_w - gap * (cols - 1) as f32) / cols as f32).floor().max(120.0);
    let card_h = if compact {
        100.0
    } else if portrait {
        116.0
    } else {
        118.0
    };

    let game = ui.view();
    let hand = &game.players[HUMAN].hand;
    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(layout, 960.0, ideal_h)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(1.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|h| {
                label(h, "MASTER VELEHO · JOKER", &f.heading_bold, if compact { 9.8 } else { 12.2 }, GOLD);
                label(h, "WEAVE ANY BASIC SPELL", &f.title, if compact || portrait { 24.0 } else { 34.0 }, GOLD_BRIGHT);
                label_wrap(
                    h,
                    "Play the Joker as any basic spell below.",
                    &f.body_italic,
                    if compact { 12.2 } else { 14.8 },
                    Color::srgba_u8(212, 196, 168, 238),
                    Justify::Left,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_content: AlignContent::Center,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(gap),
                row_gap: Val::Px(row_gap),
                padding: UiRect::px(0.0, 0.0, 4.0, 0.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|grid| {
                for copy in CopySpell::ALL {
                    let available = match copy {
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
                                width: Val::Px(card_w),
                                height: Val::Px(card_h),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(1.0),
                                padding: UiRect::px(10.0, 10.0, 4.0, 4.0),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            |c| {
                                label(c, name, &f.heading_black, if compact { 13.5 } else { 16.2 }, GOLD_BRIGHT);
                                label_wrap(
                                    c,
                                    desc,
                                    &f.sans,
                                    if compact { 9.5 } else { 10.8 },
                                    Color::srgba_u8(220, 206, 180, 236),
                                    Justify::Left,
                                );
                            },
                        );
                    } else {
                        grid.spawn((
                            Node {
                                width: Val::Px(card_w),
                                height: Val::Px(card_h),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(1.0),
                                padding: UiRect::px(10.0, 10.0, 4.0, 4.0),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(11.0)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(Color::srgba_u8(10, 14, 22, 155)),
                            BorderColor::all(Color::srgba_u8(92, 80, 66, 130)),
                        ))
                        .with_children(|c| {
                            label(c, name, &f.heading_black, if compact { 13.5 } else { 16.2 }, Color::srgba_u8(150, 138, 120, 155));
                            label_wrap(
                                c,
                                "No legal target right now.",
                                &f.sans,
                                if compact { 9.5 } else { 10.8 },
                                Color::srgba_u8(136, 124, 108, 150),
                                Justify::Left,
                            );
                        });
                    }
                }
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(if compact { 36.0 } else { 42.0 }),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(8.0),
                flex_shrink: 0.0,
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
                    truncate_chars(&kept.join(", "), if compact { 44 } else { 70 })
                };
                label(
                    foot,
                    &format!("Kept: {}", kept_txt),
                    &f.heading_bold,
                    if compact { 9.8 } else { 11.4 },
                    MUTED,
                );
                small_close_button(foot, f, Action::CloseOverlay, "BACK", if compact { 98.0 } else { 126.0 });
            });
        });
    });
}

// ---------------------------------------------------------------------------
// AWAY-FROM-HAND CARD PICKERS (duel wager, theft, gift)
// ---------------------------------------------------------------------------
fn picker_card_width(n: usize, modal_w: f32, modal_h: f32) -> f32 {
    let n = n.max(1);
    let max_by_w = ((modal_w - 64.0 - (n.saturating_sub(1)) as f32 * 8.0) / n as f32).clamp(64.0, 140.0);
    let avail_h = (modal_h - 190.0).max(110.0);
    let max_by_h = ((avail_h - 46.0) / 1.43 + 14.0).clamp(64.0, 140.0);
    max_by_w.min(max_by_h)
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
    row.spawn((
        Button,
        Hovered::default(),
        ActionButton(action),
        CardTooltip { card },
        BackgroundColor(look.bg),
        BorderColor::all(look.border),
        look.hover_style(),
        Node {
            width: Val::Px(w),
            height: Val::Px(h),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(4.0),
            padding: UiRect::px(7.0, 7.0, 6.0, 5.0),
            border: UiRect::all(Val::Px(look.border_w)),
            border_radius: BorderRadius::all(Val::Px(look.radius)),
            flex_shrink: 0.0,
            overflow: Overflow::clip(),
            ..default()
        },
    ))
    .with_children(|b| {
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
            Pickable::IGNORE,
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
    });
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
    layout: &LayoutMetrics,
    opponent: usize,
    human_is_caster: bool,
) {
    let compact = layout.is_compact();
    let game = ui.view();
    let hand = &game.players[HUMAN].hand;
    let oname = game.players[opponent].name.clone();
    let (kicker, title) = if human_is_caster {
        ("DUEL OF HIDDEN WAGERS", format!("YOU CHALLENGED {}", oname.to_uppercase()))
    } else {
        ("DUEL OF HIDDEN WAGERS", format!("{} CHALLENGES YOU", oname.to_uppercase()))
    };
    let n = hand.len();
    let (modal_w, modal_h) = layout.modal_size(1160.0, 680.0);
    let w = picker_card_width(n, modal_w, modal_h);
    spawn_backdrop(board, 212, |b| {
        b.spawn(modal_node(layout, modal_w, modal_h)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|h| {
                label(h, kicker, &f.heading_bold, if compact { 9.8 } else { 12.5 }, GOLD);
                label(h, &title, &f.title, if compact { 24.0 } else { 36.0 }, GOLD_BRIGHT);
                label_wrap(
                    h,
                    &format!(
                        "{} sealed a wager face down. Higher strength wins; loser discards and takes 2 damage.",
                        oname
                    ),
                    &f.body,
                    if compact { 12.6 } else { 16.5 },
                    Color::srgba_u8(228, 214, 188, 242),
                    Justify::Center,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(8.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|row| {
                for (idx, card) in hand.iter().copied().enumerate() {
                    let cap = wager_caption(card);
                    spawn_pick_card(row, f, art, Action::ChooseWager(idx), card, w, CYAN, &cap);
                }
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(if compact { 26.0 } else { 32.0 }),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|foot| {
                label(
                    foot,
                    "A = 1 · J = 11 · Q = 12 · K = 13 · Joker = 14 · Cursed Queen = 15",
                    &f.heading_bold,
                    if compact { 9.8 } else { 11.8 },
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
    layout: &LayoutMetrics,
    target: usize,
    cards: &[Card],
    replacement: bool,
) {
    let compact = layout.is_compact();
    let game = ui.view();
    let tname = game.players[target].name.clone();
    let n = cards.len();
    let (modal_w, modal_h) = layout.modal_size(1160.0, 680.0);
    let w = picker_card_width(n, modal_w, modal_h);
    let (kicker, title, subtitle) = if replacement {
        (
            "KING'S RANSOM · OPEN THEFT",
            format!("TAKE FROM {}'S HAND", tname.to_uppercase()),
            "Choose one card to take; its owner draws a replacement from the deck.",
        )
    } else {
        (
            "ROGUE'S HEIST · PIP-SUM THEFT",
            format!("STEAL FROM {}'S HAND", tname.to_uppercase()),
            "Choose one card to take into your hand — the rest stay with them.",
        )
    };
    spawn_backdrop(board, 212, |b| {
        b.spawn(modal_node(layout, modal_w, modal_h)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|h| {
                label(h, kicker, &f.heading_bold, if compact { 9.8 } else { 12.5 }, GOLD);
                label(h, &title, &f.title, if compact { 24.0 } else { 36.0 }, GOLD_BRIGHT);
                label_wrap(h, subtitle, &f.body, if compact { 12.6 } else { 16.5 }, Color::srgba_u8(228, 214, 188, 242), Justify::Center);
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(8.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|row| {
                for (idx, card) in cards.iter().copied().enumerate() {
                    let cap = if card.is_cursed_queen() {
                        "CURSED QUEEN".to_string()
                    } else if replacement {
                        format!("{} · {}", truncate_chars(&card.name(), 11).to_uppercase(), card.strength())
                    } else {
                        truncate_chars(&card.name(), 15).to_uppercase()
                    };
                    spawn_pick_card(row, f, art, Action::ChooseSteal(idx), card, w, CYAN, &cap);
                }
            });
        });
    });
}

fn spawn_command_modal(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    layout: &LayoutMetrics,
    caster: usize,
    highest: Card,
    damage: i32,
) {
    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    let game = ui.view();
    let cname = game.players[caster].name.clone();
    let hname = card_title(highest);
    let card_w = if compact { 112.0 } else { 164.0 };
    let card_h = card_w * 1.4;
    spawn_backdrop(board, 214, |b| {
        b.spawn(modal_node(layout, 920.0, 660.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|h| {
                label(h, "QUEEN OF CLUBS · AN EDICT", &f.heading_bold, if compact { 9.8 } else { 12.5 }, GOLD);
                label(h, "QUEEN'S COMMAND", &f.title, if compact || portrait { 24.0 } else { 36.0 }, GOLD_BRIGHT);
                label_wrap(
                    h,
                    &format!("{} commands you: yield your highest card or take {} fire damage.", cname, damage),
                    &f.body,
                    if compact { 12.6 } else { 16.5 },
                    Color::srgba_u8(228, 214, 188, 242),
                    Justify::Center,
                );
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: if portrait { FlexDirection::Column } else { FlexDirection::Row },
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(if compact { 18.0 } else { 24.0 }),
                row_gap: Val::Px(12.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|row| {
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(4.0),
                    flex_shrink: 0.0,
                    ..default()
                })
                .with_children(|col| {
                    col.spawn((
                        Node {
                            width: Val::Px(card_w),
                            height: Val::Px(card_h),
                            border: UiRect::all(Val::Px(2.2)),
                            overflow: Overflow::clip(),
                            border_radius: BorderRadius::all(Val::Px(10.0)),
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
                        Hovered::default(),
                        CardTooltip { card: highest },
                    ));
                    label(col, "HIGHEST CARD", &f.heading_bold, if compact { 9.5 } else { 11.4 }, CYAN);
                    label(
                        col,
                        &hname,
                        &f.heading_black,
                        if compact { 12.2 } else { 15.0 },
                        if highest.is_cursed_queen() { Color::srgb_u8(255, 150, 180) } else { CYAN },
                    );
                });

                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    row_gap: Val::Px(if compact { 7.0 } else { 10.0 }),
                    flex_grow: if portrait { 0.0 } else { 1.0 },
                    width: if portrait { Val::Percent(100.0) } else { Val::Auto },
                    max_width: Val::Px(390.0),
                    min_width: Val::Px(0.0),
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
                        Node { width: Val::Percent(100.0), height: Val::Px(if compact { 46.0 } else { 56.0 }), ..default() },
                        if discard_cursed { "YIELD CURSED QUEEN · OUT" } else { "YIELD · DISCARD HIGHEST" },
                        &f.heading_black,
                        if compact { 12.2 } else { 14.0 },
                    );
                    label_wrap(
                        col,
                        if discard_cursed {
                            "Discarding Cursed Queen eliminates you."
                        } else {
                            "No damage; you discard the card shown."
                        },
                        &f.sans_bold,
                        if compact { 10.0 } else { 11.8 },
                        if discard_cursed { Color::srgb_u8(255, 156, 156) } else { MUTED },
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
                        Node { width: Val::Percent(100.0), height: Val::Px(if compact { 46.0 } else { 56.0 }), ..default() },
                        &format!("REFUSE · TAKE {} DAMAGE", damage),
                        &f.heading_black,
                        if compact { 12.6 } else { 14.6 },
                    );
                    let mut tip = "No card discarded. Ward, Fire Shield & Hex apply.".to_string();
                    if game.players[HUMAN].fire_shield {
                        tip = format!("Fire Shield will reflect the {} damage back on {}!", damage, cname);
                    } else if game.hex_target() == Some(HUMAN) {
                        tip = format!("Hexed: the {} damage becomes {}!", damage, damage + HEX_BONUS);
                    }
                    label_wrap(col, &tip, &f.sans_bold, if compact { 10.0 } else { 11.8 }, MUTED, Justify::Left);
                });
            });
        });
    });
}

fn spawn_king_gift_modal(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    layout: &LayoutMetrics,
    opponent: usize,
    human_is_caster: bool,
) {
    let compact = layout.is_compact();
    let game = ui.view();
    let hand = &game.players[HUMAN].hand;
    let oname = game.players[opponent].name.clone();
    let n = hand.len();
    let (modal_w, modal_h) = layout.modal_size(1160.0, 680.0);
    let w = picker_card_width(n, modal_w, modal_h);
    let sub = if human_is_caster {
        format!(
            "You drew a card. Choose one card to give {}. You receive theirs in return, and your turn continues.",
            oname
        )
    } else {
        format!(
            "{} drew a card and sealed a King's Gift. Choose a card to give in return.",
            oname
        )
    };
    spawn_backdrop(board, 212, |b| {
        b.spawn(modal_node(layout, modal_w, modal_h)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|h| {
                label(h, "KING'S GIFT · HIDDEN SWAP", &f.heading_bold, if compact { 9.8 } else { 12.5 }, GOLD);
                label(h, "CHOOSE A CARD TO GIVE", &f.title, if compact { 24.0 } else { 36.0 }, GOLD_BRIGHT);
                label_wrap(h, &sub, &f.body, if compact { 12.6 } else { 16.5 }, Color::srgba_u8(228, 214, 188, 242), Justify::Center);
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(8.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|row| {
                for (idx, card) in hand.iter().copied().enumerate() {
                    let cap = if card.is_cursed_queen() {
                        "CURSED QUEEN".to_string()
                    } else if card.is_joker() {
                        "JOKER · 14".to_string()
                    } else {
                        format!("{} · {}", truncate_chars(&card.name(), 12).to_uppercase(), card.strength())
                    };
                    spawn_pick_card(row, f, art, Action::ChooseGift(idx), card, w, CYAN, &cap);
                }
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
    layout: &LayoutMetrics,
    _source: &PlaySource,
    target: usize,
) {
    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    let game = ui.view();
    let name = game.players[target].name.clone();
    let known = game.human_notes.get(&target).cloned().unwrap_or_default();
    let hand_len = game.players[target].hand.len();
    let shown_known = known.len().min(hand_len);

    spawn_backdrop(board, 200, |b| {
        b.spawn(modal_node(layout, 1040.0, 680.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|h| {
                label(h, "JACK OF SPADES · NAME A RANK", &f.heading_bold, if compact { 9.8 } else { 12.5 }, GOLD);
                label(h, &format!("JACK'S GUESS · {}", name.to_uppercase()), &f.title, if compact || portrait { 24.0 } else { 34.0 }, GOLD_BRIGHT);
                if !compact {
                    label_wrap(
                        h,
                        &format!("Hit: {} discards it + 2 damage. Miss: nothing happens.", name),
                        &f.body,
                        15.2,
                        Color::srgba_u8(228, 214, 188, 242),
                        Justify::Center,
                    );
                }
            });

            let known_w = if compact { 44.0 } else { 72.0 };
            let known_h = known_w * 1.4;
            m.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(if compact { 4.0 } else { 6.0 }),
                    padding: UiRect::px(12.0, 12.0, if compact { 5.0 } else { 7.0 }, if compact { 5.0 } else { 8.0 }),
                    border: UiRect::all(Val::Px(1.6)),
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(15, 43, 60, 235)),
                BorderColor::all(Color::srgba_u8(116, 208, 238, 195)),
                ZIndex(5),
            ))
            .with_children(|panel| {
                label(panel, &format!("KNOWN IN {}'S HAND · {}/{} SEEN", name.to_uppercase(), shown_known, hand_len), &f.heading_bold, if compact { 10.0 } else { 12.2 }, CYAN);
                if shown_known > 0 {
                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            flex_wrap: FlexWrap::Wrap,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            column_gap: Val::Px(8.0),
                            row_gap: Val::Px(6.0),
                            ..default()
                        })
                        .with_children(|cards_row| {
                            for card in known.iter().take(shown_known) {
                                let cursed = card.is_cursed_queen();
                                cards_row.spawn((
                                    Node {
                                        width: Val::Px(known_w),
                                        height: Val::Px(known_h),
                                        flex_shrink: 0.0,
                                        border: UiRect::all(Val::Px(2.0)),
                                        overflow: Overflow::clip(),
                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                        ..default()
                                    },
                                    BorderColor::all(if cursed { Color::srgb_u8(255, 150, 180) } else { CYAN }),
                                    BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
                                    ImageNode { image: art.cards[card.id as usize].clone(), image_mode: NodeImageMode::Stretch, ..default() },
                                    Hovered::default(),
                                    CardTooltip { card: *card },
                                    HoverZoom { amount: 0.0, zoom: 2.2, lift: 2.0, hover_z: 50, rest_z: 1 },
                                    UiTransform::IDENTITY,
                                    ZIndex(1),
                                ));
                            }
                        });
                } else {
                    label(panel, "No known cards yet.", &f.body_italic, if compact { 12.0 } else { 14.5 }, Color::srgba_u8(196, 222, 232, 228));
                }
            });

            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                align_content: AlignContent::Center,
                column_gap: Val::Px(if compact { 6.0 } else { 9.0 }),
                row_gap: Val::Px(if compact { 6.0 } else { 9.0 }),
                padding: UiRect::px(4.0, 4.0, 2.0, 2.0),
                overflow: Overflow::clip(),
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
                            width: Val::Px(if compact {
                                if is_cursed { 150.0 } else { 112.0 }
                            } else if is_cursed {
                                178.0
                            } else {
                                146.0
                            }),
                            height: Val::Px(if compact { 44.0 } else { 52.0 }),
                            ..default()
                        },
                        guess.label().to_uppercase(),
                        &f.heading_black,
                        if compact { 12.2 } else { 15.0 },
                    );
                }
            });

            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(if compact { 36.0 } else { 42.0 }),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexEnd,
                column_gap: Val::Px(8.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|foot| {
                small_close_button(foot, f, Action::CancelGuess, "CANCEL", if compact { 108.0 } else { 136.0 });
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
    layout: &LayoutMetrics,
    title: &str,
    subtitle: &str,
    cards: &[Card],
    footer: &str,
) {
    let compact = layout.is_compact();
    let (modal_w, modal_h) = layout.modal_size(940.0, 680.0);
    let card_w = picker_card_width(cards.len(), modal_w, modal_h).min(148.0);
    let card_h = card_w * 1.4;
    spawn_backdrop(board, 205, |b| {
        b.spawn(modal_node(layout, modal_w, modal_h)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|h| {
                label(h, "A SECRET REVEALED · ONLY YOU SEE THIS", &f.heading_bold, if compact { 9.8 } else { 12.0 }, GOLD);
                label(h, title, &f.title, if compact { 24.0 } else { 34.0 }, GOLD_BRIGHT);
                label_wrap(h, subtitle, &f.body_italic, if compact { 13.0 } else { 17.5 }, BONE, Justify::Center);
            });
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(if compact { 8.0 } else { 12.0 }),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|mid| {
                mid.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    align_items: AlignItems::FlexStart,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(8.0),
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|row| {
                    for card in cards {
                        row.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(3.0),
                            width: Val::Px(card_w),
                            ..default()
                        })
                        .with_children(|col| {
                            col.spawn((
                                Node {
                                    width: Val::Px(card_w),
                                    height: Val::Px(card_h),
                                    border: UiRect::all(Val::Px(2.2)),
                                    overflow: Overflow::clip(),
                                    border_radius: BorderRadius::all(Val::Px(10.0)),
                                    ..default()
                                },
                                BorderColor::all(if card.is_cursed_queen() { Color::srgb_u8(255, 150, 180) } else { CYAN }),
                                BackgroundColor(Color::srgba_u8(5, 8, 14, 255)),
                                ImageNode { image: art.cards[card.id as usize].clone(), image_mode: NodeImageMode::Stretch, ..default() },
                                Hovered::default(),
                                CardTooltip { card: *card },
                            ));
                            let caption = if let Some(court) = card.court() {
                                court.name().to_string()
                            } else {
                                truncate_chars(&card.name(), 16)
                            };
                            label_wrap(
                                col,
                                &caption,
                                &f.sans_bold,
                                if card_w >= 110.0 { 11.4 } else { 9.2 },
                                if card.is_cursed_queen() { Color::srgb_u8(255, 150, 180) } else { BONE },
                                Justify::Center,
                            );
                        });
                    }
                });
                label_wrap(mid, footer, &f.body, if compact { 12.2 } else { 15.2 }, Color::srgba_u8(202, 186, 160, 232), Justify::Center);
            });
            m.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, flex_shrink: 0.0, ..default() })
                .with_children(|r| {
                    text_button(
                        r,
                        Action::AckReveal,
                        &ButtonLook { radius: 10.0, ..ButtonLook::primary() },
                        Node { width: Val::Px(if compact { 210.0 } else { 260.0 }), height: Val::Px(if compact { 40.0 } else { 46.0 }), ..default() },
                        "CONTINUE",
                        &f.heading_black,
                        if compact { 14.5 } else { 16.5 },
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

fn spawn_round_history(row: &mut ChildSpawnerCommands, f: &Fonts, ms: &MatchState, compact: bool) {
    row.spawn(Node {
        width: Val::Percent(100.0),
        height: Val::Px(if compact { 44.0 } else { 54.0 }),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Stretch,
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(if compact { 6.0 } else { 8.0 }),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|strip| {
        for idx in 0..MAX_ROUNDS as usize {
            let round = (idx + 1) as u32;
            let (who, bg, border, fg) = match ms.history.get(idx) {
                Some(rec) if rec.winners.is_empty() => (
                    "None".to_string(),
                    Color::srgba_u8(70, 62, 56, 60),
                    Color::srgba_u8(120, 106, 92, 130),
                    MUTED,
                ),
                Some(rec) => {
                    let names: Vec<&str> = rec.winners.iter().map(|&p| short_name(p)).collect();
                    if rec.winners.contains(&HUMAN) {
                        (names.join(" + "), Color::srgba_u8(146, 102, 38, 62), Color::srgba_u8(190, 148, 76, 190), Color::srgb_u8(250, 224, 164))
                    } else {
                        (names.join(" + "), Color::srgba_u8(92, 28, 32, 62), Color::srgba_u8(150, 56, 50, 170), Color::srgb_u8(246, 172, 154))
                    }
                }
                None if ms.decided => ("—".to_string(), Color::srgba_u8(42, 36, 30, 20), Color::srgba_u8(110, 96, 78, 70), MUTED_DIM),
                None => ("Soon".to_string(), Color::srgba_u8(42, 36, 30, 30), Color::srgba_u8(110, 96, 78, 90), MUTED_DIM),
            };
            strip
                .spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: Val::Px(0.0),
                        min_width: Val::Px(0.0),
                        height: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(1.0),
                        border: UiRect::all(Val::Px(1.2)),
                        border_radius: BorderRadius::all(Val::Px(9.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(bg),
                    BorderColor::all(border),
                ))
                .with_children(|pill| {
                    label(pill, format!("R{round}"), &f.heading_bold, if compact { 8.8 } else { 10.0 }, MUTED);
                    label_wrap(pill, who, &f.heading_bold, if compact { 10.2 } else { 12.2 }, fg, Justify::Center);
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
fn spawn_round_summary(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    layout: &LayoutMetrics,
) {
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

    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    spawn_backdrop(board, 210, |b| {
        b.spawn(modal_node(layout, 1180.0, 760.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(1.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|h| {
                label(
                    h,
                    format!("BEST OF FIVE · ROUND {}/{} · {}", round, MAX_ROUNDS, round_result_label(Some(reason))),
                    &f.heading_bold,
                    if compact { 9.8 } else { 12.2 },
                    GOLD,
                );
                label(h, headline, &f.title_black, if compact || portrait { 30.0 } else { 46.0 }, headline_col);
                label_wrap(h, &sub, &f.body_semibold, if compact { 12.6 } else { 17.0 }, Color::srgba_u8(226, 212, 186, 242), Justify::Center);
            });

            spawn_round_history(m, f, ms, compact);

            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: if portrait { FlexWrap::Wrap } else { FlexWrap::NoWrap },
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(if compact { 8.0 } else { 12.0 }),
                row_gap: Val::Px(8.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|row| {
                for pid in 0..4 {
                    let p = &game.players[pid];
                    let wins = ms.round_wins[pid];
                    let took_round = winners.contains(&pid);
                    let border = if took_round { GOLD_BRIGHT } else if pid == HUMAN { CYAN_DIM } else { Color::srgba_u8(132, 102, 58, 165) };
                    let bw = if took_round { 2.8 } else { 1.8 };
                    row.spawn((
                        Node {
                            flex_grow: if portrait { 0.0 } else { 1.0 },
                            flex_basis: if portrait { Val::Percent(47.0) } else { Val::Px(0.0) },
                            min_width: Val::Px(0.0),
                            height: Val::Px(if compact { 218.0 } else if portrait { 210.0 } else { 330.0 }),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceEvenly,
                            row_gap: Val::Px(if compact { 2.0 } else { 3.0 }),
                            padding: UiRect::px(8.0, 8.0, if compact { 6.0 } else { 10.0 }, if compact { 6.0 } else { 8.0 }),
                            border: UiRect::all(Val::Px(bw)),
                            border_radius: BorderRadius::all(Val::Px(14.0)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(if took_round { Color::srgba_u8(23, 31, 43, 250) } else { Color::srgba_u8(8, 13, 23, 246) }),
                        BorderColor::all(border),
                    ))
                    .with_children(|card| {
                        card.spawn((
                            ImageNode {
                                image: art.portraits[pid].clone(),
                                color: if p.alive { Color::WHITE } else { Color::srgba(0.42, 0.43, 0.5, 0.9) },
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                            Node {
                                width: Val::Px(if compact || portrait { 52.0 } else { 78.0 }),
                                height: Val::Px(if compact || portrait { 52.0 } else { 78.0 }),
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ));
                        label(card, if pid == HUMAN { "YOU".to_string() } else { p.name.to_uppercase() }, &f.heading_black, if compact || portrait { 16.0 } else { 21.0 }, if took_round { GOLD_BRIGHT } else { BONE });
                        if !compact && !portrait {
                            label(card, &p.title, &f.body_italic, 14.0, MUTED);
                        }
                        let (status_txt, s_bg, s_fg) = if took_round {
                            (format!("TAKES R{round}"), Color::srgb_u8(224, 182, 98), Color::srgb_u8(32, 20, 9))
                        } else if winners.is_empty() {
                            ("NO WINNER".to_string(), Color::srgba_u8(68, 62, 58, 235), Color::srgb_u8(218, 206, 188))
                        } else {
                            ("OUT".to_string(), Color::srgba_u8(60, 48, 46, 235), Color::srgb_u8(200, 184, 164))
                        };
                        card.spawn((
                            Node { padding: UiRect::px(9.0, 9.0, 2.0, 2.0), border_radius: BorderRadius::all(Val::Px(9.0)), ..default() },
                            BackgroundColor(s_bg),
                        ))
                        .with_children(|chip| {
                            label(chip, status_txt, &f.heading_black, if compact { 9.8 } else { 11.4 }, s_fg);
                        });
                        spawn_round_pips(card, wins);
                        card.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::FlexEnd, column_gap: Val::Px(5.0), ..default() })
                            .with_children(|score| {
                                label(score, format!("{wins}"), &f.title_black, if compact || portrait { 26.0 } else { 40.0 }, GOLD_BRIGHT);
                                label(score, format!("/ {ROUNDS_TO_WIN} WINS"), &f.heading_bold, if compact || portrait { 9.6 } else { 11.2 }, MUTED);
                            });
                        if !compact && !portrait {
                            let needed = ms.wins_needed(pid);
                            let note = if wins >= ROUNDS_TO_WIN {
                                "Match winner".to_string()
                            } else if needed == 1 {
                                "1 more win takes it.".to_string()
                            } else {
                                format!("Needs {needed} more wins.")
                            };
                            label_wrap(card, note, &f.body_semibold, 14.2, if took_round { Color::srgba_u8(240, 222, 178, 240) } else { Color::srgba_u8(176, 162, 140, 220) }, Justify::Center);
                        }
                    });
                }
            });

            let foot_btn_h = if compact { 38.0 } else { 48.0 };
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(foot_btn_h + 4.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(if compact { 10.0 } else { 14.0 }),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|r| {
                text_button(r, Action::NextRound, &ButtonLook { radius: 10.0, ..ButtonLook::primary() }, Node { width: Val::Px(if compact { 230.0 } else { 310.0 }), height: Val::Px(foot_btn_h), ..default() }, if compact { "NEXT ROUND" } else { "NEXT ROUND  ·  FRESH DEAL" }, &f.heading_black, if compact { 14.0 } else { 17.5 });
                text_button(r, Action::OpenRules { from: RulesFrom::End }, &ButtonLook { radius: 10.0, ..ButtonLook::secondary() }, Node { width: Val::Px(if compact { 112.0 } else { 146.0 }), height: Val::Px(foot_btn_h), ..default() }, "RULES", &f.heading_bold, if compact { 13.0 } else { 15.5 });
                text_button(r, Action::MainMenu, &ButtonLook { radius: 10.0, ..ButtonLook::secondary() }, Node { width: Val::Px(if compact { 142.0 } else { 190.0 }), height: Val::Px(foot_btn_h), ..default() }, "MAIN MENU", &f.heading_bold, if compact { 13.0 } else { 15.5 });
            });
        });
    });
}

fn spawn_match_summary(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    layout: &LayoutMetrics,
) {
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

    let compact = layout.is_compact();
    let portrait = layout.is_portrait();
    spawn_backdrop(board, 218, |b| {
        b.spawn(modal_node(layout, 1220.0, 780.0)).with_children(|m| {
            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(1.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|h| {
                label(
                    h,
                    format!("BEST OF FIVE · MATCH COMPLETE · {} ROUNDS", ms.history.len()),
                    &f.heading_bold,
                    if compact { 9.8 } else { 12.2 },
                    GOLD,
                );
                label(h, headline, &f.title_black, if compact || portrait { 30.0 } else { 48.0 }, headline_col);
                label_wrap(h, &sub, &f.body_semibold, if compact { 12.6 } else { 17.5 }, Color::srgba_u8(226, 212, 186, 242), Justify::Center);
            });

            spawn_round_history(m, f, ms, compact);

            m.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: if portrait { FlexWrap::Wrap } else { FlexWrap::NoWrap },
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(if compact { 8.0 } else { 14.0 }),
                row_gap: Val::Px(8.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|row| {
                for pid in 0..4 {
                    let p = &game.players[pid];
                    let wins = ms.round_wins[pid];
                    let is_winner = winners.contains(&pid);
                    let border = if is_winner { GOLD_BRIGHT } else if pid == HUMAN { CYAN_DIM } else { Color::srgba_u8(132, 102, 58, 165) };
                    let bw = if is_winner { 2.8 } else { 1.8 };
                    row.spawn((
                        Node {
                            flex_grow: if portrait { 0.0 } else { 1.0 },
                            flex_basis: if portrait { Val::Percent(47.0) } else { Val::Px(0.0) },
                            min_width: Val::Px(0.0),
                            height: Val::Px(if compact { 218.0 } else if portrait { 210.0 } else { 360.0 }),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceEvenly,
                            row_gap: Val::Px(if compact { 2.0 } else { 4.0 }),
                            padding: UiRect::px(8.0, 8.0, if compact { 6.0 } else { 10.0 }, if compact { 6.0 } else { 8.0 }),
                            border: UiRect::all(Val::Px(bw)),
                            border_radius: BorderRadius::all(Val::Px(14.0)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(if is_winner { Color::srgba_u8(23, 31, 43, 250) } else { Color::srgba_u8(8, 13, 23, 246) }),
                        BorderColor::all(border),
                    ))
                    .with_children(|card| {
                        card.spawn((
                            ImageNode {
                                image: art.portraits[pid].clone(),
                                color: if is_winner { Color::WHITE } else { Color::srgba(0.56, 0.56, 0.62, 0.95) },
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                            Node {
                                width: Val::Px(if compact || portrait { 52.0 } else { 88.0 }),
                                height: Val::Px(if compact || portrait { 52.0 } else { 88.0 }),
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ));
                        label(card, if pid == HUMAN { "YOU".to_string() } else { p.name.to_uppercase() }, &f.heading_black, if compact || portrait { 16.0 } else { 22.0 }, if is_winner { GOLD_BRIGHT } else { BONE });
                        if !compact && !portrait {
                            label(card, &p.title, &f.body_italic, 14.5, MUTED);
                        }
                        let (status_txt, s_bg, s_fg) = if is_winner {
                            (if winners.len() > 1 { "CO-WINNER" } else { "CHAMPION" }, Color::srgb_u8(224, 182, 98), Color::srgb_u8(32, 20, 9))
                        } else if wins > 0 {
                            ("RUNNER-UP", Color::srgba_u8(72, 62, 58, 235), Color::srgb_u8(224, 212, 194))
                        } else {
                            ("NO WINS", Color::srgba_u8(56, 46, 44, 235), Color::srgb_u8(196, 180, 160))
                        };
                        card.spawn((
                            Node { padding: UiRect::px(9.0, 9.0, 2.0, 2.0), border_radius: BorderRadius::all(Val::Px(9.0)), ..default() },
                            BackgroundColor(s_bg),
                        ))
                        .with_children(|chip| {
                            label(chip, status_txt, &f.heading_black, if compact { 9.8 } else { 11.4 }, s_fg);
                        });
                        spawn_round_pips(card, wins);
                        card.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::FlexEnd, column_gap: Val::Px(5.0), ..default() })
                            .with_children(|score| {
                                label(score, format!("{wins}"), &f.title_black, if compact || portrait { 26.0 } else { 42.0 }, GOLD_BRIGHT);
                                label(score, format!("/ {ROUNDS_TO_WIN} WINS"), &f.heading_bold, if compact || portrait { 9.6 } else { 11.2 }, MUTED);
                            });
                        if !compact && !portrait {
                            let won_rounds: Vec<String> = ms.history.iter().filter(|r| r.winners.contains(&pid)).map(|r| format!("R{}", r.round)).collect();
                            let rounds_note = if won_rounds.is_empty() { "No rounds won.".to_string() } else { format!("Won: {}", won_rounds.join(", ")) };
                            label_wrap(card, rounds_note, &f.body_semibold, 15.0, if is_winner { Color::srgba_u8(240, 222, 178, 240) } else { Color::srgba_u8(186, 172, 148, 225) }, Justify::Center);
                        }
                    });
                }
            });

            let foot_btn_h = if compact { 38.0 } else { 48.0 };
            m.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(foot_btn_h + 4.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(if compact { 10.0 } else { 14.0 }),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|r| {
                text_button(r, Action::StartGame, &ButtonLook { radius: 10.0, ..ButtonLook::primary() }, Node { width: Val::Px(if compact { 200.0 } else { 286.0 }), height: Val::Px(foot_btn_h), ..default() }, "NEW MATCH", &f.heading_black, if compact { 14.0 } else { 17.5 });
                text_button(r, Action::OpenRules { from: RulesFrom::End }, &ButtonLook { radius: 10.0, ..ButtonLook::secondary() }, Node { width: Val::Px(if compact { 112.0 } else { 146.0 }), height: Val::Px(foot_btn_h), ..default() }, "RULES", &f.heading_bold, if compact { 13.0 } else { 15.5 });
                text_button(r, Action::MainMenu, &ButtonLook { radius: 10.0, ..ButtonLook::secondary() }, Node { width: Val::Px(if compact { 142.0 } else { 190.0 }), height: Val::Px(foot_btn_h), ..default() }, "MAIN MENU", &f.heading_bold, if compact { 13.0 } else { 15.5 });
            });
        });
    });
}

fn spawn_end_modal(
    board: &mut ChildSpawnerCommands,
    f: &Fonts,
    art: &Art,
    ui: &UiState,
    layout: &LayoutMetrics,
) {
    if ui.match_state.decided {
        spawn_match_summary(board, f, art, ui, layout);
    } else {
        spawn_round_summary(board, f, art, ui, layout);
    }
}
