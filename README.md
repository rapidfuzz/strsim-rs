# strsimd

[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)](https://github.com/rust-secure-code/safety-dance/)

`strsimd` is a fork of [strsim](https://github.com/rapidfuzz/strsim-rs).
It uses [fearless_simd](https://github.com/linebender/fearless_simd) to select
SIMD instructions automatically on supported processors.

The crate provides these [string similarity metrics] in Rust.

  - [Hamming]
  - [Levenshtein] - distance & normalized
  - [Optimal string alignment]
  - [Damerau-Levenshtein] - distance & normalized
  - [Jaro and Jaro-Winkler]
  - [Sørensen-Dice]

The normalized versions return values between `0.0` and `1.0`, where `1.0` means
an exact match.

There are also generic versions of the functions for non-string inputs.

## SIMD coverage

| Metric | SIMD operation |
| --- | --- |
| Hamming | Count different bytes in equal-length ASCII strings. Use character iteration for other inputs. |
| Levenshtein and optimal string alignment | Compare up to 64 ASCII characters or 16 Unicode scalar values per block and update the distance with bit operations. |
| Jaro and Jaro-Winkler | Search blocks for the first unused match in each character's window. |
| Damerau-Levenshtein | Skip common prefixes and suffixes. The unrestricted edit calculation is scalar. |
| Sørensen-Dice | Match pairs of adjacent characters in short strings. Use a hash table for long inputs. |

The normalized functions use the same distance calculations. Generic functions
keep their scalar implementations for arbitrary element types.

## Installation

Use Rust 1.89 or later. To use a local checkout, run this command in your project.

```sh
cargo add --path /path/to/strsimd
```

## Usage

Run `cargo doc --open` in the checkout to read the API documentation.

### Examples

```rust
extern crate strsimd;

use strsimd::{hamming, levenshtein, normalized_levenshtein, osa_distance,
             damerau_levenshtein, normalized_damerau_levenshtein, jaro,
             jaro_winkler, sorensen_dice};

fn main() {
    match hamming("hamming", "hammers") {
        Ok(distance) => assert_eq!(3, distance),
        Err(why) => panic!("{:?}", why)
    }

    assert_eq!(levenshtein("kitten", "sitting"), 3);

    assert!((normalized_levenshtein("kitten", "sitting") - 0.571).abs() < 0.001);

    assert_eq!(osa_distance("ac", "cba"), 3);

    assert_eq!(damerau_levenshtein("ac", "cba"), 2);

    assert!((normalized_damerau_levenshtein("levenshtein", "löwenbräu") - 0.272).abs() <
            0.001);

    assert!((jaro("Friedrich Nietzsche", "Jean-Paul Sartre") - 0.392).abs() <
            0.001);

    assert!((jaro_winkler("cheeseburger", "cheese fries") - 0.911).abs() <
            0.001);

    assert_eq!(sorensen_dice("web applications", "applications of the web"),
        0.7878787878787878);
}
```

Using the generic versions of the functions:

```rust
extern crate strsimd;

use strsimd::generic_levenshtein;

fn main() {
    assert_eq!(2, generic_levenshtein(&[1, 2, 3], &[0, 2, 5]));
}
```

## Contributing

If you don't want to install Rust itself, you can run `$ ./dev` for a
development CLI if you have [Docker] installed.

Run `cargo test --release --test compatibility` to compare all public metrics
with `strsim` 0.11.1. The tests compare floating-point results bit for bit.
Debug builds run a smaller set of input pairs.

Run `cargo bench --bench levenshtein` to compare `strsimd` with `strsim` 0.11.1
using Divan. Input preparation takes place outside the timed section.
Run `cargo bench --bench benches` to compare the other metrics on short strings,
ASCII, Unicode and strings with common prefixes and suffixes.

## License

[MIT](LICENSE)

[string similarity metrics]:http://en.wikipedia.org/wiki/String_metric
[Damerau-Levenshtein]:http://en.wikipedia.org/wiki/Damerau%E2%80%93Levenshtein_distance
[Jaro and Jaro-Winkler]:http://en.wikipedia.org/wiki/Jaro%E2%80%93Winkler_distance
[Levenshtein]:http://en.wikipedia.org/wiki/Levenshtein_distance
[Hamming]:http://en.wikipedia.org/wiki/Hamming_distance
[Optimal string alignment]:https://en.wikipedia.org/wiki/Damerau%E2%80%93Levenshtein_distance#Optimal_string_alignment_distance
[Sørensen-Dice]:http://en.wikipedia.org/wiki/S%C3%B8rensen%E2%80%93Dice_coefficient
[Docker]:https://docs.docker.com/engine/installation/
