//! Roll rounding, port of `renderer/src/web/price-check/filters/util.ts`.

/// Decimal places: a fixed number, or chosen from the value when `dp` is a flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dp {
    Places(i32),
    Flag(bool),
}

fn decimal_places(value: f64, dp: Dp) -> i32 {
    match dp {
        Dp::Places(n) => n,
        Dp::Flag(false) => 0,
        Dp::Flag(true) if value.abs() >= 10.0 => 0,
        Dp::Flag(true) if value.abs() < 2.3 => 2,
        Dp::Flag(true) => 1,
    }
}

/// `roundRoll`.
#[must_use]
pub fn round_roll(value: f64, dp: bool) -> f64 {
    let rounding = 10f64.powi(decimal_places(value, Dp::Flag(dp)));
    (value * rounding).trunc() / rounding
}

/// `Math.floor` or `Math.ceil`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    Floor,
    Ceil,
}

impl Rounding {
    fn apply(self, x: f64) -> f64 {
        match self {
            Self::Floor => x.floor(),
            Self::Ceil => x.ceil(),
        }
    }
}

/// `percentRoll`.
#[must_use]
pub fn percent_roll(value: f64, p: f64, method: Rounding, dp: Dp) -> f64 {
    let res = value + value.abs() * p / 100.0;
    let rounding = 10f64.powi(decimal_places(value, dp));
    method.apply((res + f64::EPSILON) * rounding) / rounding
}

/// `percentRollDelta`.
#[must_use]
pub fn percent_roll_delta(value: f64, delta: f64, p: f64, method: Rounding, dp: bool) -> f64 {
    let res = value + delta * p / 100.0;
    let rounding = 10f64.powi(decimal_places(value, Dp::Flag(dp)));
    method.apply((res + f64::EPSILON) * rounding) / rounding
}
