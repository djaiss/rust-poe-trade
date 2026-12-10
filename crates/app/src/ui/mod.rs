//! User interface, port of the price check components of APT.

pub mod bulk;
pub mod checked_item;
pub mod error;
pub mod filters;
pub mod filters_edit;
pub mod listing;
pub mod price_trend;
pub mod theme;
pub mod titlebar;
pub mod window;

/// What the user did in the price check window.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// The close button.
    Close,
    /// A click anywhere in the window (makes a quick window interactive).
    ClickInside,
    /// The "Search" button.
    Search,
    /// Open the search on the official trade site.
    OpenTradeSite,
    /// A change of the filters.
    Edit(crate::edit::Edit),
    /// Open a page in the browser (poe.ninja).
    OpenUrl(String),
    /// The divine rate of the title bar.
    ToggleRate,
    /// A click on the title: the league list.
    ToggleLeagues,
    /// A league of the list.
    SelectLeague(String),
    /// Show the bulk offers in this currency.
    SelectHave(crate::price_check::Have),
}

/// A panel opened from the title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// The divine/chaos rate (the popover of `PriceCheckWindow.vue`).
    Rate,
    /// The league list.
    Leagues,
}
