//! Compare the string metrics with the original implementations.

use divan::{black_box, Bencher};

fn main() {
    divan::main();
}

#[derive(Clone, Copy, Debug)]
enum Case {
    Short,
    Ascii,
    Unicode,
    SharedEnds,
}

impl Case {
    fn inputs(self) -> (String, String) {
        match self {
            Self::Short => ("martha".into(), "marhta".into()),
            Self::Ascii => ("ACGTAGCT".repeat(32), "GCTACGTA".repeat(32)),
            Self::Unicode => ("öঙ香🦀".repeat(32), "香é🦀ঙ".repeat(32)),
            Self::SharedEnds => {
                let end = "the quick brown ".repeat(8);
                (format!("{end}martha{end}"), format!("{end}marhta{end}"))
            }
        }
    }
}

macro_rules! compare {
    ($metric:ident) => {
        mod $metric {
            use super::*;

            const CASES: &[Case] = &[Case::Short, Case::Ascii, Case::Unicode, Case::SharedEnds];

            #[divan::bench(args = CASES)]
            fn strsim(bencher: Bencher, case: Case) {
                let (a, b) = case.inputs();

                bencher.bench(|| strsim::$metric(black_box(&a), black_box(&b)));
            }

            #[divan::bench(args = CASES)]
            fn strsimd(bencher: Bencher, case: Case) {
                let (a, b) = case.inputs();

                bencher.bench(|| strsimd::$metric(black_box(&a), black_box(&b)));
            }
        }
    };
}

compare!(hamming);
compare!(jaro);
compare!(jaro_winkler);
compare!(normalized_levenshtein);
compare!(osa_distance);
compare!(damerau_levenshtein);
compare!(normalized_damerau_levenshtein);
compare!(sorensen_dice);

#[divan::bench]
fn levenshtein_on_u8() -> usize {
    strsimd::generic_levenshtein(black_box(&[0u8; 30]), black_box(&[7u8; 31]))
}
