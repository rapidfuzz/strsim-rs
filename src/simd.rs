use std::borrow::Cow;

use fearless_simd::{dispatch, prelude::*, u32x16, u8x16, u8x64, Level};

use super::{generic_levenshtein, StringWrapper};

pub(super) fn hamming(a: &[u8], b: &[u8]) -> usize {
    dispatch!(Level::new(), simd => mismatches(simd, a, b))
}

#[inline(always)]
fn mismatches<S: Simd>(simd: S, a: &[u8], b: &[u8]) -> usize {
    let (a, a_tail) = a.as_chunks::<16>();
    let (b, b_tail) = b.as_chunks::<16>();
    let mut count = 0;

    for (&x, &y) in a.iter().zip(b) {
        let mask = u8x16::load_array(simd, x).simd_ne(y);
        count += mask.to_bitmask().count_ones() as usize;
    }

    count + a_tail.iter().zip(b_tail).filter(|(x, y)| x != y).count()
}

// Each lane must hold one Unicode scalar value, even for mixed inputs.
macro_rules! dispatch_chars {
    ($level:expr, $a:ident, $b:ident, $kernel:ident $(, $param:ident)*) => {{
        if $a.is_ascii() && $b.is_ascii() {
            dispatch!($level, simd => $kernel::<_, u8x64<_> $(, $param)*>(simd, $a.as_bytes(), $b.as_bytes()))
        } else {
            let mut a_buf = [0; 64];
            let mut b_buf = [0; 64];
            let a = codepoints($a, &mut a_buf);
            let b = codepoints($b, &mut b_buf);

            dispatch!($level, simd => $kernel::<_, u32x16<_> $(, $param)*>(simd, &a, &b))
        }
    }};
}

pub(super) fn edit_distance<const OSA: bool>(a: &str, b: &str) -> usize {
    let (a, b) = trim_common(a, b);

    if a.is_empty() {
        return b.chars().count();
    }

    if b.is_empty() {
        return a.chars().count();
    }

    let level = Level::new();
    if !OSA && level.is_fallback() {
        return generic_levenshtein(&StringWrapper(a), &StringWrapper(b));
    }

    dispatch_chars!(level, a, b, distance, OSA)
}

// A shared prefix or suffix cannot change the minimum edit cost. Only remove
// complete characters, even when two UTF-8 encodings share some bytes.
pub(super) fn trim_common<'a, 'b>(a: &'a str, b: &'b str) -> (&'a str, &'b str) {
    dispatch!(Level::new(), simd => {
        let mut start = common_bytes::<_, false>(simd, a.as_bytes(), b.as_bytes());
        while !a.is_char_boundary(start) {
            start -= 1;
        }

        let a = &a[start..];
        let b = &b[start..];
        let mut end = common_bytes::<_, true>(simd, a.as_bytes(), b.as_bytes());
        while !a.is_char_boundary(a.len() - end) {
            end -= 1;
        }

        (&a[..a.len() - end], &b[..b.len() - end])
    })
}

#[inline(always)]
fn common_bytes<S: Simd, const REVERSE: bool>(simd: S, a: &[u8], b: &[u8]) -> usize {
    let len = a.len().min(b.len());
    let mut offset = 0;

    while offset + 16 <= len {
        let load = |s: &[u8]| {
            let i = if REVERSE {
                s.len() - offset - 16
            } else {
                offset
            };
            u8x16::from_slice(simd, &s[i..i + 16])
        };
        let diff = load(a).simd_ne(load(b)).to_bitmask() as u16;
        if diff != 0 {
            let same = if REVERSE {
                diff.leading_zeros()
            } else {
                diff.trailing_zeros()
            };
            return offset + same as usize;
        }
        offset += 16;
    }

    while offset < len {
        let byte = |s: &[u8]| {
            s[if REVERSE {
                s.len() - 1 - offset
            } else {
                offset
            }]
        };
        if byte(a) != byte(b) {
            break;
        }
        offset += 1;
    }

    offset
}

