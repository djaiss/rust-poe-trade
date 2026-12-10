//! Item filters, port of `renderer/src/web/price-check/filters/create-item-filters.ts`.

use super::types::{
    BoolValue, CollapseListings, CorruptedFilter, Disabled, FilterNumeric, HiddenFilter,
    ItemFilters, MapBlighted, MapBlightedFilter, NameFilter, SearchFilter, TradeFilters,
    ValueFilter, VeiledFilter,
};
use crate::categories::category_trade_id;
use poe_data::{BaseType, Namespace};
use poe_parser::calc_q20::get_prop_quality;
use poe_parser::item::{CONSUMABLE_CRAFTABLE_ITEM, JEWELLERY, MAGIC_ONLY_OR_UNIQUE_ITEM};
use poe_parser::js;
use poe_parser::modifiers::ModifierType;
use poe_parser::{ItemCategory as C, ItemRarity, ParsedItem};

/// `SPECIAL_SUPPORT_GEM`.
pub const SPECIAL_SUPPORT_GEM: &[&str] =
    &["Empower Support", "Enlighten Support", "Enhance Support"];

/// `PERMANENT_SC` of `Leagues.ts`.
pub const PERMANENT_SC: &[&str] = &["Standard", "標準模式"];

/// `CreateOptions`.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools, reason = "mirrors APT's options")]
pub struct CreateOptions {
    pub league: String,
    pub merchant_only: bool,
    pub currency: Option<String>,
    pub collapse_listings: CollapseListings,
    pub activate_stock_filter: bool,
    pub exact: bool,
    pub use_en: bool,
}

fn t(opts: &CreateOptions, info: &BaseType) -> String {
    if opts.use_en {
        info.ref_name.clone()
    } else {
        info.name.clone()
    }
}

fn truthy(v: Option<f64>) -> Option<f64> {
    v.filter(|v| js::truthy(*v))
}

fn base_type_filter(opts: &CreateOptions, info: &BaseType) -> SearchFilter {
    SearchFilter {
        base_type: Some(info.name.clone()),
        base_type_trade: Some(t(opts, info)),
        ..SearchFilter::default()
    }
}

/// Sub-filter on the item's area (Scrying Orb, Blighted maps, Charts).
fn area_sub(item: &ParsedItem) -> Box<SearchFilter> {
    Box::new(SearchFilter {
        base_type: item.map_area.as_ref().map(|a| a.name.clone()),
        base_type_trade: item.map_area.as_ref().and_then(|a| a.trade_disc.clone()),
        discriminator_trade: item.info.trade_disc.clone(),
        disabled: Some(false),
        ..SearchFilter::default()
    })
}

