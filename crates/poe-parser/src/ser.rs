//! Serialisation of database records by reference: a `BaseType` as `NAMESPACE::refName`, a
//! `Stat` as its `ref` and a matcher as its string. Used to compare results with APT's.

use poe_data::{BaseType, Stat, StatMatcher};
use serde::Serializer;

fn key(base: &BaseType) -> String {
    format!("{}::{}", base.namespace.as_str(), base.ref_name)
}

pub fn base<S: Serializer>(base: &BaseType, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&key(base))
}

#[allow(clippy::ref_option, reason = "serde's serialize_with signature")]
pub fn opt_base<S: Serializer>(base: &Option<BaseType>, s: S) -> Result<S::Ok, S::Error> {
    match base {
        Some(b) => s.serialize_str(&key(b)),
        None => s.serialize_none(),
    }
}

pub fn bases<S: Serializer>(bases: &[BaseType], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(bases.iter().map(key))
}

pub fn stat<S: Serializer>(stat: &Stat, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&stat.stat_ref)
}

pub fn matcher<S: Serializer>(matcher: &StatMatcher, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&matcher.string)
}
