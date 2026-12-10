//! Trade leagues, port of `renderer/src/web/background/Leagues.ts`.

use serde::Deserialize;

/// The league list of the trade site.
pub const LEAGUES_URL: &str = "https://www.pathofexile.com/api/leagues?type=main&realm=pc";

/// `PERMANENT_SC` and `PERMANENT_HC`.
const PERMANENT_HC: &[&str] = &["Hardcore", "專家模式"];

/// `ApiLeague`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ApiLeague {
    pub id: String,
    #[serde(default)]
    pub event: Option<bool>,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Rule {
    pub id: String,
}

/// `League`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct League {
    pub id: String,
    pub is_popular: bool,
}

/// `load`: the leagues one can trade in, without permanent hardcore, SSF and Ruthless.
#[must_use]
pub fn trade_leagues(leagues: &[ApiLeague]) -> Vec<League> {
    leagues
        .iter()
        .filter(|l| {
            !PERMANENT_HC.contains(&l.id.as_str())
                && !l
                    .rules
                    .iter()
                    .any(|r| r.id == "NoParties" || (r.id == "HardMode" && l.event != Some(true)))
        })
        .map(|l| League {
            id: l.id.clone(),
            is_popular: true,
        })
        .collect()
}

/// `isPrivateLeague`.
#[must_use]
pub fn is_private_league(id: &str) -> bool {
    if id.contains("Ruthless") {
        return true;
    }
    // `/\(PL\d+\)$/`
    id.strip_suffix(')')
        .and_then(|s| s.rsplit_once("(PL"))
        .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The league to use after loading the list: the selected one while alive (or private), else
/// the challenge league, else Standard.
#[must_use]
pub fn select(leagues: &[League], selected: Option<&str>) -> Option<String> {
    if let Some(id) = selected
        && (leagues.iter().any(|l| l.id == id) || is_private_league(id))
    {
        return Some(id.to_owned());
    }
    leagues
        .get(1)
        .or_else(|| leagues.first())
        .map(|l| l.id.clone())
}

/// `selected.isPopular`: poe.ninja only has prices for listed public leagues.
#[must_use]
pub fn is_popular(leagues: &[League], id: &str) -> bool {
    !is_private_league(id) && leagues.iter().any(|l| l.id == id && l.is_popular)
}
