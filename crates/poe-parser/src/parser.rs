//! Item text parser, port of `renderer/src/parser/Parser.ts`.

// Every section parser has the signature of the table `STEPS`, even when it cannot fail.
#![allow(clippy::unnecessary_wraps)]

use crate::calc_q20::{self, calc_prop_percentile};
use crate::item::{
    Corrupted, HeistBlueprint, HeistContract, ItemCategory, ItemInfluence, ItemRarity, JEWELLERY,
    ParsedItem, Sockets, StackSize, UnknownModifier,
};
use crate::magic_name::magic_basetype;
use crate::modifiers::{
    ENCHANT_LINE, IMPLICIT_LINE, ModifierInfo, ModifierMechanic, ModifierType, ParsedModifier,
    SCOURGE_LINE, group_lines_by_mod, is_mod_info_line, parse_mod_info_line, parse_mod_type,
    sum_stats_by_mod_type,
};
use crate::stat_translations::{
    ParsedStat, Roll, RollGeneration, StatString, get_roll_or_minmax_avg, lines_to_stat_strings,
    try_parse_translation,
};
use crate::{Thrown, js};
use poe_data::{BaseType, CLIENT_STRINGS as S, Namespace, StatBetter, StatMatcher};
use regex::Regex;
use std::sync::LazyLock;

/// Why an item text could not be parsed (APT's error codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// `item.parse_error`: not an item text, or a text the parser fails on.
    #[error("item.parse_error")]
    ParseError,
    /// `item.unknown`: an item missing from the database.
    #[error("item.unknown")]
    Unknown,
}

impl ParseError {
    /// APT's translation key for the error.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::ParseError => "item.parse_error",
            Self::Unknown => "item.unknown",
        }
    }
}

enum Fail {
    Thrown,
    Err(ParseError),
}

impl From<Thrown> for Fail {
    fn from(_: Thrown) -> Self {
        Self::Thrown
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Parsed,
    Skipped,
    ParserSkipped,
}
use Outcome::{Parsed, ParserSkipped, Skipped};

type SectionFn = fn(&[String], &mut ParsedItem) -> Result<Outcome, Thrown>;
type VirtualFn = fn(&mut ParsedItem) -> Result<(), Fail>;

enum Step {
    Section(SectionFn),
    Virtual(VirtualFn),
}
use Step::{Section, Virtual};

const STEPS: &[Step] = &[
    Section(parse_unidentified),
    Virtual(parse_superior),
    Virtual(parse_foulborn),
    Virtual(parse_vestigial),
    Section(parse_synthesised),
    Section(parse_category_by_help_text),
    Virtual(parse_map_tier),
    Virtual(normalize_name),
    Virtual(find_in_database),
    // -----------
    Section(parse_item_level),
    Section(parse_talisman_tier),
    Section(parse_gem),
    Section(parse_vaal_gem),
    Section(parse_armour),
    Section(parse_weapon),
    Section(parse_accessory),
    Section(parse_flask),
    Section(parse_tincture),
    Section(parse_stack_size),
    Section(parse_corrupted),
    Section(parse_imbued_gem),
    Section(parse_foil),
    Section(parse_influence),
    Section(parse_map),
    Section(parse_sockets),
    Section(parse_heist_contract),
    Section(parse_heist_blueprint),
    Section(parse_chart),
    Section(parse_area_level),
    Section(parse_atzoatl_rooms),
    Section(parse_mirrored_tablet),
    Section(parse_filled_coffin),
    Section(parse_mirrored),
    Section(parse_split),
    Section(parse_sentinel_charge),
    Section(parse_facetors_lens),
    Section(parse_scrying_orb),
    Section(parse_mercenary),
    Section(parse_viscera),
    Section(parse_logbook_area),
    Section(parse_logbook_area),
    Section(parse_logbook_area),
    Section(parse_mercenary_gems),
    Section(parse_mercenary_gems),
    Section(parse_mercenary_gems),
    Section(parse_mercenary_gems),
    Section(parse_mercenary_gems),
    Section(parse_mercenary_gems),
    Section(parse_modifiers), // enchant
    Section(parse_modifiers), // scourge
    Section(parse_modifiers), // implicit
    Section(parse_modifiers), // explicit
    Virtual(augment_modifiers),
    Virtual(transform_to_legacy_modifiers),
    Virtual(parse_fractured),
    Virtual(pick_correct_variant),
    Virtual(calc_disenchant_dust),
    Virtual(calc_base_percentile),
];

const VALUE_AUGMENTED: &str = " (augmented)";

/// `parseClipboard`: parses an item text copied in game.
///
/// # Errors
///
/// [`ParseError::ParseError`] when the text is not an item, [`ParseError::Unknown`] when the
/// item is not in the database.
pub fn parse_clipboard(clipboard: &str) -> Result<ParsedItem, ParseError> {
    match parse(clipboard) {
        Ok(item) => Ok(item),
        Err(Fail::Err(e)) => Err(e),
        Err(Fail::Thrown) => Err(ParseError::ParseError),
    }
}

fn parse(clipboard: &str) -> Result<ParsedItem, Fail> {
    let mut sections = item_text_to_sections(clipboard);

    let first = sections.first_mut().ok_or(Thrown("no section"))?;
    if first.get(2).map(String::as_str) == Some(S.cannot_use_item) {
        first.pop(); // remove CANNOT_USE_ITEM line
        let first = sections.remove(0);
        let second = sections.first_mut().ok_or(Thrown("no second section"))?;
        second.splice(0..0, first); // prepend item class & rarity into second section
    }
    let mut item = parse_name_plate(sections.remove(0)).ok_or(Fail::Err(ParseError::ParseError))?;
    clipboard.clone_into(&mut item.raw_text);

    // each section can be parsed at most by one parser
    for step in STEPS {
        match step {
            Virtual(f) => f(&mut item)?,
            Section(f) => {
                let mut i = 0;
                while i < sections.len() {
                    // workaround upstream bug
                    parse_eldritch_item(&mut sections[i]);
                    match f(&sections[i], &mut item)? {
                        Parsed => {
                            sections.remove(i);
                            break;
                        }
                        ParserSkipped => break,
                        Skipped => i += 1,
                    }
                }
            }
        }
    }
    Ok(item)
}

fn item_text_to_sections(text: &str) -> Vec<Vec<String>> {
    let text = text.replace('\u{200b}', ""); // gem icons representation in copied text
    let pieces: Vec<&str> = text.split('\n').collect();
    let last = pieces.len() - 1;
    let mut lines: Vec<&str> = pieces
        .iter()
        .enumerate()
        .map(|(i, l)| {
            if i < last {
                l.strip_suffix('\r').unwrap_or(l)
            } else {
                l
            }
        })
        .collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    let mut sections: Vec<Vec<String>> = vec![Vec::new()];
    for line in lines {
        if line == "--------" {
            sections.push(Vec::new());
        } else if let Some(section) = sections.last_mut() {
            section.push(line.to_owned());
        }
    }
    sections.retain(|s| !s.is_empty());
    sections
}

/// `section[0]` where APT calls a method on it (throws when the section is empty).
fn first(section: &[String]) -> Result<&str, Thrown> {
    section
        .first()
        .map(String::as_str)
        .ok_or(Thrown("empty section"))
}

fn first_is(section: &[String], value: &str) -> bool {
    section.first().is_some_and(|l| l == value)
}

fn rest<'a>(line: &'a str, prefix: &str) -> &'a str {
    &line[prefix.len()..]
}

