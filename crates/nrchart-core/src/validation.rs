//! Checks shared by construction and rendering after model edits.
use crate::{Body, BodyRef, Wheel};

pub(crate) fn wheel_count(n: usize) -> bool {
    (1..=4).contains(&n)
}

pub(crate) fn wheel_index(i: usize, count: usize) -> bool {
    i < count
}

pub(crate) fn accent(s: &str) -> bool {
    s.len() == 7
        && s.strip_prefix('#')
            .is_some_and(|v| v.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub(crate) fn endpoint(wheels: &[Wheel], r: BodyRef) -> Option<&crate::exact::Angle> {
    wheels.get(r.wheel)?.position(r.body)
}

pub(crate) fn placed(placements: &[crate::Placement], body: Body) -> bool {
    placements.iter().any(|p| p.body == body)
}

pub(crate) fn validate_canvas(value: &str) -> Result<(), &'static str> {
    if ascii_digits(value) && value.contains(|c| c != '0') {
        Ok(())
    } else {
        Err("canvas must be a positive integer")
    }
}

pub(crate) fn validate_orb_value(value: &str) -> Result<(), &'static str> {
    let (whole, frac) = value
        .split_once('.')
        .map_or((value, None), |(w, f)| (w, Some(f)));
    if !ascii_digits(whole)
        || frac.is_some_and(|f| !ascii_digits(f))
        || whole.parse::<u32>().map_or(true, |n| {
            n > 15 || (n == 15 && frac.is_some_and(|f| f.contains(|c| c != '0')))
        })
    {
        Err("orb must be between 0 and 15 degrees inclusive")
    } else {
        Ok(())
    }
}

pub(crate) fn ascii_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}
