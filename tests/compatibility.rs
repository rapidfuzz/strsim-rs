//! Compare public results directly with the pinned strsim release.

fn expected_hamming(result: strsim::HammingResult) -> strsimd::HammingResult {
    result.map_err(|error| match error {
        strsim::StrSimError::DifferentLengthArgs => strsimd::StrSimError::DifferentLengthArgs,
    })
}

macro_rules! assert_score {
    ($metric:ident, $a:expr, $b:expr) => {{
        let actual = strsimd::$metric($a, $b);
        let expected = strsim::$metric($a, $b);

        assert_eq!(
            actual.to_bits(),
            expected.to_bits(),
            "{}({:?}, {:?}) returned {actual:?}, expected {expected:?}",
            stringify!($metric),
            $a,
            $b
        );
    }};
}

fn compare_strings(a: &str, b: &str) {
    assert_eq!(
        strsimd::hamming(a, b),
        expected_hamming(strsim::hamming(a, b)),
        "hamming({a:?}, {b:?})"
    );

    assert_eq!(
        strsimd::levenshtein(a, b),
        strsim::levenshtein(a, b),
        "levenshtein({a:?}, {b:?})"
    );
    assert_eq!(
        strsimd::osa_distance(a, b),
        strsim::osa_distance(a, b),
        "osa_distance({a:?}, {b:?})"
    );
    assert_eq!(
        strsimd::damerau_levenshtein(a, b),
        strsim::damerau_levenshtein(a, b),
        "damerau_levenshtein({a:?}, {b:?})"
    );

    assert_score!(jaro, a, b);
    assert_score!(jaro_winkler, a, b);
    assert_score!(normalized_levenshtein, a, b);
    assert_score!(normalized_damerau_levenshtein, a, b);
    assert_score!(sorensen_dice, a, b);
}

fn compare_generic(a: &str, b: &str) {
    let a = a.chars().map(u32::from).collect::<Vec<_>>();
    let b = b.chars().map(u32::from).collect::<Vec<_>>();

    assert_eq!(
        strsimd::generic_hamming(&a, &b),
        expected_hamming(strsim::generic_hamming(&a, &b)),
        "generic_hamming({a:?}, {b:?})"
    );
    assert_eq!(
        strsimd::generic_levenshtein(&a, &b),
        strsim::generic_levenshtein(&a, &b),
        "generic_levenshtein({a:?}, {b:?})"
    );
    assert_eq!(
        strsimd::generic_damerau_levenshtein(&a, &b),
        strsim::generic_damerau_levenshtein(&a, &b),
        "generic_damerau_levenshtein({a:?}, {b:?})"
    );

    assert_score!(generic_jaro, &a, &b);
    assert_score!(generic_jaro_winkler, &a, &b);
}

#[test]
fn all_short_pairs() {
    // Keep debug runs small. Release runs cover all 1,194,649 ordered pairs.
    let max_len = if cfg!(debug_assertions) { 4 } else { 6 };
    let mut strings = vec![String::new()];
    let mut start = 0;
    for _ in 0..max_len {
        let end = strings.len();
        for i in start..end {
            for ch in ['a', 'b', 'é'] {
                strings.push(format!("{}{ch}", strings[i]));
            }
        }
        start = end;
    }

    for a in &strings {
        for b in &strings {
            compare_strings(a, b);
            compare_generic(a, b);
        }
    }
}

#[test]
fn block_boundaries() {
    for alphabet in ["ab\0aa b", "é🦀\0香é\u{2003}b"] {
        let chars = alphabet.chars().collect::<Vec<_>>();

        for len in [0, 1, 2, 15, 16, 17, 31, 32, 63, 64, 65, 127, 128, 129] {
            let a = alphabet.chars().cycle().take(len).collect::<String>();

            for other_len in [len, 1, 17, 65, 131] {
                let b = (0..other_len)
                    .map(|i| chars[(3 * i + i / 5 + 1) % chars.len()])
                    .collect::<String>();

                compare_strings(&a, &b);
                compare_strings(&b, &a);
            }
        }
    }
}