pub(super) fn jaro(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }

    if a.is_empty() || b.is_empty() {
        return 0.0;
    }

    dispatch_chars!(Level::new(), a, b, jaro_similarity)
}

fn codepoints<'a>(s: &str, buffer: &'a mut [u32]) -> Cow<'a, [u32]> {
    if s.len() > buffer.len() {
        return Cow::Owned(s.chars().map(u32::from).collect());
    }

    let mut len = 0;
    for ch in s.chars() {
        buffer[len] = u32::from(ch);
        len += 1;
    }

    Cow::Borrowed(&buffer[..len])
}

// Callers ignore lanes past the end of a partial block.
#[inline(always)]
fn padded<S: Simd, V: SimdBase<S>>(simd: S, rows: &[V::Element]) -> V {
    let mut pattern = V::splat(simd, rows[0]);
    pattern.as_mut_slice()[..rows.len()].copy_from_slice(rows);
    pattern
}

#[inline(always)]
fn jaro_similarity<S: Simd, V: SimdBase<S>>(simd: S, a: &[V::Element], b: &[V::Element]) -> f64 {
    let radius = (a.len().max(b.len()) / 2).saturating_sub(1);
    let mut single;
    let mut many;
    let blocks = if b.len() <= V::LEN {
        single = [(padded::<S, V>(simd, b), 0u64)];
        &mut single[..]
    } else {
        many = b
            .chunks(V::LEN)
            .map(|chunk| (padded::<S, V>(simd, chunk), 0u64))
            .collect::<Vec<_>>();
        &mut many[..]
    };

    let mut short = [a[0]; 64];
    let mut long;
    let limit = a.len().min(b.len());
    let matched = if limit <= short.len() {
        &mut short[..limit]
    } else {
        long = vec![a[0]; limit];
        &mut long[..]
    };
    let mut count = 0;

    for (i, &symbol) in a.iter().enumerate() {
        let start = i.saturating_sub(radius);
        let end = b.len().min(i + radius + 1);
        if start >= end {
            break;
        }

        // Jaro takes the first unused occurrence inside the search window.
        let first = start / V::LEN;
        let mut allowed = u64::MAX << (start % V::LEN);
        for (offset, (pattern, used)) in blocks[first..end.div_ceil(V::LEN)].iter_mut().enumerate()
        {
            let candidates = pattern.simd_eq(symbol).to_bitmask() & !*used & allowed;
            if candidates != 0 {
                let lane = candidates.trailing_zeros() as usize;
                if (first + offset) * V::LEN + lane < end {
                    *used |= 1 << lane;
                    matched[count] = symbol;
                    count += 1;
                }
                break;
            }
            allowed = u64::MAX;
        }
    }

    // Compare the two matched sequences in their original order.
    let b_matches = b.iter().enumerate().filter_map(|(i, symbol)| {
        let used = blocks[i / V::LEN].1;
        (used & (1 << (i % V::LEN)) != 0).then_some(symbol)
    });
    let mismatches = matched[..count]
        .iter()
        .zip(b_matches)
        .filter(|(x, y)| x != y)
        .count();

    super::jaro_score(a.len(), b.len(), count, mismatches)
}

// Bound the work per bigram. The hash table scales better for long inputs.
const MAX_BIGRAM_BLOCKS: usize = 4;

pub(super) fn bigram_intersection(a: &str, b: &str) -> Option<usize> {
    // Avoid decoding long UTF-8 inputs into temporary vectors.
    if a.len().max(b.len()) > MAX_BIGRAM_BLOCKS * 64 + 1 {
        return None;
    }

    dispatch_chars!(Level::new(), a, b, match_bigrams)
}

