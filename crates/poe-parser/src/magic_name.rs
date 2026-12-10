//! Base type of a magic item, port of `renderer/src/parser/magic-name.ts`.

use poe_data::Namespace;

/// `magicBasetype`: the longest run of words of `name` that is a craftable base type.
#[must_use]
pub fn magic_basetype(name: &str) -> Option<String> {
    // Chinese and Japanese don't use spaces to separate words, so fallback to characters
    let (words, separator): (Vec<String>, &str) = if name.contains(' ') {
        (name.split(' ').map(str::to_owned).collect(), " ")
    } else {
        (name.chars().map(String::from).collect(), "")
    };

    let mut found: Vec<String> = Vec::new();
    for start in 0..words.len() {
        for end in start + 1..=words.len() {
            let candidate = words[start..end].join(separator);
            let craftable = poe_data::item_by_translated(Namespace::Item, &candidate)
                .is_some_and(|items| items.first().is_some_and(|i| i.craftable.is_some()));
            if craftable {
                found.push(candidate);
            }
        }
    }
    // stable sort, longest first
    found.sort_by_key(|n| std::cmp::Reverse(n.encode_utf16().count()));
    found.into_iter().next()
}
