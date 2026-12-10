//! User interface, port of the price check components of APT.

pub mod bulk;
pub mod checked_item;
pub mod error;
pub mod filters;
pub mod filters_edit;
pub mod listing;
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
    /// Show the bulk offers in this currency.
    SelectHave(crate::price_check::Have),
}
