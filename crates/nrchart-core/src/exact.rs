//! Source angles in arc-seconds. Normalized decimal digits sort lexicographically.

use std::cmp::Ordering;

#[derive(Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct Angle {
    seconds: u32,
    fraction: Vec<u8>,
}

impl Angle {
    /// Validated degrees, degrees:minutes or degrees:minutes:seconds.
    /// Only the last component can have a fraction.
    pub(crate) fn new(text: &str, offset_degrees: u32) -> Self {
        let mut seconds = offset_degrees * 3600;
        let mut fraction = Vec::new();
        for (part, scale) in text.split(':').zip([3600, 60, 1]) {
            let (whole, digits) = part.split_once('.').unwrap_or((part, ""));
            seconds += whole.parse::<u32>().unwrap() * scale;
            let mut carry = 0;
            for digit in digits.bytes().rev() {
                let product = u32::from(digit - b'0') * scale + carry;
                fraction.push((product % 10) as u8);
                carry = product / 10;
            }
            seconds += carry;
        }
        fraction.reverse();
        while fraction.last() == Some(&0) {
            fraction.pop();
        }
        Self { seconds, fraction }
    }

    pub(crate) fn follows(&self, prior: &Self, origin: &Self) -> bool {
        (self < origin, self) > (prior < origin, prior)
    }

    pub(crate) fn within_orb(&self, other: &Self, angle: u16, orb: u16) -> bool {
        let (low, high) = (self.min(other), self.max(other));
        // Compare high - low to an integral degree limit without subtracting
        // the fractions. Test the direct and wrapped intervals symmetrically.
        let compare = |limit: u16| {
            high.seconds
                .cmp(&(low.seconds + u32::from(limit) * 3600))
                .then_with(|| high.fraction.cmp(&low.fraction))
        };
        let lower = angle.saturating_sub(orb);
        let upper = (angle + orb).min(180);
        let inside = |a, b| compare(a) != Ordering::Less && compare(b) != Ordering::Greater;
        inside(lower, upper) || inside(360 - upper, 360 - lower)
    }
}

#[cfg(test)]
mod tests {
    use super::Angle;

    #[test]
    fn normalizes_fractional_components() {
        let value = Angle::new("30.060125", 0);
        assert_eq!(value, Angle::new("0:3.60750", 30));
        assert_eq!(value, Angle::new("0:3:36.450", 30));
    }

    #[test]
    fn distinguishes_both_wrapped_limits_beyond_float_precision() {
        let start = Angle::new("359.00000000000000000001", 0);
        for (text, valid) in [
            ("26", false),
            ("26.00000000000000000001", true),
            ("32.00000000000000000001", true),
            ("32.00000000000000000002", false),
        ] {
            let end = Angle::new(text, 0);
            assert_eq!(start.within_orb(&end, 30, 3), valid);
            assert_eq!(end.within_orb(&start, 30, 3), valid);
        }
    }
}