fn lookup(ns: Namespace, name: &str) -> Option<Vec<BaseType>> {
    poe_data::item_by_translated(ns, name).filter(|v| !v.is_empty())
}

fn category_of(name: &str) -> Result<ItemCategory, Thrown> {
    ItemCategory::from_name(name).ok_or(Thrown("unknown item category"))
}

fn normalize_name(item: &mut ParsedItem) -> Result<(), Fail> {
    if item.rarity == Some(ItemRarity::Magic)
        && let Some(base) = magic_basetype(&item.name)
    {
        item.name = base;
    }
    if item.category == Some(ItemCategory::MetamorphSample) {
        let organs = [
            (&S.metamorph_brain, "Metamorph Brain"),
            (&S.metamorph_eye, "Metamorph Eye"),
            (&S.metamorph_lung, "Metamorph Lung"),
            (&S.metamorph_heart, "Metamorph Heart"),
            (&S.metamorph_liver, "Metamorph Liver"),
        ];
        if let Some((_, name)) = organs.iter().find(|(re, _)| re.is_match(&item.name)) {
            (*name).clone_into(&mut item.name);
        }
    }
    Ok(())
}

fn find_in_database(item: &mut ParsedItem) -> Result<(), Fail> {
    let base_or_name = item.base_type.clone().unwrap_or_else(|| item.name.clone());
    let info = match item.category {
        Some(ItemCategory::DivinationCard) => {
            poe_data::item_by_translated(Namespace::DivinationCard, &item.name)
        }
        Some(ItemCategory::CapturedBeast) => {
            poe_data::item_by_translated(Namespace::CapturedBeast, &base_or_name)
        }
        Some(ItemCategory::Gem) => poe_data::item_by_translated(Namespace::Gem, &item.name),
        Some(ItemCategory::MetamorphSample) => {
            poe_data::item_by_translated(Namespace::Item, &item.name)
        }
        Some(ItemCategory::Voidstone) => poe_data::item_by_ref(Namespace::Item, "Charged Compass"),
        _ if item.rarity == Some(ItemRarity::Unique) && !item.is_unidentified => {
            poe_data::item_by_translated(Namespace::Unique, &item.name)
        }
        _ => poe_data::item_by_translated(Namespace::Item, &base_or_name),
    };
    let mut info = info
        .filter(|v| !v.is_empty())
        .ok_or(Fail::Err(ParseError::Unknown))?;
    if info[0].unique.is_some() {
        let base = item.base_type.as_deref().unwrap_or("undefined");
        let base_types = lookup(Namespace::Item, base).ok_or(Fail::Err(ParseError::Unknown))?;
        let base_ref = &base_types[0].ref_name;
        info.retain(|i| i.unique.as_ref().is_some_and(|u| &u.base == base_ref));
    }
    // choose 1st variant, correct one will be picked at the end of parsing
    item.info = info.first().cloned().ok_or(Thrown("no variant left"))?;
    item.info_variants = info;
    // same for every variant
    if item.category.is_none() {
        if let Some(craftable) = &item.info.craftable {
            item.category = Some(category_of(&craftable.category)?);
        } else if let Some(unique) = &item.info.unique {
            let base = poe_data::item_by_ref(Namespace::Item, &unique.base)
                .and_then(|v| v.into_iter().next())
                .and_then(|b| b.craftable)
                .ok_or(Thrown("unique base without category"))?;
            item.category = Some(category_of(&base.category)?);
        }
    }
    Ok(())
}

fn parse_map_tier(item: &mut ParsedItem) -> Result<(), Fail> {
    let target = match &item.base_type {
        Some(b) if !b.is_empty() => b.clone(),
        _ => item.name.clone(),
    };
    let Some(m) = S.map_tier.captures(&target) else {
        return Ok(());
    };
    item.map_tier = Some(js::number(m.get(1).map_or("", |g| g.as_str())));
    let whole = m.get(0).map_or("", |g| g.as_str());
    match &mut item.base_type {
        Some(b) if !b.is_empty() => *b = b.replacen(whole, "", 1),
        _ => item.name = item.name.replacen(whole, "", 1),
    }
    Ok(())
}

fn parse_area_prop_nested(line: &str, item: &mut ParsedItem) -> bool {
    let props: [(&str, &mut Option<f64>); 4] = [
        (S.map_item_quantity, &mut item.area_item_quantity),
        (S.map_atlas_drops, &mut item.area_atlas_drops),
        (S.map_item_rarity, &mut item.area_item_rarity),
        (S.map_monster_pack_size, &mut item.area_pack_size),
    ];
    for (prefix, field) in props {
        if line.starts_with(prefix) {
            *field = Some(js::parse_int(rest(line, prefix)));
            return true;
        }
    }
    false
}

