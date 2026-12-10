//! Editing the filters of a checked item (`FiltersBlock.vue` and its controls, `OnlineFilter.vue`).
//!
//! As `CheckedItem.vue`: changing a stat or an item filter hides the results until the player
//! searches again; changing a trade filter (online, listed, currency) searches again at once.

use poe_trade::filters::{FilterNumeric, FilterOrGroup, FilterPreset, ItemFilters, StatFilter};
use std::collections::HashMap;

/// Lower or upper bound of a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bound {
    Min,
    Max,
}

/// A stat of the active preset: `index` in `stats`, `member` inside a group (`None`: the stat
/// itself, or the group's own toggle).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StatPath {
    pub index: usize,
    pub member: Option<usize>,
}

/// The item filter buttons of `FiltersBlock.vue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemFilter {
    /// `searchSub`: the base type or name under a relaxed search.
    SearchSub,
    LinkedSockets,
    MapTier,
    AreaLevel,
    SentinelCharge,
    ItemLevel,
    StackSize,
    WhiteSockets,
    GemLevel,
    Quality,
    NotCatalysed,
    Influence(usize),
    Rarity,
    Unidentified,
    Veiled,
    Foil,
    Mirrored,
    Split,
}

impl ItemFilter {
    /// The numeric buttons, in the order of `FiltersBlock.vue`.
    pub const NUMERIC: [(Self, &'static str); 9] = [
        (Self::LinkedSockets, "Links:"),
        (Self::MapTier, "Map Tier:"),
        (Self::AreaLevel, "Area Level:"),
        (Self::SentinelCharge, "Charge:"),
        (Self::ItemLevel, "Item Level:"),
        (Self::StackSize, "Stock:"),
        (Self::WhiteSockets, "White:"),
        (Self::GemLevel, "Level:"),
        (Self::Quality, "Quality:"),
    ];

    /// The numeric filter behind a button.
    #[must_use]
    pub fn numeric(self, filters: &ItemFilters) -> Option<&FilterNumeric> {
        match self {
            Self::LinkedSockets => filters.linked_sockets.as_ref(),
            Self::MapTier => filters.map_tier.as_ref(),
            Self::AreaLevel => filters.area_level.as_ref(),
            Self::SentinelCharge => filters.sentinel_charge.as_ref(),
            Self::ItemLevel => filters.item_level.as_ref(),
            Self::StackSize => filters.stack_size.as_ref(),
            Self::WhiteSockets => filters.white_sockets.as_ref(),
            Self::GemLevel => filters.gem_level.as_ref(),
            Self::Quality => filters.quality.as_ref(),
            _ => None,
        }
    }

    fn numeric_mut(self, filters: &mut ItemFilters) -> Option<&mut FilterNumeric> {
        match self {
            Self::LinkedSockets => filters.linked_sockets.as_mut(),
            Self::MapTier => filters.map_tier.as_mut(),
            Self::AreaLevel => filters.area_level.as_mut(),
            Self::SentinelCharge => filters.sentinel_charge.as_mut(),
            Self::ItemLevel => filters.item_level.as_mut(),
            Self::StackSize => filters.stack_size.as_mut(),
            Self::WhiteSockets => filters.white_sockets.as_mut(),
            Self::GemLevel => filters.gem_level.as_mut(),
            Self::Quality => filters.quality.as_mut(),
            _ => None,
        }
    }

    /// The `disabled` flag of the filter, when the item has it.
    fn disabled_mut(self, filters: &mut ItemFilters) -> Option<&mut bool> {
        if self.numeric(filters).is_some() {
            return self.numeric_mut(filters).map(|n| &mut n.disabled);
        }
        match self {
            Self::SearchSub => {
                let search = match &mut filters.search_relaxed {
                    Some(relaxed) if relaxed.disabled != Some(true) => relaxed,
                    _ => &mut filters.search_exact,
                };
                let sub = search.sub.as_mut()?;
                Some(sub.disabled.get_or_insert(false))
            }
            Self::NotCatalysed => filters.not_catalysed.as_mut().map(|f| &mut f.disabled),
            Self::Influence(i) => filters
                .influences
                .as_mut()
                .and_then(|v| v.get_mut(i))
                .map(|f| &mut f.disabled),
            Self::Rarity => filters.rarity.as_mut().map(|f| &mut f.disabled),
            Self::Unidentified => filters.unidentified.as_mut().map(|f| &mut f.disabled),
            Self::Veiled => filters.veiled.as_mut().map(|f| &mut f.disabled),
            Self::Foil => filters.foil.as_mut().map(|f| &mut f.disabled),
            Self::Mirrored => filters.mirrored.as_mut().map(|f| &mut f.disabled),
            Self::Split => filters.split.as_mut().map(|f| &mut f.disabled),
            _ => None,
        }
    }
}

/// A text field of the filters, for the text being typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputKey {
    Stat(StatPath, Bound),
    Item(ItemFilter, Bound),
}

/// A change made by the player.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// The checkbox of a stat, or of a group.
    ToggleStat(StatPath),
    /// A stat's min or max field.
    StatBound(StatPath, Bound, String),
    /// A choice of `FilterModifierOptions.vue`.
    StatOption(StatPath, f64),
    /// An item filter button.
    ToggleItem(ItemFilter),
    /// A numeric item filter's field.
    ItemBound(ItemFilter, Bound, String),
    /// A preset tab.
    Preset(String),
    /// `OnlineFilter.vue`.
    Offline(bool),
    Listed(Option<String>),
    Currency(Option<String>),
    MerchantOnly(bool),
    OnlineInLeague(bool),
    /// The "hidden" toggle of `FiltersBlock.vue`.
    ShowHidden(bool),
    /// The stats list collapsed.
    CollapseStats(bool),
}

