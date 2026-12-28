//! Integers and floats (L14 to L16).

use super::TokenKind;
use crate::ast::{Float, Integer};
use crate::source::Span;

const TOO_LARGE: &str = "an integer is from -2⁶³ to 2⁶⁴ - 1";

/// The number, or what is wrong with it. `spelling` starts with a digit, or with a `-` and a digit.
pub(super) fn read(spelling: &str, span: Span) -> Result<TokenKind<'static>, String> {
    /// Whether it is a number with an exponent, such as `1e5`.
    fn has_exponent(digits: &str) -> bool {
        digits
            .split_once(['e', 'E'])
            .is_some_and(|(number, exponent)| {
                let is_number = number.parse::<f64>().is_ok();
                is_number && exponent.bytes().all(|byte| byte.is_ascii_digit())
            })
    }

    let (sign, digits) = spelling
        .strip_prefix('-')
        .map_or(("", spelling), |digits| ("-", digits));
    if digits.contains('_') {
        let plain = spelling.replace('_', "");
        return Err(format!("a number has no separators: write `{plain}`"));
    }
    let integer = |value| {
        TokenKind::Integer(Integer {
            value,
            spelling: spelling.to_owned(),
            span,
        })
    };
    let not_a_number = || format!("`{spelling}` is not a number");

    if let Some(hex) = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        if hex.is_empty() || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(not_a_number());
        }
        if !sign.is_empty() {
            return Err("a hexadecimal number has no sign".to_owned());
        }
        if digits.starts_with("0X") {
            return Err(format!(
                "a hexadecimal number starts with a small `0x`: write `0x{hex}`"
            ));
        }
        let value = u64::from_str_radix(hex, 16).map_err(|_| TOO_LARGE)?;
        return Ok(integer(value.into()));
    }

    let (whole, fraction) = digits
        .split_once('.')
        .map_or((digits, None), |(whole, fraction)| (whole, Some(fraction)));
    let only_digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if !only_digits(whole) || !fraction.is_none_or(only_digits) {
        return Err(if has_exponent(digits) {
            "a number has no exponent".to_owned()
        } else {
            not_a_number()
        });
    }
    if whole.len() > 1 && whole.starts_with('0') {
        // The last digit stays, also if it is a zero.
        let zeros = whole[..whole.len() - 1]
            .bytes()
            .take_while(|byte| *byte == b'0')
            .count();
        let short = &digits[zeros..];
        return Err(format!(
            "a decimal number has no zeros in front: write `{sign}{short}`"
        ));
    }
    if fraction.is_some() {
        return match spelling.parse::<f64>() {
            Ok(value) if value.is_finite() => Ok(TokenKind::Float(Float {
                value,
                spelling: spelling.to_owned(),
                span,
            })),
            _ => Err("this number is too large for an `f64`".to_owned()),
        };
    }
    match spelling.parse::<i128>() {
        Ok(value) if (i64::MIN.into()..=u64::MAX.into()).contains(&value) => Ok(integer(value)),
        _ => Err(TOO_LARGE.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(spelling: &str) -> Result<String, String> {
        read(spelling, Span::default()).map(|token| match token {
            TokenKind::Integer(number) => number.value.to_string(),
            TokenKind::Float(number) => format!("float {} = {}", number.spelling, number.value),
            other => format!("{other:?}"),
        })
    }

    fn error(spelling: &str) -> String {
        value(spelling).unwrap_err()
    }

    #[test]
    fn l14_integers() {
        for (spelling, wanted) in [
            ("0", "0"),
            ("1001", "1001"),
            ("-50", "-50"),
            ("0x3c8", "968"),
            ("0x00FF", "255"),
            ("-9223372036854775808", "-9223372036854775808"),
            ("18446744073709551615", "18446744073709551615"),
            ("0xffffffffffffffff", "18446744073709551615"),
        ] {
            assert_eq!(value(spelling).as_deref(), Ok(wanted));
        }
        for spelling in [
            "-9223372036854775809",
            "18446744073709551616",
            "0x10000000000000000",
            &"9".repeat(60),
        ] {
            assert_eq!(error(spelling), TOO_LARGE);
        }
        assert_eq!(
            error("007"),
            "a decimal number has no zeros in front: write `7`"
        );
        assert_eq!(
            error("-00"),
            "a decimal number has no zeros in front: write `-0`"
        );
        assert_eq!(error("-0x10"), "a hexadecimal number has no sign");
        assert_eq!(
            error("0X1f"),
            "a hexadecimal number starts with a small `0x`: write `0x1f`"
        );
        assert_eq!(error("1_000"), "a number has no separators: write `1000`");
        for spelling in ["10u32", "0x", "0xfg"] {
            assert_eq!(error(spelling), format!("`{spelling}` is not a number"));
        }
    }

    #[test]
    fn l16_floats() {
        assert_eq!(value("24.0").as_deref(), Ok("float 24.0 = 24"));
        assert_eq!(value("-0.50").as_deref(), Ok("float -0.50 = -0.5"));
        assert_eq!(
            error("00.5"),
            "a decimal number has no zeros in front: write `0.5`"
        );
        assert_eq!(error("1e5"), "a number has no exponent");
        assert_eq!(error("1.5e5"), "a number has no exponent");
        assert_eq!(
            error(&format!("{}.0", "9".repeat(400))),
            "this number is too large for an `f64`"
        );
    }
}