fn parse_map(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.category != Some(ItemCategory::Map) {
        return Ok(ParserSkipped);
    }
    let mut outcome = Skipped;
    for line in section {
        if parse_area_prop_nested(line, item) {
            outcome = Parsed;
        } else if line.starts_with(S.map_more_maps) {
            item.map_more_maps = Some(js::parse_int(rest(line, S.map_more_maps)));
            outcome = Parsed;
        } else if line.starts_with(S.map_more_threads) {
            item.map_more_threads = Some(js::parse_int(rest(line, S.map_more_threads)));
            outcome = Parsed;
        } else if line.starts_with(S.map_more_currency) {
            item.map_more_currency = Some(js::parse_int(rest(line, S.map_more_currency)));
            outcome = Parsed;
        } else if line.starts_with(S.map_more_divination_cards) {
            item.map_more_div_cards = Some(js::parse_int(rest(line, S.map_more_divination_cards)));
            outcome = Parsed;
        } else if line.starts_with(S.map_area) {
            let area_name = js::slice(first(section)?, char_len(S.map_area), isize::MAX);
            let area = lookup(Namespace::Area, &area_name).ok_or(Thrown("Unknown Area name."))?;
            item.map_area = area.into_iter().next();
            outcome = Parsed;
        } else if let Some(m) = S.map_completion_reward.captures(line) {
            let reward = m.get(1).map_or("", |g| g.as_str());
            let info = lookup(Namespace::Unique, reward).ok_or(Thrown("Unknown Unique Item."))?;
            item.map_completion_reward = info.into_iter().next();
            outcome = Parsed;
        }
    }
    Ok(outcome)
}

fn char_len(s: &str) -> isize {
    isize::try_from(s.chars().count()).unwrap_or(isize::MAX)
}

fn parse_fractured(item: &mut ParsedItem) -> Result<(), Fail> {
    if item
        .new_mods
        .iter()
        .any(|m| m.info.mod_type == ModifierType::Fractured)
    {
        item.is_fractured = true;
    }
    Ok(())
}

fn pick_correct_variant(item: &mut ParsedItem) -> Result<(), Fail> {
    let picked = pick_variant(&item.info_variants, item)?
        .or_else(|| item.info_variants.first())
        .cloned()
        .ok_or(Thrown("no variant"))?;
    item.info = picked;
    if let Some(unique) = &item.info.unique {
        let variants = poe_data::item_by_ref(Namespace::Item, &unique.base)
            .ok_or(Thrown("unknown unique base"))?;
        item.unique_base = pick_variant(&variants, item)?
            .or_else(|| variants.first())
            .cloned();
    }
    Ok(())
}

fn pick_variant<'a>(
    variants: &'a [BaseType],
    item: &ParsedItem,
) -> Result<Option<&'a BaseType>, Thrown> {
    if variants.len() <= 1 {
        return Ok(variants.first());
    }
    let has = |v: Option<f64>| v.is_some_and(js::truthy);
    for variant in variants {
        let cond = variant
            .disc
            .as_ref()
            .ok_or(Thrown("variant without disc"))?;
        if cond.prop_ar && !has(item.armour_ar) {
            continue;
        }
        if cond.prop_ev && !has(item.armour_ev) {
            continue;
        }
        if cond.prop_es && !has(item.armour_es) {
            continue;
        }
        if let Some(tier) = cond.map_tier.as_deref().filter(|t| !t.is_empty()) {
            let Some(map_tier) = item.map_tier.filter(|t| js::truthy(*t)) else {
                continue;
            };
            if tier == "W" && map_tier > 5.0 {
                continue;
            }
            if tier == "Y" && !((6.0..=10.0).contains(&map_tier)) {
                continue;
            }
            if tier == "R" && map_tier < 11.0 {
                continue;
            }
        }
        let has_stat = |r: &str, t: ModifierType| {
            item.stats_by_type
                .iter()
                .any(|c| c.mod_type == t && c.stat.stat_ref == r)
        };
        if let Some(h) = &cond.has_implicit
            && !has_stat(&h.stat_ref, ModifierType::Implicit)
        {
            continue;
        }
        if let Some(h) = &cond.has_explicit
            && !has_stat(&h.stat_ref, ModifierType::Explicit)
        {
            continue;
        }
        if let Some(text) = cond.section_text.as_deref().filter(|t| !t.is_empty())
            && !item.raw_text.contains(text)
        {
            continue;
        }
        return Ok(Some(variant));
    }
    // it may happen that we don't find correct variant, i.e. corrupted implicit on Two-Stone Ring
    Ok(None)
}

fn parse_name_plate(mut section: Vec<String>) -> Option<ParsedItem> {
    let mut lines = section.drain(..);
    if !lines.next()?.starts_with(S.item_class) {
        return None;
    }
    let mut line = lines.next();
    let mut rarity_text = None;
    if let Some(l) = line.as_deref()
        && l.starts_with(S.rarity)
    {
        rarity_text = Some(rest(l, S.rarity).to_owned());
        line = lines.next();
    }
    let name = markup_condition_parser(&line?);
    let base_type = lines.next().map(|l| {
        if l.is_empty() {
            l
        } else {
            markup_condition_parser(&l)
        }
    });

    let mut item = ParsedItem {
        name,
        base_type,
        ..ParsedItem::default()
    };
    match rarity_text.as_deref() {
        Some(r) if r == S.rarity_currency => item.category = Some(ItemCategory::Currency),
        Some(r) if r == S.rarity_divcard => item.category = Some(ItemCategory::DivinationCard),
        Some(r) if r == S.rarity_gem => item.category = Some(ItemCategory::Gem),
        Some(r) if r == S.rarity_normal || r == S.rarity_quest => {
            item.rarity = Some(ItemRarity::Normal);
        }
        Some(r) if r == S.rarity_magic => item.rarity = Some(ItemRarity::Magic),
        Some(r) if r == S.rarity_rare => item.rarity = Some(ItemRarity::Rare),
        Some(r) if r == S.rarity_unique => item.rarity = Some(ItemRarity::Unique),
        _ => {}
    }
    Some(item)
}