#[inline(always)]
fn match_bigrams<S: Simd, V: SimdBase<S>>(
    simd: S,
    a: &[V::Element],
    b: &[V::Element],
) -> Option<usize> {
    let (a, b) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if a.len() < 2 {
        return Some(0);
    }
    if a.len() - 1 > MAX_BIGRAM_BLOCKS * V::LEN {
        return None;
    }

    // Each lane holds the two characters at one bigram position. Clear its
    // bit after a match so repeated bigrams count only up to their frequency.
    let mut blocks = a[..a.len() - 1]
        .chunks(V::LEN)
        .zip(a[1..].chunks(V::LEN))
        .map(|(x, y)| {
            let available = u64::MAX >> (64 - x.len());
            (padded::<S, V>(simd, x), padded::<S, V>(simd, y), available)
        })
        .collect::<Vec<_>>();

    let mut count = 0;
    for pair in b.windows(2) {
        for (x, y, available) in &mut blocks {
            let matches = (x.simd_eq(pair[0]) & y.simd_eq(pair[1])).to_bitmask() & *available;
            if matches != 0 {
                *available &= !(1 << matches.trailing_zeros());
                count += 1;
                break;
            }
        }
    }
    Some(count)
}

#[derive(Clone, Copy)]
struct Edge {
    delta: i8,
    swap: bool,
}

// Myers' bit-vector algorithm. Each bit represents one row of the edit matrix.
// SIMD comparisons produce the match bits for a whole block of rows at once.
#[inline(always)]
fn distance<S: Simd, V: SimdBase<S>, const OSA: bool>(
    simd: S,
    a: &[V::Element],
    b: &[V::Element],
) -> usize {
    let (a, b) = if a.len() >= b.len() { (a, b) } else { (b, a) };

    // Horizontal differences on the top edge start at +1. Each block replaces
    // them with the differences on its bottom edge for the next block.
    let initial = Edge {
        delta: 1,
        swap: false,
    };
    let mut stack = [initial; 64];
    let mut heap;
    let horizontal = if b.len() <= stack.len() {
        &mut stack[..b.len()]
    } else {
        heap = vec![initial; b.len()];
        &mut heap[..]
    };

    let mut distance = b.len();

    for rows in a.chunks(V::LEN) {
        let pattern = padded::<S, V>(simd, rows);
        let last = 1u64 << (rows.len() - 1);

        // The left edge has only positive vertical differences.
        let mut positive = u64::MAX;
        let mut negative = 0u64;
        let mut prev_matches = 0;
        let mut prev_zero = 0;

        for (&symbol, edge) in b.iter().zip(horizontal.iter_mut()) {
            let mut matches = pattern.simd_eq(symbol).to_bitmask();

            if OSA {
                // A swap can replace a substitution on the previous diagonal.
                // Carry the last row's candidate into the next block.
                let candidates = matches & !prev_zero;
                let swaps = ((candidates << 1) | u64::from(edge.swap)) & prev_matches;
                edge.swap = candidates & last != 0;
                prev_matches = matches;
                matches |= swaps;
            }

            let vertical = matches | negative;
            let carry_neg = u64::from(edge.delta < 0);
            let carry_pos = u64::from(edge.delta > 0);

            // Addition propagates matches through runs of positive bits.
            let eq = matches | carry_neg;
            let propagated = ((eq & positive).wrapping_add(positive) ^ positive) | eq;
            prev_zero = propagated | negative;
            let plus = negative | !(propagated | positive);
            let minus = positive & propagated;

            edge.delta = i8::from(plus & last != 0) - i8::from(minus & last != 0);

            let plus = (plus << 1) | carry_pos;
            let minus = (minus << 1) | carry_neg;
            positive = minus | !(vertical | plus);
            negative = plus & vertical;
        }

        // Follow the right edge down to the last real row. Ignore padding.
        let mask = last | (last - 1);
        distance += (positive & mask).count_ones() as usize;
        distance -= (negative & mask).count_ones() as usize;
    }

    distance
}
