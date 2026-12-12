extern crate strsimd;

use strsimd::{
    damerau_levenshtein, hamming, jaro, jaro_winkler, levenshtein, normalized_damerau_levenshtein,
    normalized_levenshtein, osa_distance,
};

macro_rules! assert_delta {
    ($x:expr, $y:expr) => {
        assert_delta!($x, $y, 1e-5);
    };
    ($x:expr, $y:expr, $d:expr) => {
        if ($x - $y).abs() > $d {
            panic!(
                "assertion failed: actual: `{}`, expected: `{}`: \
                actual not within < {} of expected",
                $x, $y, $d
            );
        }
    };
}

#[test]
fn hamming_works() {
    match hamming("hamming", "hammers") {
        Ok(distance) => assert_eq!(3, distance),
        Err(why) => panic!("{:?}", why),
    }
}

#[test]
fn levenshtein_works() {
    assert_eq!(3, levenshtein("kitten", "sitting"));
}

#[test]
fn normalized_levenshtein_works() {
    assert_delta!(0.57142, normalized_levenshtein("kitten", "sitting"));
}

#[test]
fn osa_distance_works() {
    assert_eq!(3, osa_distance("ac", "cba"));
}

#[test]
fn damerau_levenshtein_works() {
    assert_eq!(2, damerau_levenshtein("ac", "cba"));
}

#[test]
fn normalized_damerau_levenshtein_works() {
    assert_delta!(
        0.27272,
        normalized_damerau_levenshtein("levenshtein", "löwenbräu")
    );
}

#[test]
fn jaro_works() {
    assert_delta!(
        0.392,
        jaro("Friedrich Nietzsche", "Jean-Paul Sartre"),
        0.001
    );
}

#[test]
fn jaro_winkler_works() {
    assert_delta!(0.866, jaro_winkler("cheeseburger", "cheese fries"), 0.001);
}

#[test]
fn swaps_across_blocks() {
    for (ch, width) in [('x', 64), ('🦀', 16)] {
        let middle = ch.to_string().repeat(width - 2);
        let a = format!("a{middle}bcd");
        let b = format!("z{middle}cbe");

        assert_eq!(osa_distance(&a, &b), 3);
        assert_eq!(levenshtein(&a, &b), 4);
    }
}

#[test]
fn shared_bytes_inside_utf8_characters() {
    let pad = "x".repeat(15);
    // The first pair shares a leading byte. The second shares a trailing byte.
    let a = format!("{pad}éaé{pad}");
    let b = format!("{pad}èbĩ{pad}");

    assert_eq!(levenshtein(&a, &b), 3);
    assert_eq!(osa_distance(&a, &b), 3);
    assert_eq!(damerau_levenshtein(&a, &b), 3);
    assert_eq!(normalized_damerau_levenshtein(&a, &b), 1.0 - 3.0 / 33.0);
}
