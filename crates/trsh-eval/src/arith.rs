//! Arithmetic on numbers: an int with an int gives an int, which must not overflow, and
//! anything with a float gives a float. `/` always gives a float, and `//` and `%` floor, as
//! in Python.

use crate::value::Num;

/// Why an arithmetic operation has no result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArithError {
    /// An int result that does not fit in 64 bits.
    Overflow,
    DivisionByZero,
}

impl Num {
    pub(crate) fn add(self, rhs: Num) -> Result<Num, ArithError> {
        int_or_float(self, rhs, i64::checked_add, |a, b| a + b)
    }

    pub(crate) fn sub(self, rhs: Num) -> Result<Num, ArithError> {
        int_or_float(self, rhs, i64::checked_sub, |a, b| a - b)
    }

    pub(crate) fn mul(self, rhs: Num) -> Result<Num, ArithError> {
        int_or_float(self, rhs, i64::checked_mul, |a, b| a * b)
    }

    pub(crate) fn div(self, rhs: Num) -> Result<Num, ArithError> {
        nonzero(rhs)?;
        Ok(Num::Float(self.to_float() / rhs.to_float()))
    }

    pub(crate) fn floor_div(self, rhs: Num) -> Result<Num, ArithError> {
        nonzero(rhs)?;
        int_or_float(self, rhs, int_floor_div, |a, b| {
            float_div_mod(a, b).quotient
        })
    }

    pub(crate) fn floor_rem(self, rhs: Num) -> Result<Num, ArithError> {
        nonzero(rhs)?;
        int_or_float(
            self,
            rhs,
            |a, b| Some(int_floor_rem(a, b)),
            |a, b| float_div_mod(a, b).remainder,
        )
    }

    /// `-self`; `None` if it overflows, as negating `i64::MIN` does.
    pub(crate) fn neg(self) -> Option<Num> {
        match self {
            Num::Int(int) => int.checked_neg().map(Num::Int),
            Num::Float(float) => Some(Num::Float(-float)),
        }
    }

    /// Whether it is zero: `0`, `0.0` or `-0.0`.
    fn is_zero(self) -> bool {
        match self {
            Num::Int(int) => int == 0,
            Num::Float(float) => float == 0.0,
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "an int with a float gives a float, so a large int rounds, as in Python"
    )]
    fn to_float(self) -> f64 {
        match self {
            Num::Int(int) => int as f64,
            Num::Float(float) => float,
        }
    }
}

/// `int` on two ints, which gives `None` on overflow; else `float` on both as floats.
fn int_or_float(
    a: Num,
    b: Num,
    int: impl FnOnce(i64, i64) -> Option<i64>,
    float: impl FnOnce(f64, f64) -> f64,
) -> Result<Num, ArithError> {
    match (a, b) {
        (Num::Int(a), Num::Int(b)) => int(a, b).map(Num::Int).ok_or(ArithError::Overflow),
        (Num::Int(_) | Num::Float(_), Num::Int(_) | Num::Float(_)) => {
            Ok(Num::Float(float(a.to_float(), b.to_float())))
        }
    }
}

/// A divisor, which must not be zero, for floats too.
fn nonzero(divisor: Num) -> Result<(), ArithError> {
    if divisor.is_zero() {
        Err(ArithError::DivisionByZero)
    } else {
        Ok(())
    }
}

/// `a // b` of ints, rounded down; `None` if it overflows, as `i64::MIN // -1` does.
fn int_floor_div(a: i64, b: i64) -> Option<i64> {
    let quotient = a.checked_div(b)?;
    let rounded_up = a % b != 0 && (a < 0) != (b < 0);
    Some(if rounded_up { quotient - 1 } else { quotient })
}

/// `a % b` of ints, with the sign of `b`; it never overflows.
fn int_floor_rem(a: i64, b: i64) -> i64 {
    let remainder = a.wrapping_rem(b);
    if remainder != 0 && (remainder < 0) != (b < 0) {
        remainder + b
    } else {
        remainder
    }
}

/// `a // b` and `a % b` of floats.
struct DivMod {
    quotient: f64,
    remainder: f64,
}

/// `a // b` and `a % b` of floats, as Python's `divmod` gives them: the quotient rounded
/// down, and a remainder with the sign of `b`.
fn float_div_mod(a: f64, b: f64) -> DivMod {
    let truncated = a % b;
    let mut div = (a - truncated) / b;
    let remainder = if truncated == 0.0 {
        0.0_f64.copysign(b)
    } else if (b < 0.0) != (truncated < 0.0) {
        div -= 1.0;
        truncated + b
    } else {
        truncated
    };
    let quotient = if div == 0.0 {
        0.0_f64.copysign(a / b)
    } else {
        let floor = div.floor();
        if div - floor > 0.5 {
            floor + 1.0
        } else {
            floor
        }
    };
    DivMod {
        quotient,
        remainder,
    }
}
