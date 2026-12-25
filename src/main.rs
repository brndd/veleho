mod ai;
#[cfg(debug_assertions)]
mod devshot;
mod game;
mod layout;
mod overlays;
mod presentation;
mod rules;
mod ui;

use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::ui::UiScale;
use bevy::window::WindowResolution;

/// Where the runtime looks for `assets/`.
///
/// During native development `cargo run`/`target/debug/veleho` can be launched
/// from anywhere, so prefer the project's asset directory when it exists.
/// Packaged desktop builds, mobile targets and the web build use the standard
/// relative `assets` folder next to the executable / beside index.html.
fn assets_path() -> String {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
    {
        let dev_path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
        if std::path::Path::new(dev_path).exists() {
            return dev_path.to_string();
        }
    }
    "assets".to_string()
}

fn main() {
    // On wasm the canvas fills its parent; keep the initial backing size small
    // enough that multiplying by a phone's DPR cannot exceed WebGL2's 4096px
    // texture limit before winit's first resize observation.
    #[cfg(target_arch = "wasm32")]
    let initial_resolution = WindowResolution::new(800, 500);
    #[cfg(not(target_arch = "wasm32"))]
    let initial_resolution = WindowResolution::new(1440, 900);

    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb_u8(3, 5, 9)))
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: assets_path(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "VELEHO 3.0".into(),
                        resolution: initial_resolution,
                        resizable: true,
                        // On the web, render into the canvas defined by web/index.html.
                        canvas: Some("#veleho-canvas".into()),
                        fit_canvas_to_parent: true,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(UiScale(1.0))
        .init_resource::<layout::LayoutMetrics>()
        .init_resource::<ui::UiState>()
        .add_observer(ui::on_button_activate)
        .add_systems(Startup, ui::setup)
        .add_systems(
            Update,
            (
                ui::update_ui_scale,
                ui::handle_escape,
                presentation::play_sfx_system,
                ui::ai_timer_system,
                presentation::presentation_system,
                presentation::animate_hp_system,
                presentation::spawn_fx_system,
                presentation::update_toasts_system,
                presentation::update_fx_system,
                presentation::update_fx_fade_system,
                ui::end_screen_gate_system,
                ui::rebuild_ui,
                ui::hover_buttons,
                ui::update_card_tooltip,
                ui::animate_hand_cards,
                ui::animate_hover_zoom,
                presentation::animate_pulse_dots,
                ui::animate_thinking,
            )
                .chain(),
        );
    #[cfg(debug_assertions)]
    app.add_systems(Update, devshot::devshot_system);
    app.run();
}
