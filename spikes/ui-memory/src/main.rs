//! Spike R6: RSS of an iced layer-shell window rendered in software.
use iced::widget::{column, container, row, scrollable, text};
use iced::{Color, Element, Length, Task};
use iced_layershell::application;
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_layershell::settings::{LayerShellSettings, Settings, StartMode};
use iced_layershell::to_layer_message;

#[derive(Default)]
struct State;

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {}

fn namespace() -> String {
    "rust-poe-trade-spike".into()
}

fn update(_: &mut State, _: Message) -> Task<Message> {
    Task::none()
}

fn view(_: &State) -> Element<'_, Message> {
    let rows = (1..=20).map(|i| {
        row![
            text(format!("{}.0 chaos", i * 3)).width(Length::FillPortion(2)),
            text(format!("{i} hours ago")).width(Length::FillPortion(2)),
            text(format!("ilvl {}", 60 + i)).width(Length::FillPortion(1)),
        ]
        .spacing(8)
        .into()
    });
    container(scrollable(
        column![text("Headhunter — Leather Belt").size(20)]
            .extend(rows)
            .spacing(6)
            .padding(16),
    ))
    .style(|_| container::background(Color::from_rgb8(0x1f, 0x29, 0x37)))
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn main() -> Result<(), iced_layershell::Error> {
    application(|| State, namespace, update, view)
        .settings(Settings {
            layer_settings: LayerShellSettings {
                size: Some((460, 0)),
                anchor: Anchor::Top | Anchor::Bottom | Anchor::Right,
                layer: Layer::Overlay,
                exclusive_zone: -1,
                keyboard_interactivity: KeyboardInteractivity::None,
                // optional screen name (e.g. HDMI-A-1): the real app targets the game's monitor
                start_mode: std::env::args()
                    .nth(1)
                    .map_or(StartMode::Active, StartMode::TargetScreen),
                ..Default::default()
            },
            ..Default::default()
        })
        .run()
}