/// What an edit asks of the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Display only.
    None,
    /// The results no longer match: hide them until the player searches.
    Stale,
    /// A trade filter changed: search again now.
    Research,
}

/// The editing state shown with the filters.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditState {
    /// Text typed in a field, kept while it is not a number yet (`-`, empty).
    pub inputs: HashMap<InputKey, String>,
    pub show_hidden: bool,
    pub stats_collapsed: bool,
}

impl EditState {
    /// What a field shows: the text being typed, else the value.
    #[must_use]
    pub fn input(&self, key: InputKey, value: Option<f64>) -> String {
        self.inputs
            .get(&key)
            .cloned()
            .unwrap_or_else(|| value.map(crate::ui::filters::number).unwrap_or_default())
    }
}

fn stat_mut(stats: &mut [FilterOrGroup], path: StatPath) -> Option<&mut StatFilter> {
    match (stats.get_mut(path.index)?, path.member) {
        (FilterOrGroup::Filter(stat), None) => Some(stat),
        (FilterOrGroup::Group(group), None) => Some(&mut group.meta),
        (FilterOrGroup::Group(group), Some(i)) => group.stats.get_mut(i),
        (FilterOrGroup::Filter(_), Some(_)) => None,
    }
}

/// `v-model.number`: a number, nothing for an empty field, or `Err` while typing.
fn parse(text: &str) -> Result<Option<f64>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(Some)
        .ok_or(())
}

/// `handleOptionClick`: the current option toggles the stat, another selects it.
fn select_option(stats: &mut [FilterOrGroup], path: StatPath, value: f64) -> Outcome {
    let Some(stat) = stat_mut(stats, path) else {
        return Outcome::None;
    };
    let Some(option) = stat.option.as_mut() else {
        return Outcome::None;
    };
    #[allow(clippy::float_cmp, reason = "options are small integers")]
    if option.value == value {
        stat.disabled = !stat.disabled;
    } else {
        option.value = value;
        stat.disabled = false;
    }
    Outcome::Stale
}

/// Applies an edit to the active preset; `presets` and `active` are those of the checked item.
pub fn apply(
    presets: &mut [FilterPreset],
    active: &mut String,
    state: &mut EditState,
    edit: Edit,
) -> Outcome {
    if let Edit::Preset(id) = edit {
        if *active == id || !presets.iter().any(|p| p.id == id) {
            return Outcome::None;
        }
        *active = id;
        state.inputs.clear();
        return Outcome::Stale;
    }
    let Some(preset) = presets.iter_mut().find(|p| p.id == *active) else {
        return Outcome::None;
    };
    let filters = &mut preset.filters;
    match edit {
        Edit::Preset(_) => Outcome::None,
        Edit::ToggleStat(path) => match stat_mut(&mut preset.stats, path) {
            Some(stat) => {
                stat.disabled = !stat.disabled;
                Outcome::Stale
            }
            None => Outcome::None,
        },
        Edit::StatBound(path, bound, text) => {
            let Some(stat) = stat_mut(&mut preset.stats, path) else {
                return Outcome::None;
            };
            let Some(roll) = stat.roll.as_mut() else {
                return Outcome::None;
            };
            state
                .inputs
                .insert(InputKey::Stat(path, bound), text.clone());
            let Ok(value) = parse(&text) else {
                return Outcome::None;
            };
            match bound {
                Bound::Min => roll.min = value,
                Bound::Max => roll.max = value,
            }
            // `inputFocus`: typing in a field enables its stat
            stat.disabled = false;
            Outcome::Stale
        }
        Edit::StatOption(path, value) => select_option(&mut preset.stats, path, value),
        Edit::ToggleItem(which) => match which.disabled_mut(filters) {
            Some(disabled) => {
                *disabled = !*disabled;
                Outcome::Stale
            }
            None => Outcome::None,
        },
        Edit::ItemBound(which, bound, text) => {
            let Some(filter) = which.numeric_mut(filters) else {
                return Outcome::None;
            };
            state
                .inputs
                .insert(InputKey::Item(which, bound), text.clone());
            let Ok(value) = parse(&text) else {
                return Outcome::None;
            };
            match (bound, value) {
                (Bound::Min, Some(v)) => {
                    filter.value = v;
                    filter.disabled = false;
                }
                // `inputMinBlur`: an empty minimum disables the filter
                (Bound::Min, None) => {
                    filter.value = 0.0;
                    filter.disabled = true;
                }
                (Bound::Max, v) => {
                    filter.max = v;
                    filter.disabled = false;
                }
            }
            Outcome::Stale
        }
        Edit::Offline(v) => research(&mut filters.trade.offline, v),
        Edit::MerchantOnly(v) => research(&mut filters.trade.merchant_only, v),
        Edit::OnlineInLeague(v) => research(&mut filters.trade.online_in_league, v),
        Edit::Listed(v) => research(&mut filters.trade.listed, v),
        Edit::Currency(v) => research(&mut filters.trade.currency, v),
        Edit::ShowHidden(v) => {
            state.show_hidden = v;
            Outcome::None
        }
        Edit::CollapseStats(v) => {
            state.stats_collapsed = v;
            Outcome::None
        }
    }
}

fn research<T: PartialEq>(field: &mut T, value: T) -> Outcome {
    if *field == value {
        Outcome::None
    } else {
        *field = value;
        Outcome::Research
    }
}
