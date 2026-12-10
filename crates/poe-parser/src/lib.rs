//! Port of the Awakened PoE Trade item parser (`renderer/src/parser/`): turns the text of an item
//! copied in game into a [`ParsedItem`], with the same results as APT.

pub mod calc_q20;
pub mod item;
pub mod js;
pub mod magic_name;
pub mod modifiers;
pub mod parser;
mod ser;
pub mod stat_translations;

pub use item::{ItemCategory, ItemInfluence, ItemRarity, ParsedItem};
pub use parser::{ParseError, parse_clipboard};

/// An exception APT's code would throw; `parseClipboard` turns it into `item.parse_error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thrown(pub &'static str);
