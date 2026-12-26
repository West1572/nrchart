//! Source angles in arc-seconds. Normalized decimal digits sort lexicographically.

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct Angle {
    seconds: u32,
    fraction: Vec<u8>,
}

impl Angle {
    pub(crate) fn degrees(value: u16) -> Self {
        Self {
            seconds: u32::from(value) * 3600,
            fraction: Vec::new(),
        }
    }

    pub(crate) fn minutes(value: u32) -> Self {
        Self {
            seconds: value * 60,
            fraction: Vec::new(),
        }
    }

    pub(crate) fn whole_minutes(&self) -> u32 {
        self.seconds / 60
    }

    pub(crate) fn decimal(&self) -> String {
        let mut s = self.seconds.to_string();
        if !self.fraction.is_empty() {
            s.push('.');
            s.extend(self.fraction.iter().map(|d| char::from(b'0' + d)));
        }
        s
    }

    pub(crate) fn components(parts: &[&str], offset: u32) -> Option<Self> {
        let mut seconds = offset.checked_mul(3600)?;
        let mut fraction = Vec::new();
        for (part, scale) in parts.iter().zip([3600, 60, 1]) {
            let (whole, digits) = part.split_once('.').unwrap_or((part, ""));
            seconds = seconds.checked_add(whole.parse::<u32>().ok()?.checked_mul(scale)?)?;
            let mut carry = 0;
            for digit in digits.bytes().rev() {
                let product = char::from(digit).to_digit(10)? * scale + carry;
                fraction.push((product % 10) as u8);
                carry = product / 10;
            }
            seconds = seconds.checked_add(carry)?;
        }
        fraction.reverse();
        while fraction.last() == Some(&0) {
            fraction.pop();
        }
        Some(Self { seconds, fraction })
    }

    #[cfg(test)]
    pub(crate) fn new(text: &str, offset: u32) -> Self {
        Self::components(&text.split(':').collect::<Vec<_>>(), offset).unwrap()
    }

    pub(crate) fn follows(&self, prior: &Self, origin: &Self) -> bool {
        (self < origin, self) > (prior < origin, prior)
    }

    pub(crate) fn opposite(&self) -> Self {
        Self {
            seconds: (self.seconds + 180 * 3600) % (360 * 3600),
            fraction: self.fraction.clone(),
        }
    }

    pub(crate) fn difference(&self, other: &Self) -> Self {
        let (low, high) = (self.min(other), self.max(other));
        let mut fraction = vec![0; low.fraction.len().max(high.fraction.len())];
        let mut borrow = 0;
        for (i, digit) in fraction.iter_mut().enumerate().rev() {
            let at = |a: &Self| a.fraction.get(i).copied().unwrap_or(0);
            let d = 10 + at(high) - at(low) - borrow;
            *digit = d % 10;
            borrow = u8::from(d < 10);
        }
        while fraction.last() == Some(&0) {
            fraction.pop();
        }
        Self {
            seconds: high.seconds - low.seconds - u32::from(borrow),
            fraction,
        }
    }

    pub(crate) fn separation(&self, other: &Self) -> Self {
        let direct = self.difference(other);
        Self::degrees(360).difference(&direct).min(direct)
    }

    /// Whether a separation is within f64 calculation error, taken as 1e-9°.
    pub(crate) fn is_negligible(&self) -> bool {
        // 1e-9° is 0.0000036 arcseconds.
        self.seconds == 0 && self.fraction.as_slice() <= &[0, 0, 0, 0, 0, 3, 6][..]
    }

    #[cfg(test)]
    pub(crate) fn within_orb(&self, other: &Self, angle: u16, orb: &Self) -> bool {
        self.separation(other)
            .difference(&Self::new("0", angle.into()))
            <= *orb
    }

    pub(crate) fn rounded_degrees(&self) -> String {
        // A hundredth of a degree spans exactly 36 arcseconds.
        let hundredths = (self.seconds + 18) / 36;
        format!("{}.{:02}", hundredths / 100, hundredths % 100)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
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
            assert_eq!(start.within_orb(&end, 30, &Angle::new("3", 0)), valid);
            assert_eq!(end.within_orb(&start, 30, &Angle::new("3", 0)), valid);
        }
    }
}
