//! Port of `filters/pseudo/anointments.ts`.

use crate::filters::types::StatFilter;
use poe_parser::modifiers::{ModifierType, StatCalculated};
use poe_parser::{ParsedItem, js};

const OILS: &[&str] = &[
    "Prismatic Oil",
    "Clear Oil",
    "Sepia Oil",
    "Amber Oil",
    "Verdant Oil",
    "Teal Oil",
    "Azure Oil",
    "Indigo Oil",
    "Violet Oil",
    "Crimson Oil",
    "Black Oil",
    "Opalescent Oil",
    "Silver Oil",
    "Golden Oil",
];

/// `decodeOils`: the oils of an anointment, most valuable first.
#[must_use]
pub fn decode_oils(calc: &StatCalculated) -> Option<Vec<String>> {
    if calc.mod_type != ModifierType::Enchant {
        return None;
    }
    let anointments = calc.stat.anointments.as_ref()?;
    let encoded = if anointments.len() == 1 {
        Some(&anointments[0].oils)
    } else {
        let roll = calc
            .sources
            .first()
            .and_then(|s| s.stat.roll)
            .map(|r| r.value);
        #[allow(clippy::float_cmp, reason = "APT compares the rolls exactly")]
        anointments
            .iter()
            .find(|a| Some(a.roll) == roll)
            .map(|a| &a.oils)
    }?;
    if encoded.is_empty() {
        return None;
    }
    let mut idx: Vec<f64> = encoded.split(',').map(js::number).collect();
    // [Golden Oil ... Clear Oil]
    idx.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    Some(
        idx.into_iter()
            .filter_map(|i| {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "oil indexes"
                )]
                OILS.get(i as usize).map(|s| (*s).to_owned())
            })
            .collect(),
    )
}

/// `applyAnointmentRules`.
pub fn apply_anointment_rules(filters: &mut [StatFilter], item: &ParsedItem) {
    let Some(anointment) = filters.iter_mut().find(|f| f.oils.is_some()) else {
        return;
    };
    if item.talisman_tier.is_some_and(js::truthy) {
        anointment.disabled = false;
    } else if item.is_corrupted.is_none() && !item.is_mirrored {
        let best = anointment
            .oils
            .as_ref()
            .and_then(|o| o.first())
            .map(String::as_str);
        if best != Some("Golden Oil") && best != Some("Silver Oil") {
            anointment.hidden = Some("filters.hide_anointment".to_owned());
            anointment.disabled = true;
        }
    }
}
