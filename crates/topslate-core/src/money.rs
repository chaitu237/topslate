//! Money, as whole millionths of a US dollar. Never a float.

use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Sub, SubAssign};

use serde::{Deserialize, Serialize};

/// An amount in millionths of a US dollar. Prices per image or per second
/// are often fractions of a cent, so cents are too coarse.
#[derive(
    Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Micros(pub i64);

impl Micros {
    pub const ZERO: Micros = Micros(0);

    /// Reads an amount such as `0.0504`, `2` or `$1.50`. Refuses negative
    /// amounts and more than six decimal places.
    pub fn from_dollars(text: &str) -> Option<Micros> {
        let text = text.trim();
        let text = text.strip_prefix('$').unwrap_or(text);
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
        if whole.is_empty() || !digits(whole) || !digits(fraction) || fraction.len() > 6 {
            return None;
        }
        let whole: i64 = whole.parse().ok()?;
        let fraction: i64 = format!("{fraction:0<6}").parse().ok()?;
        whole
            .checked_mul(1_000_000)?
            .checked_add(fraction)
            .map(Micros)
    }
}

impl fmt::Display for Micros {
    /// Dollars with two decimals, or four when the amount needs them.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let amount = self.0.unsigned_abs();
        // Round half up to a ten-thousandth of a dollar.
        let ten_thousandths = (amount + 50) / 100;
        let (whole, part) = (ten_thousandths / 10_000, ten_thousandths % 10_000);
        if amount > 0 && ten_thousandths == 0 {
            write!(f, "{sign}$0.0001")
        } else if part % 100 == 0 {
            write!(f, "{sign}${whole}.{:02}", part / 100)
        } else {
            write!(f, "{sign}${whole}.{part:04}")
        }
    }
}

impl Add for Micros {
    type Output = Micros;
    fn add(self, rhs: Micros) -> Micros {
        Micros(self.0.saturating_add(rhs.0))
    }
}

impl AddAssign for Micros {
    fn add_assign(&mut self, rhs: Micros) {
        *self = *self + rhs;
    }
}

impl Sub for Micros {
    type Output = Micros;
    fn sub(self, rhs: Micros) -> Micros {
        Micros(self.0.saturating_sub(rhs.0))
    }
}

impl SubAssign for Micros {
    fn sub_assign(&mut self, rhs: Micros) {
        *self = *self - rhs;
    }
}

impl Sum for Micros {
    fn sum<I: Iterator<Item = Micros>>(iter: I) -> Micros {
        iter.fold(Micros::ZERO, Add::add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_parses_and_prints() {
        assert_eq!(Micros::from_dollars("0.0504"), Some(Micros(50_400)));
        assert_eq!(Micros::from_dollars("$2"), Some(Micros(2_000_000)));
        assert_eq!(Micros::from_dollars(" 1.5 "), Some(Micros(1_500_000)));
        assert_eq!(Micros::from_dollars("1.2345678"), None);
        assert_eq!(Micros::from_dollars("-1"), None);
        assert_eq!(Micros::from_dollars(""), None);
        assert_eq!(Micros::from_dollars("1.2.3"), None);
        assert_eq!(Micros::from_dollars("abc"), None);
        assert_eq!(Micros(50_400).to_string(), "$0.0504");
        assert_eq!(Micros(12_000_000).to_string(), "$12.00");
        assert_eq!(Micros(750_000).to_string(), "$0.75");
        assert_eq!(Micros(1).to_string(), "$0.0001");
        assert_eq!(Micros::ZERO.to_string(), "$0.00");
    }

    #[test]
    fn money_adds_and_sums() {
        let total: Micros = [Micros(1), Micros(2), Micros(3)].into_iter().sum();
        assert_eq!(total, Micros(6));
        assert_eq!(Micros(5) + Micros(7), Micros(12));
        assert!(Micros(5) < Micros(7));
        assert_eq!(serde_json::to_string(&Micros(42)).unwrap(), "42");
    }
}
