//! Title bar of the price check (`AppTitlebar.vue` in `PriceCheckWindow.vue`): the league,
//! which opens the league list, the divine/chaos rate, and the close button.

use super::Action;
use super::theme::{TEXT, TEXT_MUTED, TITLEBAR_BG, palette};
use iced::widget::{Column, button, column, container, row, text};
use iced::{Element, Length, Padding};
use poe_trade::leagues::League;

fn flat<'a>(
    label: impl Into<String>,
    color: iced::Color,
    on_press: Action,
) -> button::Button<'a, Action> {
    button(text(label.into()).color(color))
        .on_press(on_press)
        .padding(Padding::from([2, 8]))
        .style(|_, status| button::Style {
            background: matches!(status, button::Status::Hovered)
                .then_some(palette::GRAY_700.into()),
            text_color: TEXT,
            ..button::Style::default()
        })
}

/// `stableOrbCost`: the rounded divine price.
#[must_use]
pub fn view<'a>(title: &str, rate: Option<f64>) -> Element<'a, Action> {
    let close = button(text("✕").color(palette::GRAY_400))
        .on_press(Action::Close)
        .padding(Padding::from([2, 10]))
        .style(|_, status| button::Style {
            background: matches!(status, button::Status::Hovered)
                .then_some(palette::RED_600.into()),
            text_color: TEXT,
            ..button::Style::default()
        });
    let mut r =
        row![flat(title.to_owned(), palette::GRAY_400, Action::ToggleLeagues).width(Length::Fill)]
            .align_y(iced::Alignment::Center);
    if let Some(rate) = rate {
        r = r.push(flat(
            format!("⇄ {:.0}", rate.round()),
            palette::GRAY_400,
            Action::ToggleRate,
        ));
    }
    container(r.push(close))
        .padding(Padding::from([0, 0]).left(0))
        .width(Length::Fill)
        .style(|_| container::background(TITLEBAR_BG))
        .into()
}

/// The popover of the rate: one divine, then tenths.
#[must_use]
pub fn rate_panel<'a>(rate: f64) -> Element<'a, Action> {
    let cost = rate.round();
    let mut list = column![text(format!("1 div ⇒ {cost:.0} chaos")).size(16)].spacing(2);
    for i in 1..10 {
        let tenth = f64::from(i) / 10.0;
        list = list.push(
            text(format!("{tenth} div ⇒ {:.0} c", (cost * tenth).round())).color(palette::GRAY_400),
        );
    }
    panel(list.into())
}

/// The trade leagues; the selected one is marked.
#[must_use]
pub fn leagues_panel<'a>(leagues: &[League], selected: Option<&str>) -> Element<'a, Action> {
    let mut list = Column::new().spacing(2);
    if leagues.is_empty() {
        list = list.push(text("Loading the leagues…").color(TEXT_MUTED));
    }
    for league in leagues {
        let current = Some(league.id.as_str()) == selected;
        let mark = if current { "● " } else { "○ " };
        list = list.push(
            flat(
                format!("{mark}{}", league.id),
                if current { TEXT } else { palette::GRAY_400 },
                Action::SelectLeague(league.id.clone()),
            )
            .width(Length::Fill),
        );
    }
    panel(list.into())
}

fn panel(content: Element<'_, Action>) -> Element<'_, Action> {
    container(content)
        .padding(8)
        .width(Length::Fill)
        .style(|_| container::background(palette::GRAY_900))
        .into()
}