/// `createFilters`.
#[allow(
    clippy::too_many_lines,
    reason = "straight port of APT's createFilters"
)]
#[must_use]
pub fn create_filters(item: &ParsedItem, opts: &CreateOptions) -> ItemFilters {
    let info = &item.info;
    let mut filters = ItemFilters {
        search_exact: SearchFilter::default(),
        search_relaxed: None,
        rarity: None,
        linked_sockets: None,
        white_sockets: None,
        corrupted: None,
        fractured: None,
        imbued_gem: None,
        mirrored: None,
        split: None,
        not_catalysed: None,
        foil: None,
        foulborn: None,
        vestigial: None,
        influences: None,
        quality: None,
        gem_level: None,
        map_tier: None,
        map_blighted: None,
        map_completion_reward: None,
        item_level: None,
        stack_size: None,
        unidentified: None,
        veiled: None,
        area_level: None,
        sentinel_charge: None,
        trade: TradeFilters {
            offline: false,
            online_in_league: false,
            // these are Divination Cards, and some items at start of league
            // that are on Currency Exchange but was not added to Bulk section of site yet
            merchant_only: opts.merchant_only
                && !(info.exchangeable && info.trade_tag.as_deref().is_none_or(str::is_empty)),
            listed: None,
            currency: opts.currency.clone(),
            league: opts.league.clone(),
            collapse_listings: opts.collapse_listings,
            collapse_merchant: false,
        },
    };

    if (info.craftable.is_none() || item.category_in(CONSUMABLE_CRAFTABLE_ITEM))
        && item.rarity != Some(ItemRarity::Unique)
    {
        if opts.currency.as_deref().is_none_or(str::is_empty) {
            filters.trade.currency = Some("chaos_divine".to_owned());
        }
        if info.ref_name != "Mercenary Warrant" && info.ref_name != "Viscera" {
            filters.trade.collapse_merchant = true;
        }
    }

    if item.category == Some(C::Gem) {
        return create_gem_filters(item, filters, opts);
    }
    if item.category == Some(C::CapturedBeast) {
        filters.search_exact = base_type_filter(opts, info);
        return filters;
    }
    let trade_tag = info.trade_tag.as_deref().is_some_and(|t| !t.is_empty());
    if item.stack_size.is_some() || trade_tag || info.exchangeable {
        let value = item.stack_size.as_ref().map(|s| s.value);
        filters.stack_size = Some(FilterNumeric::new(
            truthy(value).unwrap_or(1.0),
            !(value.is_some_and(|v| v > 1.0) && opts.activate_stock_filter),
        ));
    }
    if item.category == Some(C::Invitation) {
        filters.search_exact = base_type_filter(opts, info);
        return filters;
    }
    if item.category == Some(C::MetamorphSample) {
        filters.search_exact = base_type_filter(opts, info);
        filters.item_level = Some(FilterNumeric::new(
            item.item_level.unwrap_or(f64::NAN),
            false,
        ));
        return filters;
    }
    if info.ref_name == "Scrying Orb" {
        filters.search_exact = SearchFilter {
            sub: Some(area_sub(item)),
            ..base_type_filter(opts, info)
        };
        return filters;
    }
    if matches!(item.category, Some(C::DivinationCard | C::Currency))
        || info.ref_name == "Charged Compass"
    {
        filters.search_exact = base_type_filter(opts, info);
        let area_level = item.area_level.unwrap_or(f64::NAN);
        match info.ref_name.as_str() {
            "Chronicle of Atzoatl" => {
                filters.area_level = Some(FilterNumeric::new(
                    floor_to_bracket(area_level, &[1.0, 68.0, 73.0, 75.0, 78.0, 80.0, 84.0]),
                    false,
                ));
            }
            "Mirrored Tablet" => {
                filters.area_level = Some(FilterNumeric::new(area_level, false));
            }
            "Forbidden Tome" => {
                let mut f = FilterNumeric::new(area_level, false);
                if area_level < 83.0 {
                    f.max = Some(area_level);
                }
                filters.area_level = Some(f);
            }
            _ => {
                if let Some(ilvl) = truthy(item.item_level) {
                    // Incubators, Wombgifts
                    filters.item_level = Some(FilterNumeric::new(ilvl, false));
                }
            }
        }
        return filters;
    }
    if info.ref_name == "Viscera" {
        filters.search_exact = SearchFilter {
            category: item.category,
            ..SearchFilter::default()
        };
        return filters;
    }

    let unique_with_base = item.rarity == Some(ItemRarity::Unique) && item.unique_base.is_some();
    let unique_filter = |base: &BaseType| SearchFilter {
        name: Some(info.name.clone()),
        name_trade: Some(t(opts, info)),
        base_type_trade: Some(t(opts, base)),
        ..SearchFilter::default()
    };

    if item.category == Some(C::Map) {
        if info.area.as_ref().is_some_and(|a| a.blighted) {
            let map = poe_data::item_by_ref(Namespace::Item, "Map")
                .and_then(|v| v.into_iter().next())
                .unwrap_or_default();
            filters.search_exact = SearchFilter {
                base_type: Some(info.name.clone()),
                base_type_trade: Some(t(opts, &map)),
                discriminator_trade: Some("map".to_owned()),
                sub: Some(area_sub(item)),
                ..SearchFilter::default()
            };
        } else if let (true, Some(base)) = (unique_with_base, &item.unique_base) {
            filters.search_exact = unique_filter(base);
        } else {
            filters.search_exact = base_type_filter(opts, info);
        }

        if info.ref_name == "Map"
            || item
                .unique_base
                .as_ref()
                .is_some_and(|b| b.ref_name == "Map")
        {
            filters.search_exact.discriminator_trade = Some("map".to_owned());
        }

        filters.map_blighted = match info.ref_name.as_str() {
            "Blighted Map" => Some(MapBlighted::Kind("Blighted")),
            "Blight-ravaged Map" => Some(MapBlighted::Kind("Blight-ravaged")),
            "Map" => Some(MapBlighted::No(false)),
            _ => None,
        }
        .map(|value| MapBlightedFilter { value });

        if let Some(reward) = &item.map_completion_reward {
            filters.map_completion_reward = Some(NameFilter {
                name: reward.name.clone(),
                name_trade: t(opts, reward),
            });
        }
        if let Some(tier) = truthy(item.map_tier) {
            filters.map_tier = Some(FilterNumeric::new(tier, false));
        }
    } else if info.ref_name == "Expedition Logbook" {
        filters.search_exact = base_type_filter(opts, info);
        filters.area_level = Some(FilterNumeric::new(
            floor_to_bracket(
                item.area_level.unwrap_or(f64::NAN),
                &[1.0, 68.0, 73.0, 78.0, 81.0, 83.0],
            ),
            false,
        ));
    } else if item.category == Some(C::Chart) {
        filters.search_exact = base_type_filter(opts, info);
        filters.search_relaxed = Some(SearchFilter {
            category: item.category,
            disabled: Some(false),
            sub: Some(area_sub(item)),
            ..SearchFilter::default()
        });
    } else if let (true, Some(base)) = (unique_with_base, &item.unique_base) {
        filters.search_exact = unique_filter(base);
    } else {
        filters.search_exact = base_type_filter(opts, info);
        if let Some(category) = item.category.filter(|c| category_trade_id(*c).is_some()) {
            let disabled = match category {
                C::ClusterJewel | C::Idol | C::Graft | C::HeistBlueprint => true,
                C::SanctumRelic | C::Charm | C::HeistContract => false,
                _ => opts.exact,
            };
            filters.search_relaxed = Some(SearchFilter {
                category: Some(category),
                disabled: Some(disabled),
                ..SearchFilter::default()
            });
        }
    }

    if let Some(charge) = item.sentinel_charge {
        filters.sentinel_charge = Some(FilterNumeric::new(charge, false));
    }

    let jewellery = item.category_in(JEWELLERY);
    if jewellery && truthy(item.quality).is_none() {
        filters.not_catalysed = Some(Disabled { disabled: false });
    }

    if let Some(quality) = truthy(item.quality).filter(|q| *q >= 20.0)
        && !jewellery
        && (matches!(item.category, Some(C::Flask | C::Tincture))
            || get_prop_quality(item) == 0.0
            || opts.exact)
    {
        filters.quality = Some(FilterNumeric::new(quality, quality <= 20.0));
    }

    if let Some(linked) = item.sockets.as_ref().and_then(|s| s.linked) {
        filters.linked_sockets = Some(FilterNumeric::new(f64::from(linked), false));
    }

    let for_adorned_jewel = item.rarity == Some(ItemRarity::Magic)
        // item.isCorrupted && -- let the buyer corrupt
        && matches!(item.category, Some(C::Jewel | C::AbyssJewel));

    if !item.is_unmodifiable
        && (info.craftable.is_some() || item.rarity == Some(ItemRarity::Unique))
    {
        filters.corrupted = Some(CorruptedFilter {
            value: item.is_corrupted.is_some(),
            twice: item.is_corrupted.as_ref().is_some_and(|c| c.twice),
            exact: Some(for_adorned_jewel),
        });
    }

    if for_adorned_jewel {
        filters.rarity = Some(ValueFilter {
            value: "magic",
            disabled: false,
        });
    } else if opts.exact
        && item.rarity == Some(ItemRarity::Magic)
        && !item.category_in(CONSUMABLE_CRAFTABLE_ITEM)
        && !item.category_in(MAGIC_ONLY_OR_UNIQUE_ITEM)
    {
        filters.rarity = Some(ValueFilter {
            value: "magic",
            disabled: true,
        });
    } else if info.craftable.is_some()
        && matches!(
            item.rarity,
            Some(ItemRarity::Normal | ItemRarity::Magic | ItemRarity::Rare)
        )
    {
        filters.rarity = Some(ValueFilter {
            value: "nonunique",
            disabled: false,
        });
    }

    let corrupted = item.is_corrupted.is_some();
    if item.is_mirrored {
        filters.mirrored = Some(HiddenFilter {
            disabled: false,
            hidden: false,
        });
    } else if info.craftable.is_some() && !corrupted {
        filters.mirrored = Some(HiddenFilter {
            disabled: true,
            hidden: true,
        });
    }

    if item.is_split {
        filters.split = Some(HiddenFilter {
            disabled: false,
            hidden: false,
        });
    } else if (!PERMANENT_SC.contains(&opts.league.as_str()) || opts.exact)
        && info.craftable.is_some()
        && !corrupted
        && !item.is_mirrored
        && !item.is_synthesised
        && !item.is_fractured
        && item.influences.is_empty()
    {
        filters.split = Some(HiddenFilter {
            disabled: true,
            hidden: true,
        });
    }

    if !item.is_fractured && info.craftable.is_some() && !corrupted && !item.is_mirrored {
        filters.fractured = Some(BoolValue { value: false });
    }

    if item.is_foil {
        filters.foil = Some(Disabled { disabled: false });
    }

    if !item.influences.is_empty() && item.influences.len() <= 2 {
        filters.influences = Some(
            item.influences
                .iter()
                .map(|i| ValueFilter {
                    value: *i,
                    disabled: !opts.exact,
                })
                .collect(),
        );
    }

    if let Some(ilvl) = truthy(item.item_level) {
        let excluded = matches!(
            item.category,
            Some(
                C::Map
                    | C::Jewel
                    | C::HeistBlueprint
                    | C::HeistContract
                    | C::Chart
                    | C::MemoryLine
                    | C::SanctumRelic
                    | C::Charm
                    | C::Idol
            )
        );
        if item.rarity != Some(ItemRarity::Unique)
            && !excluded
            && info.ref_name != "Expedition Logbook"
        {
            if item.category == Some(C::ClusterJewel) {
                filters.item_level = Some(FilterNumeric {
                    value: floor_to_bracket(ilvl, &[1.0, 50.0, 68.0, 75.0, 84.0]),
                    max: Some(ceil_to_bracket(ilvl, &[100.0, 74.0, 67.0, 49.0])),
                    disabled: !opts.exact,
                });
            } else {
                // TODO limit level by item type
                filters.item_level = Some(FilterNumeric::new(
                    js::min(ilvl, 86.0),
                    !opts.exact || matches!(item.category, Some(C::Flask | C::Tincture)),
                ));
            }
        }

        if item.rarity == Some(ItemRarity::Unique) {
            if item.is_unidentified && info.ref_name == "Watcher's Eye" {
                filters.item_level = Some(FilterNumeric::new(ilvl, false));
            }
            let agnerod = [
                "Agnerod",
                "Agnerod East",
                "Agnerod North",
                "Agnerod South",
                "Agnerod West",
            ];
            if ilvl >= 75.0 && agnerod.contains(&info.ref_name.as_str()) {
                // https://pathofexile.gamepedia.com/The_Vinktar_Square
                let normalized = if ilvl >= 82.0 {
                    82.0
                } else if ilvl >= 80.0 {
                    80.0
                } else if ilvl >= 78.0 {
                    78.0
                } else {
                    75.0
                };
                filters.item_level = Some(FilterNumeric::new(normalized, false));
            }
        }
    }

    if item.is_unidentified {
        filters.unidentified = Some(ValueFilter {
            value: true,
            disabled: item.rarity != Some(ItemRarity::Unique),
        });
    }

    if item.is_veiled {
        filters.veiled = Some(VeiledFilter {
            stat_refs: item
                .stats_by_type
                .iter()
                .filter(|c| c.mod_type == ModifierType::Veiled)
                .map(|c| c.stat.stat_ref.clone())
                .collect(),
            disabled: false,
        });
        if item.rarity != Some(ItemRarity::Unique)
            && let Some(ilvl) = &mut filters.item_level
        {
            ilvl.disabled = false;
        }
    }

    if item.rarity == Some(ItemRarity::Unique) {
        filters.foulborn = Some(BoolValue {
            value: item.is_foulborn,
        });
        filters.vestigial = Some(BoolValue {
            value: item.is_vestigial,
        });
    }

    if matches!(
        item.category,
        Some(C::HeistContract | C::HeistBlueprint | C::Chart)
    ) && item.rarity != Some(ItemRarity::Unique)
    {
        filters.area_level = Some(FilterNumeric::new(
            item.area_level.unwrap_or(f64::NAN),
            false,
        ));
    }

    filters
}

