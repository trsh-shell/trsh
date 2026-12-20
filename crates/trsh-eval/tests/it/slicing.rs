//! Slices, `xs[a:b]` and `s[a:b]`.

use expect_test::expect;
use indoc::indoc;

use crate::common::check_each;

#[test]
fn a_list_slice_takes_the_items_from_the_start_up_to_the_end() {
    check_each(
        &[indoc! {r#"
            let xs = ['a', 'b', 'c', 'd']
            echo "${xs[1:3]} ${xs[:2]} ${xs[2:]} ${xs[:]} ${xs[0:4]}"
        "#}],
        &expect![[r#"
            > let xs = ['a', 'b', 'c', 'd']
            > echo "${xs[1:3]} ${xs[:2]} ${xs[2:]} ${xs[:]} ${xs[0:4]}"
            ["b", "c"] ["a", "b"] ["c", "d"] ["a", "b", "c", "d"] ["a", "b", "c", "d"]
        "#]],
    );
}

#[test]
fn a_negative_end_counts_from_the_end() {
    check_each(
        &[indoc! {r#"
            let xs = ['a', 'b', 'c', 'd']
            echo "${xs[-2:]} ${xs[:-1]} ${xs[-3:-1]} ${xs[1:-1]} ${xs[-4:]}"
        "#}],
        &expect![[r#"
            > let xs = ['a', 'b', 'c', 'd']
            > echo "${xs[-2:]} ${xs[:-1]} ${xs[-3:-1]} ${xs[1:-1]} ${xs[-4:]}"
            ["c", "d"] ["a", "b", "c"] ["b", "c"] ["b", "c"] ["a", "b", "c", "d"]
        "#]],
    );
}

#[test]
fn an_end_may_be_the_length_and_a_slice_may_be_empty() {
    check_each(
        &[indoc! {r#"
            let xs = [1, 2, 3]
            echo "${xs[3:]} ${xs[:0]} ${xs[0:3]} ${xs[1:1]} ${xs[-3:0]} ${[][:]} ${[][0:0]}"
        "#}],
        &expect![[r#"
            > let xs = [1, 2, 3]
            > echo "${xs[3:]} ${xs[:0]} ${xs[0:3]} ${xs[1:1]} ${xs[-3:0]} ${[][:]} ${[][0:0]}"
            [] [] [1, 2, 3] [] [] [] []
        "#]],
    );
}

#[test]
fn a_string_slice_counts_bytes() {
    check_each(
        &[indoc! {r#"
            let s = 'héllo'
            echo "${s[1:3]}|${s[:-1]}|${s[3:]}|${s[6:]}|${''[:]}|${'日本語'[3:6]}|${'a🦀b'[1:5]}|${'€'[:]}"
        "#}],
        &expect![[r#"
            > let s = 'héllo'
            > echo "${s[1:3]}|${s[:-1]}|${s[3:]}|${s[6:]}|${''[:]}|${'日本語'[3:6]}|${'a🦀b'[1:5]}|${'€'[:]}"
            é|héll|llo|||本|🦀|€
        "#]],
    );
}

#[test]
fn a_negative_end_counts_bytes_from_the_end_of_a_string() {
    check_each(
        &[indoc! {r#"
            echo "${'héllo'[-3:]}|${'héllo'[-5:-3]}|${'x€'[-3:]}|${'🦀!'[:-1]}|${'a🦀'[-4:]}"
        "#}],
        &expect![[r#"
            > echo "${'héllo'[-3:]}|${'héllo'[-5:-3]}|${'x€'[-3:]}|${'🦀!'[:-1]}|${'a🦀'[-4:]}"
            llo|é|€|🦀|🦀
        "#]],
    );
}

#[test]
fn an_ascii_string_slices_as_before() {
    check_each(
        &[indoc! {r#"
            let s = 'hello'
            echo "${s[1:3]}|${s[:-1]}|${s[-2:]}|${s[5:]}|${s[:]}"
        "#}],
        &expect![[r#"
            > let s = 'hello'
            > echo "${s[1:3]}|${s[:-1]}|${s[-2:]}|${s[5:]}|${s[:]}"
            el|hell|lo||hello
        "#]],
    );
}

#[test]
fn a_string_slice_must_not_start_or_end_inside_a_character() {
    check_each(
        &[
            r#"echo "${'héllo'[2:]}""#,
            r#"echo "${'héllo'[:2]}""#,
            r#"echo "${'héllo'[-4:]}""#,
            r#"echo "${'€uro'[1:]}""#,
            r#"echo "${'€uro'[:2]}""#,
            r#"echo "${'a🦀'[2:]}""#,
            r#"echo "${'a🦀'[:4]}""#,
            r#"echo "${'a🦀'[:-1]}""#,
        ],
        &expect![[r#"
            > echo "${'héllo'[2:]}"
            main.trsh: runtime error 30..31 `2`: slice start 2 is inside the character `é`, bytes 1 to 2: a string's slice must start and end between characters
            > echo "${'héllo'[:2]}"
            main.trsh: runtime error 31..32 `2`: slice end 2 is inside the character `é`, bytes 1 to 2: a string's slice must start and end between characters
            > echo "${'héllo'[-4:]}"
            main.trsh: runtime error 30..32 `-4`: slice start -4, byte 2, is inside the character `é`, bytes 1 to 2: a string's slice must start and end between characters
            > echo "${'€uro'[1:]}"
            main.trsh: runtime error 30..31 `1`: slice start 1 is inside the character `€`, bytes 0 to 2: a string's slice must start and end between characters
            > echo "${'€uro'[:2]}"
            main.trsh: runtime error 31..32 `2`: slice end 2 is inside the character `€`, bytes 0 to 2: a string's slice must start and end between characters
            > echo "${'a🦀'[2:]}"
            main.trsh: runtime error 29..30 `2`: slice start 2 is inside the character `🦀`, bytes 1 to 4: a string's slice must start and end between characters
            > echo "${'a🦀'[:4]}"
            main.trsh: runtime error 30..31 `4`: slice end 4 is inside the character `🦀`, bytes 1 to 4: a string's slice must start and end between characters
            > echo "${'a🦀'[:-1]}"
            main.trsh: runtime error 30..32 `-1`: slice end -1, byte 4, is inside the character `🦀`, bytes 1 to 4: a string's slice must start and end between characters
        "#]],
    );
}

#[test]
fn slices_chain_with_indexes() {
    check_each(
        &[indoc! {r#"
            let xs = [[1, 2, 3], [4, 5]]
            echo "${xs[0][1:]} ${xs[1:][0]} ${xs[:1][0][:2][-1]} ${'abc'[1:][1:]}"
        "#}],
        &expect![[r#"
            > let xs = [[1, 2, 3], [4, 5]]
            > echo "${xs[0][1:]} ${xs[1:][0]} ${xs[:1][0][:2][-1]} ${'abc'[1:][1:]}"
            [2, 3] [4, 5] 2 c
        "#]],
    );
}

#[test]
fn a_slice_is_a_copy() {
    check_each(
        &[indoc! {r#"
            let xs = [1, 2, 3]
            let ys = xs[0:2]
            let zs = xs[:]
            set xs[0] = 9
            set ys[1] = 8
            set zs[2] = 7
            echo "${xs} ${ys} ${zs}"
        "#}],
        &expect![[r#"
            > let xs = [1, 2, 3]
            > let ys = xs[0:2]
            > let zs = xs[:]
            > set xs[0] = 9
            > set ys[1] = 8
            > set zs[2] = 7
            > echo "${xs} ${ys} ${zs}"
            [9, 2, 3] [1, 8] [1, 2, 7]
        "#]],
    );
}

#[test]
fn the_base_then_the_start_then_the_end_are_evaluated() {
    check_each(
        &[
            r#"echo "${(1 // 0)[1 % 0:1 - 'a']}""#,
            r#"echo "${[1][1 % 0:1 - 'a']}""#,
            r#"echo "${[1][0:1 - 'a']}""#,
        ],
        &expect![[r#"
            > echo "${(1 // 0)[1 % 0:1 - 'a']}"
            main.trsh: runtime error 27..28 `0`: `//` by zero: a divisor must not be zero
            > echo "${[1][1 % 0:1 - 'a']}"
            main.trsh: runtime error 29..30 `0`: `%` by zero: a divisor must not be zero
            > echo "${[1][0:1 - 'a']}"
            main.trsh: runtime error 31..34 `'a'`: `-` must take numbers, not a string
        "#]],
    );
}

#[test]
fn the_base_then_the_start_then_the_end_are_checked() {
    check_each(
        &[
            r#"echo "${{}[1.5:true]}""#,
            r#"echo "${[1][1.5:true]}""#,
            r#"echo "${[1][0:true]}""#,
        ],
        &expect![[r#"
            > echo "${{}[1.5:true]}"
            main.trsh: runtime error 21..23 `{}`: only a list or a string can be sliced, not a map
            > echo "${[1][1.5:true]}"
            main.trsh: runtime error 25..28 `1.5`: a slice's start must be an int, not a float
            > echo "${[1][0:true]}"
            main.trsh: runtime error 27..31 `true`: a slice's end must be an int, not a bool
        "#]],
    );
}

#[test]
fn only_a_list_or_a_string_can_be_sliced() {
    check_each(
        &[
            r#"echo "${{a: 1}[0:1]}""#,
            indoc! {r#"
                let n = 5
                echo "${n[:]}"
            "#},
            r#"echo "${true[1:]}""#,
            r#"echo "${null[:1]}""#,
        ],
        &expect![[r#"
            > echo "${{a: 1}[0:1]}"
            main.trsh: runtime error 21..27 `{a: 1}`: only a list or a string can be sliced, not a map
            > let n = 5
            > echo "${n[:]}"
            main.trsh: runtime error 35..36 `n`: only a list or a string can be sliced, not a number
            > echo "${true[1:]}"
            main.trsh: runtime error 21..25 `true`: only a list or a string can be sliced, not a bool
            > echo "${null[:1]}"
            main.trsh: runtime error 21..25 `null`: only a list or a string can be sliced, not null
        "#]],
    );
}

#[test]
fn a_slice_start_or_end_must_be_an_int() {
    check_each(
        &[
            r#"echo "${[1, 2][0.0:]}""#,
            r#"echo "${[1, 2][:1.0]}""#,
            r#"echo "${'ab'['0':]}""#,
            r#"echo "${'ab'[:null]}""#,
            r#"echo "${[1][[0]:]}""#,
            r#"echo "${'abc'[1.5:]}""#,
            r#"echo "${'abc'[:'2']}""#,
        ],
        &expect![[r#"
            > echo "${[1, 2][0.0:]}"
            main.trsh: runtime error 28..31 `0.0`: a slice's start must be an int, not a float
            > echo "${[1, 2][:1.0]}"
            main.trsh: runtime error 29..32 `1.0`: a slice's end must be an int, not a float
            > echo "${'ab'['0':]}"
            main.trsh: runtime error 26..29 `'0'`: a slice's start must be an int, not a string
            > echo "${'ab'[:null]}"
            main.trsh: runtime error 27..31 `null`: a slice's end must be an int, not null
            > echo "${[1][[0]:]}"
            main.trsh: runtime error 25..28 `[0]`: a slice's start must be an int, not a list
            > echo "${'abc'[1.5:]}"
            main.trsh: runtime error 27..30 `1.5`: a slice's start must be an int, not a float
            > echo "${'abc'[:'2']}"
            main.trsh: runtime error 28..31 `'2'`: a slice's end must be an int, not a string
        "#]],
    );
}

#[test]
fn a_slice_start_or_end_must_be_in_range() {
    check_each(
        &[
            r#"echo "${[1, 2, 3][:4]}""#,
            r#"echo "${[1, 2, 3][4:]}""#,
            r#"echo "${[1, 2, 3][-4:]}""#,
            r#"echo "${[1, 2, 3][:-4]}""#,
            r#"echo "${[1][2:]}""#,
            r#"echo "${[][:1]}""#,
            r#"echo "${'héllo'[:7]}""#,
            r#"echo "${'a'[-2:]}""#,
            r#"echo "${[1][-9223372036854775807 - 1:]}""#,
            r#"echo "${[1][:9223372036854775807]}""#,
            r#"echo "${'abc'[4:]}""#,
            r#"echo "${[][1:]}""#,
        ],
        &expect![[r#"
            > echo "${[1, 2, 3][:4]}"
            main.trsh: runtime error 32..33 `4`: slice end 4 is out of range: the list has 3 items, so an end must be from -3 to 3
            > echo "${[1, 2, 3][4:]}"
            main.trsh: runtime error 31..32 `4`: slice start 4 is out of range: the list has 3 items, so a start must be from -3 to 3
            > echo "${[1, 2, 3][-4:]}"
            main.trsh: runtime error 31..33 `-4`: slice start -4 is out of range: the list has 3 items, so a start must be from -3 to 3
            > echo "${[1, 2, 3][:-4]}"
            main.trsh: runtime error 32..34 `-4`: slice end -4 is out of range: the list has 3 items, so an end must be from -3 to 3
            > echo "${[1][2:]}"
            main.trsh: runtime error 25..26 `2`: slice start 2 is out of range: the list has 1 item, so a start must be from -1 to 1
            > echo "${[][:1]}"
            main.trsh: runtime error 25..26 `1`: slice end 1 is out of range: the list has 0 items, so an end must be 0
            > echo "${'héllo'[:7]}"
            main.trsh: runtime error 31..32 `7`: slice end 7 is out of range: the string has 6 bytes, so an end must be from -6 to 6
            > echo "${'a'[-2:]}"
            main.trsh: runtime error 25..27 `-2`: slice start -2 is out of range: the string has 1 byte, so a start must be from -1 to 1
            > echo "${[1][-9223372036854775807 - 1:]}"
            main.trsh: runtime error 25..49 `-9223372036854775807 - 1`: slice start -9223372036854775808 is out of range: the list has 1 item, so a start must be from -1 to 1
            > echo "${[1][:9223372036854775807]}"
            main.trsh: runtime error 26..45 `9223372036854775807`: slice end 9223372036854775807 is out of range: the list has 1 item, so an end must be from -1 to 1
            > echo "${'abc'[4:]}"
            main.trsh: runtime error 27..28 `4`: slice start 4 is out of range: the string has 3 bytes, so a start must be from -3 to 3
            > echo "${[][1:]}"
            main.trsh: runtime error 24..25 `1`: slice start 1 is out of range: the list has 0 items, so a start must be 0
        "#]],
    );
}

#[test]
fn a_slice_must_not_start_after_its_end() {
    check_each(
        &[
            r#"echo "${[1, 2, 3, 4][3:1]}""#,
            r#"echo "${[1, 2, 3, 4][-1:-2]}""#,
            r#"echo "${[1, 2, 3, 4][-1:1]}""#,
            r#"echo "${'abc'[2:1]}""#,
        ],
        &expect![[r#"
            > echo "${[1, 2, 3, 4][3:1]}"
            main.trsh: runtime error 34..35 `3`: a slice must not start after its end: this one starts at 3 and ends at 1
            > echo "${[1, 2, 3, 4][-1:-2]}"
            main.trsh: runtime error 34..36 `-1`: a slice must not start after its end: this one starts at 3 and ends at 2
            > echo "${[1, 2, 3, 4][-1:1]}"
            main.trsh: runtime error 34..36 `-1`: a slice must not start after its end: this one starts at 3 and ends at 1
            > echo "${'abc'[2:1]}"
            main.trsh: runtime error 27..28 `2`: a slice must not start after its end: this one starts at 2 and ends at 1
        "#]],
    );
}

#[test]
fn a_string_still_cannot_be_indexed() {
    check_each(
        &[r#"echo "${'abc'[1]}""#],
        &expect![[r#"
        > echo "${'abc'[1]}"
        main.trsh: runtime error 21..26 `'abc'`: only a list or a map can be indexed, not a string
    "#]],
    );
}

#[test]
fn a_slice_with_a_step_or_a_set_of_a_slice_does_not_run() {
    check_each(
        &[
            r#"echo "${[1, 2, 3][::2]}""#,
            indoc! {r#"
                let xs = [1, 2, 3]
                set xs[1:] = [0]
                echo "${xs}"
            "#},
        ],
        &expect![[r#"
            > echo "${[1, 2, 3][::2]}"
            main.trsh: error 32..34: a slice must not have a step: it takes a start and an end, as in `xs[1:3]`
            > let xs = [1, 2, 3]
            > set xs[1:] = [0]
            > echo "${xs}"
            main.trsh: lower error 40..46: an assignment must change a variable, a field or an index, not a slice: build a new list instead, as in `set xs = xs[:1] + ys + xs[3:]`
        "#]],
    );
}
