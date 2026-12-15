//! Values compare structurally.

use trsh_eval::Value;

use crate::values::{bytes, float, int, list, map, text};

#[test]
fn equal_values() {
    let pairs = [
        (text("a"), text("a")),
        (int(3), int(3)),
        (float(3.5), float(3.5)),
        (Value::Bool(true), Value::Bool(true)),
        (Value::Null, Value::Null),
        (bytes(b"\xff"), bytes(b"\xff")),
        (
            list([int(1), list([text("x")])]),
            list([int(1), list([text("x")])]),
        ),
        (map([("a", int(1))]), map([("a", int(1))])),
    ];
    for (a, b) in pairs {
        assert_eq!(a, b);
    }
}

#[test]
fn values_of_different_types_are_not_equal() {
    let values = [
        text("1"),
        int(1),
        Value::Bool(true),
        Value::Null,
        list([int(1)]),
        map([("1", int(1))]),
        bytes(b"1"),
    ];
    for (i, a) in values.iter().enumerate() {
        for (j, b) in values.iter().enumerate() {
            assert_eq!(a == b, i == j, "{a:?} == {b:?}");
        }
    }
    assert_ne!(text(""), Value::Null);
    assert_ne!(list([]), map([]));
}

#[test]
fn an_int_equals_the_float_of_the_same_number() {
    assert_eq!(int(1), float(1.0));
    assert_eq!(float(-4.0), int(-4));
    assert_eq!(int(0), float(-0.0));
    assert_eq!(int(i64::MIN), float(-9_223_372_036_854_775_808.0));
    assert_ne!(int(1), float(1.5));
    assert_ne!(int(i64::MAX), float(9_223_372_036_854_775_808.0));
    assert_ne!(int(9_007_199_254_740_993), float(9_007_199_254_740_992.0));
    assert_ne!(int(0), float(f64::NAN));
    assert_ne!(int(i64::MAX), float(f64::INFINITY));
    assert_eq!(list([int(1)]), list([float(1.0)]));
}

#[test]
fn nan_is_not_equal_to_itself() {
    assert_ne!(float(f64::NAN), float(f64::NAN));
    assert_ne!(list([float(f64::NAN)]), list([float(f64::NAN)]));
    assert_ne!(map([("a", float(f64::NAN))]), map([("a", float(f64::NAN))]));
}

#[test]
fn zero_equals_negative_zero() {
    assert_eq!(float(0.0), float(-0.0));
}

#[test]
fn nested_ints_equal_the_floats_of_the_same_numbers() {
    assert_eq!(
        map([("a", list([int(1), map([("b", int(2))])]))]),
        map([("a", list([float(1.0), map([("b", float(2.0))])]))]),
    );
}

#[test]
fn lists_compare_in_order_and_maps_in_any_order() {
    assert_ne!(list([int(1), int(2)]), list([int(2), int(1)]));
    assert_ne!(list([int(1)]), list([int(1), int(1)]));
    assert_eq!(
        map([("a", int(1)), ("b", int(2))]),
        map([("b", int(2)), ("a", int(1))]),
    );
    assert_ne!(map([("a", int(1))]), map([("a", int(2))]));
    assert_ne!(map([("a", int(1))]), map([("a", int(1)), ("b", int(1))]));
}
