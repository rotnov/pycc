//! `float` division operations: true division and floor division/modulo.
//!
//! Split out of `lib.rs` under the repository's "keep source files
//! decomposable" rule (#1303). The public `extern "C"` symbols keep their
//! existing names and signatures for generated code.

use crate::EXCEPTION_TYPE_ZERO_DIV_ERROR;
use crate::exception::raise_builtin;

/// Python true division rejects both positive and negative zero divisors.
/// D-173 (#382): a zero divisor now sets the pending exception state and
/// returns 0.0 instead of panicking. Generated code checks
/// `pycc_rt_exception_active()` after this call.
fn float_div(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        // D-173: set the pending exception flag instead of panicking.
        raise_builtin(
            EXCEPTION_TYPE_ZERO_DIV_ERROR,
            "ZeroDivisionError",
            "division by zero",
        );
        return 0.0;
    }
    a / b
}

#[unsafe(no_mangle)]
pub extern "C" fn pycc_rt_float_div(a: f64, b: f64) -> f64 {
    float_div(a, b)
}

/// CPython-compatible float floor-division and modulo. Computing both from
/// the same adjusted remainder avoids the off-by-one quotient produced by a
/// naive `(a / b).floor()` for values such as `1.0 // 0.1`.
fn float_divmod(a: f64, b: f64) -> (f64, f64) {
    if b == 0.0 {
        // D-173: set the pending exception flag instead of panicking.
        raise_builtin(
            EXCEPTION_TYPE_ZERO_DIV_ERROR,
            "ZeroDivisionError",
            "division by zero",
        );
        return (0.0, 0.0);
    }

    let mut modulo = a % b;
    let mut div = (a - modulo) / b;
    if modulo != 0.0 {
        if (b < 0.0) != (modulo < 0.0) {
            modulo += b;
            div -= 1.0;
        }
    } else {
        modulo = 0.0_f64.copysign(b);
    }

    let floordiv = if div != 0.0 {
        let mut floored = div.floor();
        if div - floored > 0.5 {
            floored += 1.0;
        }
        floored
    } else {
        0.0_f64.copysign(a / b)
    };
    (floordiv, modulo)
}

/// Python's `//` on `float`: floors toward negative infinity and snaps the
/// quotient the same way CPython does after floating-point remainder error.
#[unsafe(no_mangle)]
pub extern "C" fn pycc_rt_float_floordiv(a: f64, b: f64) -> f64 {
    float_divmod(a, b).0
}

/// Python's `%` on `float`: result takes the divisor's sign, including
/// signed zero.
#[unsafe(no_mangle)]
pub extern "C" fn pycc_rt_float_floormod(a: f64, b: f64) -> f64 {
    float_divmod(a, b).1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pycc_rt_exception_active, pycc_rt_exception_clear};

    /// The pending exception's tag and message. The state is thread-local and
    /// `cargo test` runs in parallel, so every caller clears before raising and
    /// after asserting.
    fn pending_tag_and_message() -> (u8, String) {
        assert_eq!(pycc_rt_exception_active(), 1);
        let obj = crate::exception::pycc_rt_exception_value();
        let tag = unsafe { (*obj).type_tag };
        let mut len = 0usize;
        let bytes = unsafe { crate::exception::pycc_rt_ext_pending_message(&mut len) };
        assert!(!bytes.is_null());
        let message = String::from_utf8(unsafe { std::slice::from_raw_parts(bytes, len) }.to_vec())
            .expect("the message is UTF-8");
        (tag, message)
    }

    #[test]
    fn pycc_rt_float_floordiv_matches_python_floor_semantics() {
        assert_eq!(pycc_rt_float_floordiv(7.0, 2.0), 3.0);
        assert_eq!(pycc_rt_float_floordiv(-7.0, 2.0), -4.0);
        assert_eq!(pycc_rt_float_floordiv(1.0, 0.1), 9.0);

        // Exercises CPython's quotient snap-up correction: the intermediate
        // quotient is -5603572390.000001, whose `floor()` alone is one low.
        assert_eq!(
            pycc_rt_float_floordiv(
                f64::from_bits(0x8ec2_3615_82f2_e770),
                f64::from_bits(0x0cbb_eab0_bc9a_0e0c),
            ),
            -5_603_572_390.0
        );

        let negative_zero = pycc_rt_float_floordiv(-0.0, 2.0);
        assert_eq!(negative_zero, 0.0);
        assert!(negative_zero.is_sign_negative());
    }

    #[test]
    fn pycc_rt_float_div_computes_a_nonzero_division() {
        assert_eq!(pycc_rt_float_div(7.0, 2.0), 3.5);
    }

    #[test]
    fn float_div_rejects_a_zero_divisor() {
        // D-173: float division by zero now sets the exception flag
        // instead of panicking. #1303: the message is CPython 3.14.7's
        // "division by zero" for both true division and float `//`/`%`.
        for divisor in [0.0, -0.0] {
            pycc_rt_exception_clear();
            let result = float_div(1.0, divisor);
            assert_eq!(pycc_rt_exception_active(), 1);
            assert_eq!(result, 0.0);
            let (tag, message) = pending_tag_and_message();
            assert_eq!(tag, EXCEPTION_TYPE_ZERO_DIV_ERROR, "{message}");
            assert_eq!(message, "division by zero");
            pycc_rt_exception_clear();
        }
    }

    #[test]
    fn float_divmod_rejects_a_zero_divisor() {
        // D-173: float floor division/modulo by zero now sets the
        // exception flag instead of panicking. #1303: same message as true
        // division, matching CPython 3.14.7.
        for divisor in [0.0, -0.0] {
            pycc_rt_exception_clear();
            let (q, r) = float_divmod(1.0, divisor);
            assert_eq!(pycc_rt_exception_active(), 1);
            assert_eq!(q, 0.0);
            assert_eq!(r, 0.0);
            let (tag, message) = pending_tag_and_message();
            assert_eq!(tag, EXCEPTION_TYPE_ZERO_DIV_ERROR, "{message}");
            assert_eq!(message, "division by zero");
            pycc_rt_exception_clear();
        }
    }

    #[test]
    fn pycc_rt_float_floormod_matches_python_floor_semantics() {
        assert_eq!(pycc_rt_float_floormod(-7.0, 2.0), 1.0);
        assert_eq!(pycc_rt_float_floormod(7.0, 2.0), 1.0);
        let negative_zero = pycc_rt_float_floormod(8.0, -2.0);
        assert_eq!(negative_zero, 0.0);
        assert!(negative_zero.is_sign_negative());
    }
}