fn parse_influence(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if section.len() <= 2 {
        let before = item.influences.len();
        for line in section {
            let influence = [
                (S.influence_crusader, ItemInfluence::Crusader),
                (S.influence_elder, ItemInfluence::Elder),
                (S.influence_shaper, ItemInfluence::Shaper),
                (S.influence_hunter, ItemInfluence::Hunter),
                (S.influence_redeemer, ItemInfluence::Redeemer),
                (S.influence_warlord, ItemInfluence::Warlord),
            ]
            .into_iter()
            .find(|(text, _)| line == text);
            if let Some((_, influence)) = influence {
                item.influences.push(influence);
            }
        }
        if before < item.influences.len() {
            return Ok(Parsed);
        }
    }
    Ok(Skipped)
}

fn parse_corrupted(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if first_is(section, S.corrupted) {
        item.is_corrupted = Some(Corrupted::default());
    } else if first_is(section, S.twice_corrupted) {
        item.is_corrupted = Some(Corrupted { twice: true });
    } else if first_is(section, S.unmodifiable) {
        item.is_corrupted = Some(Corrupted::default());
        item.is_unmodifiable = true;
    } else {
        return Ok(Skipped);
    }
    Ok(Parsed)
}

fn parse_foil(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.rarity != Some(ItemRarity::Unique) {
        return Ok(ParserSkipped);
    }
    if first_is(section, S.foil_unique) {
        item.is_foil = true;
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_unidentified(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if first_is(section, S.unidentified) {
        item.is_unidentified = true;
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_item_level(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    let prefix = if item.info.ref_name == "Filled Coffin" {
        S.corpse_level
    } else {
        S.item_level
    };
    for line in section {
        if line.starts_with(prefix) {
            item.item_level = Some(js::number(rest(line, prefix)));
            return Ok(Parsed);
        }
    }
    Ok(Skipped)
}

fn parse_talisman_tier(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    let line = first(section)?;
    if line.starts_with(S.talisman_tier) {
        item.talisman_tier = Some(js::number(rest(line, S.talisman_tier)));
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_vaal_gem(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.category != Some(ItemCategory::Gem) {
        return Ok(ParserSkipped);
    }
    if section.len() == 1
        && let Some(info) = lookup(Namespace::Gem, &section[0])
    {
        item.vaal_gem = info.into_iter().next();
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_gem(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.category != Some(ItemCategory::Gem) {
        return Ok(ParserSkipped);
    }
    if let Some(line) = section.get(1)
        && line.starts_with(S.gem_level)
    {
        // "Level: 20 (Max)"
        item.gem_level = Some(js::parse_int(rest(line, S.gem_level)));
        parse_quality_nested(section, item);
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_imbued_gem(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.category != Some(ItemCategory::Gem) {
        return Ok(ParserSkipped);
    }
    if section.len() == 1 {
        let Some((stat, matcher)) = poe_data::stat_by_match_str(&section[0]) else {
            return Ok(Skipped);
        };
        item.new_mods.push(ParsedModifier {
            info: ModifierInfo::of_type(ModifierType::Imbued),
            stats: vec![ParsedStat {
                stat,
                translation: matcher,
                roll: None,
            }],
        });
        item.imbued_gem = true;
        return Ok(Parsed);
    }
    Ok(Skipped)
}

static NOT_DIGIT_OR_SLASH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^0-9/]").expect("valid regex"));

fn parse_stack_size(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.rarity != Some(ItemRarity::Normal)
        && item.category != Some(ItemCategory::Currency)
        && item.category != Some(ItemCategory::DivinationCard)
    {
        return Ok(ParserSkipped);
    }
    let line = first(section)?;
    if line.starts_with(S.stack_size) {
        // Portal Scroll "Stack Size: 2[localized separator]448/40"
        let digits = NOT_DIGIT_OR_SLASH.replace_all(rest(line, S.stack_size), "");
        let mut parts = digits.split('/').map(js::number);
        item.stack_size = Some(StackSize {
            value: parts.next().unwrap_or(f64::NAN),
            max: parts.next(),
        });
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_sockets(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    let line = first(section)?;
    if line.starts_with(S.sockets) {
        let sockets = rest(line, S.sockets).trim_end();
        let shape: String = sockets
            .chars()
            .map(|c| if c == ' ' || c == '-' { c } else { '#' })
            .collect();
        let linked = match shape.as_str() {
            "#-#-#-#-#-#" => Some(6),
            "# #-#-#-#-#" | "#-#-#-#-# #" | "#-#-#-#-#" => Some(5),
            _ => None,
        };
        item.sockets = Some(Sockets {
            linked,
            white: sockets.matches('W').count(),
        });
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_quality_nested(section: &[String], item: &mut ParsedItem) -> bool {
    for line in section {
        if line.starts_with(S.quality) {
            // "Quality: +20% (augmented)"
            item.quality = Some(js::parse_int(rest(line, S.quality)));
            return true;
        }
    }
    false
}

fn parse_memory_strands_nested(section: &[String], item: &mut ParsedItem) -> bool {
    for line in section {
        if line.starts_with(S.memory_strands) {
            item.memory_strands = Some(js::parse_int(rest(line, S.memory_strands)));
            return true;
        }
    }
    false
}

fn parse_armour(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    let mut outcome = Skipped;
    for line in section {
        let props: [(&str, &mut Option<f64>); 5] = [
            (S.armour, &mut item.armour_ar),
            (S.evasion, &mut item.armour_ev),
            (S.energy_shield, &mut item.armour_es),
            (S.tag_ward, &mut item.armour_ward),
            (S.block_chance, &mut item.armour_block),
        ];
        for (prefix, field) in props {
            if line.starts_with(prefix) {
                *field = Some(js::parse_int(rest(line, prefix)));
                outcome = Parsed;
                break;
            }
        }
    }
    if outcome == Parsed {
        parse_quality_nested(section, item);
        parse_memory_strands_nested(section, item);
    }
    Ok(outcome)
}

fn damage_range(text: &str) -> f64 {
    let values: Vec<f64> = text.split('-').map(js::parse_int).collect();
    get_roll_or_minmax_avg(&values)
}

fn parse_weapon(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    let mut outcome = Skipped;
    for line in section {
        if line.starts_with(S.crit_chance) {
            item.weapon_crit = Some(js::parse_float(rest(line, S.crit_chance)));
            outcome = Parsed;
        } else if line.starts_with(S.attack_speed) {
            item.weapon_as = Some(js::parse_float(rest(line, S.attack_speed)));
            outcome = Parsed;
        } else if line.starts_with(S.physical_damage) {
            item.weapon_physical = Some(damage_range(rest(line, S.physical_damage)));
            outcome = Parsed;
        } else if line.starts_with(S.elemental_damage) {
            item.weapon_elemental = Some(
                rest(line, S.elemental_damage)
                    .split(", ")
                    .map(damage_range)
                    .fold(0.0, |sum, x| sum + x),
            );
            outcome = Parsed;
        }
    }
    if outcome == Parsed {
        parse_quality_nested(section, item);
        parse_memory_strands_nested(section, item);
    }
    Ok(outcome)
}

fn parse_accessory(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if !item.category_in(JEWELLERY) && item.category != Some(ItemCategory::Quiver) {
        return Ok(ParserSkipped);
    }
    let mut outcome = Skipped;
    for line in section {
        let Some(text) = line.strip_suffix(VALUE_AUGMENTED) else {
            continue;
        };
        let candidate = StatString {
            string: text.to_owned(),
            unscalable: true,
        };
        if let Some(found) = try_parse_translation(&candidate, ModifierType::Pseudo, None)?
            && found.stat.jewellery_quality.is_some()
        {
            item.quality = Some(found.roll.ok_or(Thrown("quality without roll"))?.value);
            item.new_mods.push(ParsedModifier {
                info: ModifierInfo::of_type(ModifierType::Pseudo),
                stats: vec![found],
            });
            outcome = Parsed;
        }
    }
    if parse_memory_strands_nested(section, item) {
        outcome = Parsed;
    }
    Ok(outcome)
}

fn parse_viscera(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.info.ref_name != "Viscera" {
        return Ok(ParserSkipped);
    }
    if section.len() == 1 {
        let line = section[0].as_str();
        let category = [
            (S.viscera_head, ItemCategory::HeadViscera),
            (S.viscera_lower_limb, ItemCategory::LowerLimbViscera),
            (S.viscera_upper_limb, ItemCategory::UpperLimbViscera),
            (S.viscera_torso, ItemCategory::TorsoViscera),
        ]
        .into_iter()
        .find(|(text, _)| line == *text);
        if let Some((_, category)) = category {
            item.category = Some(category);
        }
        if item.category.is_some() {
            return Ok(Parsed);
        }
    }
    Ok(Skipped)
}

fn stat_mod(
    mod_type: ModifierType,
    stat: poe_data::Stat,
    translation: StatMatcher,
) -> ParsedModifier {
    ParsedModifier {
        info: ModifierInfo::of_type(mod_type),
        stats: vec![ParsedStat {
            stat,
            translation,
            roll: None,
        }],
    }
}

fn parse_logbook_area(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.info.ref_name != "Expedition Logbook" {
        return Ok(ParserSkipped);
    }
    if section.len() < 3 {
        return Ok(Skipped);
    }
    // skip Logbook Area line, parse Faction
    let Some((faction, matcher)) = poe_data::stat_by_match_str(&section[1])
        .filter(|(s, _)| s.stat_ref.starts_with("Has Logbook Faction:"))
    else {
        return Ok(Skipped);
    };
    let mut area_mods = vec![stat_mod(ModifierType::Pseudo, faction, matcher)];
    let (mod_type, lines) = parse_mod_type(&section[2..])?;
    for line in &lines {
        // Area contains an Expedition Boss (#)
        if let Some((stat, matcher)) = poe_data::stat_by_match_str(line)
            && stat.better == StatBetter::NotComparable
        {
            area_mods.push(stat_mod(mod_type, stat, matcher));
        }
    }
    item.logbook_area_mods
        .get_or_insert_with(Vec::new)
        .push(area_mods);
    Ok(Parsed)
}

fn parse_mercenary(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.info.ref_name != "Mercenary Warrant" {
        return Ok(ParserSkipped);
    }
    for line in section {
        if line.starts_with(S.mercenary_level) {
            item.item_level = Some(js::number(rest(line, S.mercenary_level)));
        } else if line.starts_with(S.mercenary_build) {
            let mut build = lookup(Namespace::MercenaryBuild, rest(line, S.mercenary_build))
                .ok_or(Thrown("Unknown Mercenary Build."))?;
            if let Some(serde_json::Value::String(r)) = &build[0].mercenary_build {
                build = poe_data::item_by_ref(Namespace::MercenaryBuild, r)
                    .filter(|v| !v.is_empty())
                    .ok_or(Thrown("Unknown Mercenary Build."))?;
            }
            item.mercenary_build = build.into_iter().next();
        }
    }
    Ok(if item.mercenary_build.is_some() {
        Parsed
    } else {
        Skipped
    })
}

fn parse_mercenary_gems(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.info.ref_name != "Mercenary Warrant" {
        return Ok(ParserSkipped);
    }
    let head = first(section)?;
    let parse = |s: &str| {
        try_parse_translation(
            &StatString {
                string: s.to_owned(),
                unscalable: true,
            },
            ModifierType::Pseudo,
            Some(ItemCategory::MercenaryWarrant),
        )
    };
    let Some(skill) = parse(head)? else {
        return Ok(Skipped);
    };
    let mut group = vec![skill];
    for line in &section[1..] {
        let support = parse(line)?;
        let unknown = match &support {
            None => true,
            Some(s) => {
                let merc = s
                    .stat
                    .mercenary
                    .as_ref()
                    .ok_or(Thrown("not a mercenary stat"))?;
                let synthetic = merc.get("syntheticFamily").is_some_and(json_truthy);
                synthetic && merc.get("tier").and_then(serde_json::Value::as_f64) != Some(3.0)
            }
        };
        if let Some(s) = support {
            group.push(s);
        }
        if unknown {
            item.unknown_modifiers.push(UnknownModifier {
                text: format!("{line} [{head}]"),
                mod_type: ModifierType::Pseudo,
            });
        }
    }
    item.mercenary_skills
        .get_or_insert_with(Vec::new)
        .push(group);
    Ok(Parsed)
}

fn json_truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().is_some_and(js::truthy),
        serde_json::Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn parse_modifiers(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.rarity.is_none() && item.info.ref_name != "Viscera" {
        return Ok(ParserSkipped);
    }
    let recognized = section
        .iter()
        .find(|l| l.ends_with(ENCHANT_LINE) || l.ends_with(SCOURGE_LINE) || is_mod_info_line(l));
    let Some(recognized) = recognized else {
        return Ok(Skipped);
    };
    if is_mod_info_line(recognized) {
        for (mod_line, stat_lines) in group_lines_by_mod(section) {
            let mut info = parse_mod_info_line(mod_line)?;
            if let Some(l) = stat_lines.first()
                && (l == S.veiled_prefix || l == S.veiled_suffix)
            {
                info.mod_type = ModifierType::Veiled;
                item.is_veiled = true;
            }
            parse_stats_from_mod(&stat_lines, item, info)?;
        }
    } else {
        let (mod_type, lines) = parse_mod_type(section)?;
        parse_stats_from_mod(&lines, item, ModifierInfo::of_type(mod_type))?;
    }
    Ok(Parsed)
}

fn parse_mirrored(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if first_is(section, S.mirrored) {
        item.is_mirrored = true;
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_split(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if section.len() == 1 && section[0] == S.split {
        item.is_split = true;
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_flask(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.category != Some(ItemCategory::Flask) {
        return Ok(ParserSkipped);
    }
    // "consumes" flask buffs so they are not recognized as modifiers
    if section.iter().any(|l| S.flask_charges.is_match(l)) {
        parse_quality_nested(section, item);
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_tincture(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.category != Some(ItemCategory::Tincture) {
        return Ok(ParserSkipped);
    }
    Ok(if parse_quality_nested(section, item) {
        Parsed
    } else {
        Skipped
    })
}

fn parse_sentinel_charge(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.category != Some(ItemCategory::Sentinel) {
        return Ok(ParserSkipped);
    }
    if section.len() == 1 && section[0].starts_with(S.sentinel_charge) {
        item.sentinel_charge = Some(js::parse_int(rest(&section[0], S.sentinel_charge)));
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_facetors_lens(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.info.ref_name != "Facetor's Lens" {
        return Ok(ParserSkipped);
    }
    if section.len() == 1 && section[0].starts_with(S.stored_experience) {
        let digits: String = rest(&section[0], S.stored_experience)
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        item.stored_experience = Some(js::number(&digits));
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_scrying_orb(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.info.ref_name != "Scrying Orb" {
        return Ok(ParserSkipped);
    }
    if section.len() == 1 && section[0].starts_with(S.map_area) {
        let area = lookup(Namespace::Area, rest(&section[0], S.map_area))
            .ok_or(Thrown("Unknown Area name."))?;
        item.map_area = area.into_iter().next();
        return Ok(Parsed);
    }
    Ok(Skipped)
}

/// Removes the Eldritch lines appended to the last-ish section.
fn parse_eldritch_item(section: &mut Vec<String>) {
    while section
        .last()
        .is_some_and(|l| l == S.item_eater || l == S.item_exarch)
    {
        section.pop();
    }
}

fn parse_synthesised(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if section.len() == 1 && section[0] == S.section_synthesised {
        item.is_synthesised = true;
        let target = match &mut item.base_type {
            Some(b) if !b.is_empty() => b,
            _ => &mut item.name,
        };
        let inner = S
            .item_synthesised
            .captures(target)
            .and_then(|c| c.get(1))
            .ok_or(Thrown("not a synthesised name"))?
            .as_str()
            .to_owned();
        *target = inner;
        return Ok(Parsed);
    }
    Ok(Skipped)
}

fn parse_superior(item: &mut ParsedItem) -> Result<(), Fail> {
    let applies = match item.rarity {
        Some(ItemRarity::Normal) => true,
        Some(_) => item.is_unidentified,
        None => false,
    };
    if applies && let Some(inner) = S.item_superior.captures(&item.name).and_then(|c| c.get(1)) {
        item.name = inner.as_str().to_owned();
    }
    Ok(())
}

fn parse_foulborn(item: &mut ParsedItem) -> Result<(), Fail> {
    if item.rarity != Some(ItemRarity::Unique) || item.is_unidentified {
        return Ok(());
    }
    if let Some(inner) = S.foulborn_name.captures(&item.name).and_then(|c| c.get(1)) {
        item.name = inner.as_str().to_owned();
        item.is_foulborn = true;
    }
    Ok(())
}

fn parse_vestigial(item: &mut ParsedItem) -> Result<(), Fail> {
    if item.rarity != Some(ItemRarity::Unique) {
        return Ok(());
    }
    let Some(base) = item.base_type.as_mut().filter(|b| !b.is_empty()) else {
        return Ok(());
    };
    if let Some(inner) = S.vestigial_name.captures(base).and_then(|c| c.get(1)) {
        *base = inner.as_str().to_owned();
        item.is_vestigial = true;
    }
    Ok(())
}

fn parse_category_by_help_text(
    section: &[String],
    item: &mut ParsedItem,
) -> Result<Outcome, Thrown> {
    if first_is(section, S.beast_help) {
        item.category = Some(ItemCategory::CapturedBeast);
    } else if first_is(section, S.metamorph_help) {
        item.category = Some(ItemCategory::MetamorphSample);
    } else if first_is(section, S.voidstone_help) {
        item.category = Some(ItemCategory::Voidstone);
    } else if first_is(section, S.viscera_help) {
        "Viscera".clone_into(&mut item.name);
    } else {
        return Ok(Skipped);
    }
    Ok(Parsed)
}

fn parse_heist_contract(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.category != Some(ItemCategory::HeistContract) {
        return Ok(ParserSkipped);
    }
    if !parse_area_level_nested(section, item) {
        return Ok(Skipped);
    }
    let mut contract = HeistContract::default();
    for line in section {
        if let Some(m) = S.heist_contract_job.captures(line) {
            let job = m.name("job").map_or("", |j| j.as_str());
            let jobs = [
                (S.heist_job_lockpicking, "Lockpicking"),
                (S.heist_job_bruteforce, "Brute Force"),
                (S.heist_job_perception, "Perception"),
                (S.heist_job_demolition, "Demolition"),
                (S.heist_job_counterthaumaturgy, "Counter-Thaumaturgy"),
                (S.heist_job_trapdisarmament, "Trap Disarmament"),
                (S.heist_job_agility, "Agility"),
                (S.heist_job_deception, "Deception"),
                (S.heist_job_engineering, "Engineering"),
            ];
            if let Some((_, name)) = jobs.iter().find(|(text, _)| *text == job) {
                contract.required_job = Some(name);
            }
            contract.job_level = Some(m.name("level").map_or(f64::NAN, |l| js::number(l.as_str())));
            continue;
        }
        if let Some(m) = S.heist_contract_target.captures(line)
            && m.get(1)
                .is_some_and(|t| t.as_str() == S.heist_target_priceless)
        {
            contract.target_value = Some("Priceless");
        }
    }
    item.heist_contract = Some(contract);
    Ok(Parsed)
}

fn parse_heist_blueprint(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.category != Some(ItemCategory::HeistBlueprint) {
        return Ok(ParserSkipped);
    }
    if !parse_area_level_nested(section, item) {
        return Ok(Skipped);
    }
    let mut blueprint = HeistBlueprint::default();
    for line in section {
        if line.starts_with(S.heist_blueprint_target) {
            let target = rest(line, S.heist_blueprint_target);
            let targets = [
                (S.heist_blueprint_enchants, "Enchants"),
                (S.heist_blueprint_gems, "Gems"),
                (S.heist_blueprint_replicas, "Replicas"),
                (S.heist_blueprint_trinkets, "Trinkets"),
            ];
            if let Some((_, name)) = targets.iter().find(|(text, _)| *text == target) {
                blueprint.target = Some(name);
            }
        } else if line.starts_with(S.heist_wings_revealed) {
            let mut parts = rest(line, S.heist_wings_revealed).split('/');
            blueprint.wings_revealed = Some(parts.next().map_or(f64::NAN, js::parse_int));
            blueprint.wings_total = Some(parts.next().map_or(f64::NAN, js::parse_int));
        }
    }
    item.heist_blueprint = Some(blueprint);
    Ok(Parsed)
}

fn parse_chart(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.category != Some(ItemCategory::Chart) {
        return Ok(ParserSkipped);
    }
    if !parse_area_level_nested(section, item) {
        return Ok(Skipped);
    }
    let area = lookup(Namespace::Area, first(section)?).ok_or(Thrown("Unknown Area name."))?;
    item.map_area = area.into_iter().next();
    for line in section {
        if parse_area_prop_nested(line, item) {
            // line parsed
        } else if line.starts_with(S.chart_sulphur) {
            item.chart_sulphur = Some(js::parse_int(rest(line, S.chart_sulphur)));
        }
    }
    Ok(Parsed)
}

fn parse_area_level_nested(section: &[String], item: &mut ParsedItem) -> bool {
    for line in section {
        if line.starts_with(S.area_level) {
            item.area_level = Some(js::number(rest(line, S.area_level)));
            return true;
        }
    }
    false
}

fn parse_area_level(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if ![
        "Chronicle of Atzoatl",
        "Expedition Logbook",
        "Mirrored Tablet",
        "Forbidden Tome",
    ]
    .contains(&item.info.ref_name.as_str())
    {
        return Ok(ParserSkipped);
    }
    Ok(if parse_area_level_nested(section, item) {
        Parsed
    } else {
        Skipped
    })
}

fn parse_atzoatl_rooms(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.info.ref_name != "Chronicle of Atzoatl" {
        return Ok(ParserSkipped);
    }
    if !first_is(section, S.incursion_open) {
        return Ok(Skipped);
    }
    // IncursionRoom: Open = 1, Obstructed = 2
    let mut obstructed = false;
    for line in &section[1..] {
        if line == S.incursion_obstructed {
            obstructed = true;
            continue;
        }
        let state = if obstructed { 2.0 } else { 1.0 };
        if let Some((stat, matcher)) = poe_data::stat_by_match_str(line) {
            let string = if obstructed {
                format!("{} {}", S.incursion_obstructed, matcher.string)
            } else {
                matcher.string
            };
            item.new_mods.push(ParsedModifier {
                info: ModifierInfo::of_type(ModifierType::Pseudo),
                stats: vec![ParsedStat {
                    stat,
                    translation: StatMatcher {
                        string,
                        advanced: None,
                        negate: false,
                        value: None,
                    },
                    roll: Some(Roll {
                        unscalable: true,
                        generation: None,
                        dp: false,
                        value: state,
                        min: state,
                        max: state,
                    }),
                }],
            });
        } else {
            item.unknown_modifiers.push(UnknownModifier {
                text: line.clone(),
                mod_type: ModifierType::Pseudo,
            });
        }
    }
    Ok(Parsed)
}

fn parse_mirrored_tablet(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.info.ref_name != "Mirrored Tablet" {
        return Ok(ParserSkipped);
    }
    if section.len() < 8 {
        return Ok(Skipped);
    }
    for line in section {
        let candidate = StatString {
            string: line.clone(),
            unscalable: true,
        };
        if let Some(found) = try_parse_translation(&candidate, ModifierType::Pseudo, None)? {
            item.new_mods.push(ParsedModifier {
                info: ModifierInfo::of_type(ModifierType::Pseudo),
                stats: vec![found],
            });
        } else {
            item.unknown_modifiers.push(UnknownModifier {
                text: line.clone(),
                mod_type: ModifierType::Pseudo,
            });
        }
    }
    Ok(Parsed)
}

fn parse_filled_coffin(section: &[String], item: &mut ParsedItem) -> Result<Outcome, Thrown> {
    if item.info.ref_name != "Filled Coffin" {
        return Ok(ParserSkipped);
    }
    if !section.iter().any(|l| l.ends_with(IMPLICIT_LINE)) {
        return Ok(Skipped);
    }
    let (_, lines) = parse_mod_type(section)?;
    parse_stats_from_mod(
        &lines,
        item,
        ModifierInfo::of_type(ModifierType::Necropolis),
    )?;
    Ok(Parsed)
}

static MARKUP_SET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<<set:.+?>>").expect("valid regex"));
static MARKUP_IF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<(if:.+?|elif:.+?|else)>\{(.+?)\}").expect("valid regex"));

/// `markupConditionParser`: ignores `<<set:__>>`, keeps the first `<if:__>{...}` branch.
fn markup_condition_parser(text: &str) -> String {
    let text = MARKUP_SET.replace_all(text, "");
    MARKUP_IF
        .replace_all(&text, |c: &regex::Captures| {
            if c[1].starts_with("if:") {
                c[2].to_owned()
            } else {
                String::new()
            }
        })
        .into_owned()
}

fn parse_stats_from_mod(
    lines: &[String],
    item: &mut ParsedItem,
    info: ModifierInfo,
) -> Result<(), Thrown> {
    let mut modifier = ParsedModifier {
        info,
        stats: Vec::new(),
    };
    if modifier.info.mod_type == ModifierType::Veiled {
        let name = modifier
            .info
            .name
            .clone()
            .ok_or(Thrown("veiled mod without name"))?;
        if let Some((stat, matcher)) = poe_data::stat_by_match_str(&name) {
            modifier.stats.push(ParsedStat {
                stat,
                translation: matcher,
                roll: None,
            });
        } else {
            item.unknown_modifiers.push(UnknownModifier {
                text: name,
                mod_type: modifier.info.mod_type,
            });
        }
        item.new_mods.push(modifier);
        return Ok(());
    }

    let category = item.category;
    let mod_type = modifier.info.mod_type;
    let not_parsed = lines_to_stat_strings(lines, |candidate| {
        Ok(
            match try_parse_translation(candidate, mod_type, category)? {
                Some(stat) => {
                    modifier.stats.push(stat);
                    true
                }
                None => false,
            },
        )
    })?;
    item.new_mods.push(modifier);
    item.unknown_modifiers.extend(
        not_parsed
            .into_iter()
            .map(|text| UnknownModifier { text, mod_type }),
    );
    Ok(())
}

fn augment_modifiers(item: &mut ParsedItem) -> Result<(), Fail> {
    let mirrored_jewellery = item.rarity == Some(ItemRarity::Rare)
        && item.is_mirrored
        && matches!(
            item.category,
            Some(ItemCategory::Ring | ItemCategory::Amulet)
        );
    let volatile = item.rarity == Some(ItemRarity::Unique) && item.is_corrupted.is_some();
    for m in &mut item.new_mods {
        if item.is_synthesised && m.info.mod_type == ModifierType::Implicit {
            m.info.mechanic.get_or_insert(ModifierMechanic::Synthesised);
        }
        for stat in &mut m.stats {
            let Some(roll) = &mut stat.roll else { continue };
            if roll.generation != Some(RollGeneration::Legacy) || roll.unscalable {
                continue;
            }
            if volatile {
                roll.generation = Some(RollGeneration::Volatile);
            } else if mirrored_jewellery {
                roll.generation = Some(RollGeneration::Reflecting);
            }
        }
    }
    Ok(())
}

fn transform_to_legacy_modifiers(item: &mut ParsedItem) -> Result<(), Fail> {
    item.stats_by_type = sum_stats_by_mod_type(&item.new_mods);
    Ok(())
}

fn calc_base_percentile(item: &mut ParsedItem) -> Result<(), Fail> {
    let info = item
        .unique_base
        .as_ref()
        .and_then(|b| b.armour.clone())
        .or_else(|| item.info.armour.clone());
    let Some(info) = info else { return Ok(()) };
    // Base percentile is the same for all defences. Using `AR/EV -> ES -> WARD` order to
    // improve accuracy of calculation (larger rolls = more precise).
    let truthy = |v: Option<f64>| v.filter(|v| js::truthy(*v));
    let pick = if let (Some(v), Some(b)) = (truthy(item.armour_ar), info.ar) {
        Some((v, b, calc_q20::ARMOUR))
    } else if let (Some(v), Some(b)) = (truthy(item.armour_ev), info.ev) {
        Some((v, b, calc_q20::EVASION))
    } else if let (Some(v), Some(b)) = (truthy(item.armour_es), info.es) {
        Some((v, b, calc_q20::ENERGY_SHIELD))
    } else if let (Some(v), Some(b)) = (truthy(item.armour_ward), info.ward) {
        Some((v, b, calc_q20::WARD))
    } else {
        None
    };
    if let Some((value, bounds, stats)) = pick {
        item.base_percentile = Some(calc_prop_percentile(value, bounds, stats, item)?);
    }
    Ok(())
}

fn calc_disenchant_dust(item: &mut ParsedItem) -> Result<(), Fail> {
    let Some(value) = item
        .info
        .unique
        .as_ref()
        .and_then(|u| u.disenchant_value)
        .filter(|v| js::truthy(*v))
    else {
        return Ok(());
    };
    let mut factors = 0.0;
    // +50% per Influence Type
    factors += 50.0 * f64::from(u32::try_from(item.influences.len()).unwrap_or(0));
    // +2% per 1% Item Quality
    if let Some(q) = item.quality.filter(|q| js::truthy(*q)) {
        factors += q * 2.0;
    }
    // +50% per Corruption Implicit
    if item.is_corrupted.is_some() {
        for m in &item.new_mods {
            if m.info.mechanic == Some(ModifierMechanic::Corruption) {
                factors += 50.0;
            }
        }
    }
    let ilvl = item.item_level.unwrap_or(f64::NAN);
    let factors_multi = (factors + 100.0) / 100.0;
    let term1 = 50.0; // ilvl 46 and below
    let clamped = js::min(js::max(ilvl, 46.0), 68.0);
    let term2 = 2.0 * (clamped - 46.0); // ilvl 47 to 68
    let term3 = (3.0 * (clamped - 46.0) / 11.0).floor(); // ilvl 47 to 68
    let term4 = 25.0 * (js::min(js::max(ilvl, 68.0), 84.0) - 68.0); // ilvl 69 to 84
    let total_multi = 5.0 * (term1 + term2 + term3 + term4) * factors_multi;
    item.dust_equivalent = Some((value * total_multi).floor());
    Ok(())
}