fn create_gem_filters(
    item: &ParsedItem,
    mut filters: ItemFilters,
    opts: &CreateOptions,
) -> ItemFilters {
    let info = &item.info;
    let gem = info.gem.as_ref();
    let transfigured = gem.is_some_and(|g| g.transfigured);
    let max_level = gem.map_or(f64::NAN, |g| f64::from(g.max_level));

    if transfigured {
        let normal = gem
            .and_then(|g| g.normal_variant.as_deref())
            .and_then(|r| poe_data::item_by_ref(Namespace::Gem, r))
            .and_then(|v| v.into_iter().next())
            .unwrap_or_default();
        filters.search_exact = SearchFilter {
            base_type: Some(info.name.clone()),
            base_type_trade: Some(t(opts, &normal)),
            discriminator_trade: info.trade_disc.clone(),
            ..SearchFilter::default()
        };
    } else {
        filters.search_exact = base_type_filter(opts, info);
    }

    if let Some(vaal) = &item.vaal_gem {
        filters.search_exact.sub = Some(Box::new(SearchFilter {
            base_type: Some(vaal.name.clone()),
            base_type_trade: Some(t(opts, vaal)),
            discriminator_trade: info.trade_disc.clone(),
            disabled: Some(false),
            ..SearchFilter::default()
        }));
    }

    filters.corrupted = Some(CorruptedFilter {
        value: item.is_corrupted.is_some(),
        twice: item.is_corrupted.as_ref().is_some_and(|c| c.twice),
        exact: None,
    });

    let gem_level = item.gem_level.unwrap_or(f64::NAN);
    if !item.imbued_gem && item.is_corrupted.is_some() && gem_level >= 20.0 {
        filters.imbued_gem = Some(Disabled { disabled: true });
    }

    filters.gem_level = Some(FilterNumeric::new(gem_level, gem_level < max_level));

    if let Some(quality) = truthy(item.quality) {
        #[allow(clippy::float_cmp, reason = "max levels are small integers")]
        let disabled = if max_level == 1.0 {
            false
        } else if max_level == 20.0 && !transfigured {
            quality < 16.0
        } else {
            quality < 20.0
        };
        filters.quality = Some(FilterNumeric::new(quality, disabled));
    }

    filters
}

/// `floorToBracket`.
#[must_use]
pub fn floor_to_bracket(value: f64, brackets: &[f64]) -> f64 {
    let mut prev = brackets[0];
    for &num in brackets {
        if num > value {
            return prev;
        }
        prev = num;
    }
    prev
}

fn ceil_to_bracket(value: f64, brackets: &[f64]) -> f64 {
    let mut prev = brackets[0];
    for &num in brackets {
        if num < value {
            return prev;
        }
        prev = num;
    }
    prev
}
