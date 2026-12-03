use std::string::{String, ToString};
use std::vec::Vec;

pub const TICK_TARGET: u32 = 5;

const MAX_POW10_U64: i32 = 19;

#[derive(Debug, Clone, PartialEq)]
pub struct Ticks {
    pub step_mantissa: u8,
    pub step_exp10: i32,
    pub first_k: i64,
    pub last_k: i64,
    pub decimals: usize,
    pub texts: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TickError {
    Refused,
    OutOfRange,
}

fn pow10(e: i32) -> f64 {
    if e >= 0 {
        10f64.powi(e)
    } else {
        1.0 / 10f64.powi(-e)
    }
}

fn step_of(m: u8, e: i32) -> f64 {
    if e >= 0 {
        f64::from(m) * pow10(e)
    } else {
        f64::from(m) / 10f64.powi(-e)
    }
}

pub fn plot_ticks(lo: f64, hi: f64) -> Result<Ticks, TickError> {
    if !lo.is_finite() || !hi.is_finite() || lo > hi {
        return Err(TickError::Refused);
    }
    if lo == hi {
        let text = if lo == 0.0 {
            "0".to_string()
        } else {
            format!("{lo}")
        };
        let decimals = text.split('.').nth(1).map_or(0, str::len);
        return Ok(Ticks {
            step_mantissa: 0,
            step_exp10: 0,
            first_k: 0,
            last_k: 0,
            decimals,
            texts: vec![text],
        });
    }
    let raw = (hi - lo) / f64::from(TICK_TARGET - 1);
    let mut e = raw.log10().floor() as i32;
    while pow10(e) > raw {
        e -= 1;
    }
    while pow10(e + 1) <= raw {
        e += 1;
    }
    let f = raw / pow10(e);
    let mut m: u8 = if f < 1.5 {
        1
    } else if f < 3.0 {
        2
    } else if f < 7.0 {
        5
    } else {
        10
    };
    if m == 10 {
        m = 1;
        e += 1;
    }
    let step = step_of(m, e);
    if (lo / step).abs() > 1e15 || (hi / step).abs() > 1e15 {
        return Err(TickError::OutOfRange);
    }
    let mut first_k = (lo / step).floor() as i64;
    while first_k as f64 * step > lo {
        first_k -= 1;
    }
    while (first_k + 1) as f64 * step <= lo {
        first_k += 1;
    }
    let mut last_k = (hi / step).ceil() as i64;
    while (last_k as f64) * step < hi {
        last_k += 1;
    }
    while ((last_k - 1) as f64) * step >= hi {
        last_k -= 1;
    }
    let decimals = usize::try_from((-e).max(0)).unwrap_or(0);
    if !tick_texts_fit(first_k, last_k, m, e) {
        return Err(TickError::OutOfRange);
    }
    let texts = (first_k..=last_k)
        .map(|k| tick_text(k * i64::from(m), e, decimals))
        .collect();
    Ok(Ticks {
        step_mantissa: m,
        step_exp10: e,
        first_k,
        last_k,
        decimals,
        texts,
    })
}

fn tick_texts_fit(first_k: i64, last_k: i64, m: u8, e: i32) -> bool {
    if e < 0 {
        return e >= -MAX_POW10_U64;
    }
    if e > MAX_POW10_U64 {
        return false;
    }
    let widest = u128::from(first_k.unsigned_abs().max(last_k.unsigned_abs())) * u128::from(m);
    widest * 10u128.pow(e as u32) <= u128::from(u64::MAX)
}

fn tick_text(n: i64, e: i32, decimals: usize) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let a = n.unsigned_abs();
    if e >= 0 {
        let v = a * 10u64.pow(e as u32);
        return format!("{}{v}", if v == 0 { "" } else { sign });
    }
    let scale = 10u64.pow(decimals as u32);
    let (ip, fp) = (a / scale, a % scale);
    let sign = if a == 0 { "" } else { sign };
    format!("{sign}{ip}.{fp:0>decimals$}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(lo: f64, hi: f64) -> Vec<String> {
        plot_ticks(lo, hi).unwrap().texts
    }

    #[test]
    fn zero_to_hundred() {
        let t = plot_ticks(0.0, 100.0).unwrap();
        assert_eq!((t.step_mantissa, t.step_exp10), (2, 1));
        assert_eq!(texts(0.0, 100.0), ["0", "20", "40", "60", "80", "100"]);
    }

    #[test]
    fn zero_to_three_point_three() {
        let t = plot_ticks(0.0, 3.3).unwrap();
        assert_eq!((t.step_mantissa, t.step_exp10), (1, 0));
        assert_eq!(t.texts, ["0", "1", "2", "3", "4"]);
    }

    #[test]
    fn narrow_range_one_decimal() {
        let t = plot_ticks(4.75, 5.25).unwrap();
        assert_eq!((t.step_mantissa, t.step_exp10, t.decimals), (1, -1, 1));
        assert_eq!(t.texts, ["4.7", "4.8", "4.9", "5.0", "5.1", "5.2", "5.3"]);
    }

    #[test]
    fn symmetric_range() {
        let t = plot_ticks(-10.0, 10.0).unwrap();
        assert_eq!((t.step_mantissa, t.step_exp10), (5, 0));
        assert_eq!(t.texts, ["-10", "-5", "0", "5", "10"]);
    }

    #[test]
    fn single_tick() {
        let t = plot_ticks(2.0, 2.0).unwrap();
        assert_eq!(t.texts, ["2"]);
        assert_eq!(t.step_mantissa, 0);
        assert_eq!(texts(0.0, 0.0), ["0"]);
        assert_eq!(texts(-0.0, 0.0), ["0"]);
        assert_eq!(plot_ticks(0.25, 0.25).unwrap().decimals, 2);
    }

    #[test]
    fn float_threshold_takes_the_float_side() {
        let t = plot_ticks(-0.3, 0.3).unwrap();
        assert_eq!((t.step_mantissa, t.step_exp10), (1, -1));
    }

    #[test]
    fn refuses_reversed_nan_and_infinity() {
        assert_eq!(plot_ticks(1.0, 0.0), Err(TickError::Refused));
        assert_eq!(plot_ticks(f64::NAN, 1.0), Err(TickError::Refused));
        assert_eq!(plot_ticks(0.0, f64::NAN), Err(TickError::Refused));
        assert_eq!(plot_ticks(f64::NEG_INFINITY, 1.0), Err(TickError::Refused));
        assert_eq!(plot_ticks(0.0, f64::INFINITY), Err(TickError::Refused));
    }

    #[test]
    fn refuses_a_range_too_wide_for_an_exact_index() {
        assert_eq!(plot_ticks(1e20, 1e20 + 1e5), Err(TickError::OutOfRange));
    }

    #[test]
    fn refuses_a_step_whose_text_overflows_u64() {
        assert_eq!(plot_ticks(0.0, 1e21), Err(TickError::OutOfRange));
        assert_eq!(plot_ticks(0.0, 1e-25), Err(TickError::OutOfRange));
        assert_eq!(plot_ticks(0.0, 1e20), Err(TickError::OutOfRange));
        assert_eq!(plot_ticks(0.0, 1e-20), Err(TickError::OutOfRange));
        assert!(plot_ticks(0.0, 1e19).is_ok());
        assert!(plot_ticks(0.0, 1e-18).is_ok());
    }

    #[test]
    fn ticks_bracket_the_range() {
        let t = plot_ticks(0.013, 0.987).unwrap();
        assert_eq!(t.texts.first().unwrap(), "0.0");
        assert_eq!(t.texts.last().unwrap(), "1.0");
    }
}