#[test]
fn generated_pairs() {
    // Use a fixed seed so failures reproduce across targets and test runs.
    let mut state = 1u64;
    let mut next = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 32) as usize
    };
    let alphabet = [
        'a',
        'b',
        'c',
        'd',
        'e',
        '\0',
        ' ',
        'é',
        '🦀',
        '香',
        '\u{301}',
        '\u{10ffff}',
        'è',
        '🍀',
        '\u{3000}',
    ];
    let cases = if cfg!(debug_assertions) { 64 } else { 20_000 };

    for i in 0..cases {
        let size = [2, 7, alphabet.len()][i % 3];
        let len = next() % 290;
        let other_len = if i % 5 == 0 { len } else { next() % 280 };
        let mut input = |n| (0..n).map(|_| alphabet[next() % size]).collect::<String>();
        let a = input(len);
        let b = input(other_len);
        let pad = input(if i % 7 == 0 { 16 } else { 0 });
        let a = format!("{pad}{a}{pad}");
        let b = format!("{pad}{b}{pad}");

        compare_strings(&a, &b);
        compare_strings(&b, &a);
    }
}

#[test]
fn hamming_error_text() {
    let actual = strsimd::hamming("aa", "é").unwrap_err();
    let expected = strsim::hamming("aa", "é").unwrap_err();
    assert_eq!(actual.to_string(), expected.to_string());
    assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
}

#[test]
fn unicode_and_repeated_characters() {
    for (a, b) in [
        ("\0a\0", "a\0\0"),
        ("\t\r\n\u{a0}", "\u{2003}\u{3000}"),
        ("  aé \u{2003}éb", "aééb"),
        ("é", "e\u{301}"),
        ("\u{10ffff}x", "x\u{10ffff}"),
        ("👩‍💻", "👨‍💻"),
        ("aaaaabaaaa", "baaaaaaaba"),
        ("ca", "abc"),
        ("a cat", "an abct"),
    ] {
        compare_strings(a, b);
        compare_strings(b, a);
    }
}

#[test]
fn benchmark_inputs() {
    for (a, b) in [
        ("kitten", "sitting"),
        ("café", "caffè"),
        ("martha", "marhta"),
        (
            "Philosopher Friedrich Nietzsche",
            "Philosopher Jean-Paul Sartre",
        ),
        (&"öঙ香🦀".repeat(32), &"香é🦀ঙ".repeat(32)),
        ("kitten", &"sitting".repeat(128)),
    ] {
        compare_strings(a, b);
        compare_strings(b, a);
    }

    for len in [16, 64, 256, 1024] {
        let a = "ACGTAGCT".repeat(len / 8);
        let b = "GCTACGTA".repeat(len / 8);
        compare_strings(&a, &b);
        compare_strings(&b, &a);
    }

    for (ends, a, b) in [
        ("abcd".repeat(32), "kitten", "sitting"),
        ("the quick brown ".repeat(8), "martha", "marhta"),
    ] {
        let a = format!("{ends}{a}{ends}");
        let b = format!("{ends}{b}{ends}");
        compare_strings(&a, &b);
        compare_strings(&b, &a);
    }

    assert_eq!(
        strsimd::generic_levenshtein(&[0u8; 30], &[7u8; 31]),
        strsim::generic_levenshtein(&[0u8; 30], &[7u8; 31])
    );
}

#[test]
fn repeated_bigrams_at_simd_limit() {
    for (ch, limit) in [('a', 256), ('香', 64)] {
        for len in [limit - 1, limit, limit + 1] {
            let repeated = ch.to_string().repeat(len);
            let a = format!("b{repeated}");
            let b = format!("{repeated}a");
            assert_score!(sorensen_dice, &a, &b);
            assert_score!(sorensen_dice, &b, &a);
        }
    }
}
