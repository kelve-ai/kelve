//! kelve's one model: a small embedding model, built into kelve, for
//! matching what's happening in the agent's work to the person's lines
//! (`matching`). It's MinishLab's potion-base-8M (MIT), a static model2vec
//! model: a text's vector is the mean of its tokens' rows, normalised.
//! It runs here, on any machine, with no GPU, no network and no download,
//! in microseconds a text; nothing it reads goes anywhere.
//!
//! The model's files are in `crates/core/model/potion-base-8M`, as
//! MinishLab published them, with its licence, but for its one tensor,
//! kept as 16-bit floats rather than 32 to halve what it adds to kelve
//! (rounded to the nearest once, with numpy's `astype(float16)`; each row
//! is widened back to 32 bits as it's read). Its tokenizer is BERT's
//! (lower-cased, accents stripped, words split at spaces and punctuation,
//! then WordPiece), written here in full rather than taken from a crate:
//! what model2vec's Python library gives from the published 32-bit
//! weights is matched to 1e-4 still (`tests/`).
//! No IO: the files are compiled in; nothing panics on any text.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

/// The model, as vectors kept with it name it: when it changes, every kept
/// vector is made again.
pub const MODEL: &str = "minishlab/potion-base-8M@bf8b0566/f16";

/// How many numbers a vector has.
pub const DIM: usize = 256;

/// A text's vector: unit length, or all zeros for a text with no words the
/// model knows.
pub type Vector = [f32; DIM];

const TOKENIZER: &str = include_str!("../model/potion-base-8M/tokenizer.json");
const WEIGHTS: &[u8] = include_bytes!("../model/potion-base-8M/model.safetensors");

/// The most tokens of a text that are read, as model2vec reads them.
const MOST_TOKENS: usize = 512;

/// The model, read from its files once, the first time it's used.
static LOADED: LazyLock<Option<Model>> = LazyLock::new(Model::load);

/// A text's vector.
pub fn embed(text: &str) -> Vector {
    match LOADED.as_ref() {
        Some(m) => m.embed(text),
        None => [0.0; DIM],
    }
}

/// Whether the model built in reads: it always should. A test says so.
pub fn ready() -> bool {
    LOADED.is_some()
}

/// The cosine similarity of two vectors of unit length.
pub fn cosine(a: &Vector, b: &Vector) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// A vector as the store keeps it: its numbers, little-endian.
pub fn to_bytes(v: &Vector) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A vector the store kept; None when it isn't one.
pub fn from_bytes(bytes: &[u8]) -> Option<Vector> {
    if bytes.len() != DIM * 4 {
        return None;
    }
    let mut v = [0.0; DIM];
    for (x, b) in v.iter_mut().zip(bytes.as_chunks::<4>().0) {
        *x = f32::from_le_bytes(*b);
    }
    Some(v)
}

/// The tokenizer's file, as much of it as kelve reads.
#[derive(Deserialize)]
struct File<'a> {
    #[serde(borrow)]
    model: WordPiece<'a>,
}

#[derive(Deserialize)]
struct WordPiece<'a> {
    #[serde(borrow)]
    unk_token: Cow<'a, str>,
    #[serde(borrow)]
    continuing_subword_prefix: Cow<'a, str>,
    max_input_chars_per_word: usize,
    #[serde(borrow)]
    vocab: HashMap<Cow<'a, str>, u32>,
}

/// The model, ready to read text with.
struct Model {
    vocab: HashMap<Cow<'static, str>, u32>,
    unk: Option<u32>,
    prefix: String,
    longest_word: usize,
    /// The most characters of a text read, as model2vec cuts it: its most
    /// tokens times the median token's length.
    most_chars: usize,
    /// The rows, one a token, each `DIM` little-endian 16-bit floats.
    rows: &'static [u8],
}

impl Model {
    fn load() -> Option<Model> {
        let file: File<'static> = serde_json::from_str(TOKENIZER).ok()?;
        let wp = file.model;
        let rows = rows(WEIGHTS, wp.vocab.len())?;
        let mut lengths: Vec<usize> = wp.vocab.keys().map(|t| t.chars().count()).collect();
        lengths.sort_unstable();
        let median = match lengths.len() {
            0 => return None,
            n if n % 2 == 1 => lengths[n / 2] as f64,
            n => (lengths[n / 2 - 1] + lengths[n / 2]) as f64 / 2.0,
        };
        Some(Model {
            unk: wp.vocab.get(wp.unk_token.as_ref()).copied(),
            prefix: wp.continuing_subword_prefix.into_owned(),
            longest_word: wp.max_input_chars_per_word,
            most_chars: MOST_TOKENS * median.floor() as usize,
            vocab: wp.vocab,
            rows,
        })
    }

    fn embed(&self, text: &str) -> Vector {
        let mut sum = [0.0f64; DIM];
        let mut n = 0usize;
        for id in self.tokens(text) {
            let at = id as usize * DIM * 2;
            let Some(row) = self.rows.get(at..at + DIM * 2) else {
                continue;
            };
            for (s, b) in sum.iter_mut().zip(row.as_chunks::<2>().0) {
                *s += f64::from(widen(u16::from_le_bytes(*b)));
            }
            n += 1;
        }
        let mut v = [0.0f32; DIM];
        if n == 0 {
            return v;
        }
        for (x, s) in v.iter_mut().zip(sum) {
            *x = (s / n as f64) as f32;
        }
        let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt() + 1e-32;
        for x in &mut v {
            *x /= norm;
        }
        v
    }

    /// A text's tokens, as model2vec takes them: the text cut to its most
    /// characters, normalised and split as BERT's tokenizer does, each word
    /// in WordPiece's longest pieces, the first `MOST_TOKENS`, then the
    /// unknown ones left out.
    fn tokens(&self, text: &str) -> Vec<u32> {
        let cut: String = text.chars().take(self.most_chars).collect();
        let mut out = Vec::new();
        for word in pre_tokenize(&normalize(&cut)) {
            if out.len() >= MOST_TOKENS {
                break;
            }
            self.word_pieces(&word, &mut out);
        }
        out.truncate(MOST_TOKENS);
        out.retain(|id| Some(*id) != self.unk);
        out
    }

    /// One word as WordPiece reads it: the longest piece in the vocabulary
    /// from its start, then the longest from where that ended, as
    /// `##piece`; the unknown token for the whole word when any part can't
    /// be read, or it's too long.
    fn word_pieces(&self, word: &str, out: &mut Vec<u32>) {
        let unknown = |out: &mut Vec<u32>| out.extend(self.unk);
        if word.chars().count() > self.longest_word {
            return unknown(out);
        }
        let mut pieces = Vec::new();
        let mut start = 0;
        let mut piece = String::new();
        while start < word.len() {
            let mut end = word.len();
            let mut found = None;
            while start < end {
                piece.clear();
                if start > 0 {
                    piece.push_str(&self.prefix);
                }
                piece.push_str(&word[start..end]);
                if let Some(id) = self.vocab.get(piece.as_str()) {
                    found = Some(*id);
                    break;
                }
                end = word[..end]
                    .char_indices()
                    .next_back()
                    .map_or(start, |(i, _)| i);
            }
            match found {
                Some(id) => pieces.push(id),
                None => return unknown(out),
            }
            start = end;
        }
        out.extend(pieces);
    }
}

/// The embedding's rows, from the model's safetensors file: its one
/// tensor, `embeddings`, 16-bit floats, a row a token of the vocabulary.
fn rows(file: &'static [u8], tokens: usize) -> Option<&'static [u8]> {
    let size = u64::from_le_bytes(file.get(..8)?.try_into().ok()?);
    let size = usize::try_from(size).ok()?;
    let header: serde_json::Value = serde_json::from_slice(file.get(8..8 + size)?).ok()?;
    let tensor = header.get("embeddings")?;
    let shape: Vec<u64> = serde_json::from_value(tensor.get("shape")?.clone()).ok()?;
    let offsets: Vec<usize> = serde_json::from_value(tensor.get("data_offsets")?.clone()).ok()?;
    if tensor.get("dtype")?.as_str()? != "F16"
        || shape != [tokens as u64, DIM as u64]
        || offsets.len() != 2
        || offsets[1].checked_sub(offsets[0])? != tokens * DIM * 2
    {
        return None;
    }
    let data = file.get(8 + size..)?;
    data.get(offsets[0]..offsets[1])
}

/// A 16-bit float (IEEE 754 half precision) as the 32-bit float it is
/// exactly.
fn widen(half: u16) -> f32 {
    let sign = u32::from(half & 0x8000) << 16;
    let exponent = u32::from((half >> 10) & 0x1f);
    let mantissa = u32::from(half & 0x3ff);
    match exponent {
        // Zero, or too small for the exponent: the mantissa times 2^-24.
        0 => {
            let v = mantissa as f32 / (1u32 << 24) as f32;
            if sign == 0 { v } else { -v }
        }
        // Infinity, or not a number.
        0x1f => f32::from_bits(sign | 0x7f80_0000 | (mantissa << 13)),
        _ => f32::from_bits(sign | ((exponent + 127 - 15) << 23) | (mantissa << 13)),
    }
}

/// Text as BERT's normaliser leaves it: control characters dropped, every
/// kind of space a space, Chinese characters spaced apart, accents
/// stripped and everything lower-cased.
fn normalize(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\0' || c == '\u{fffd}' || control(c) {
            continue;
        }
        if space(c) {
            clean.push(' ');
        } else if chinese(c) {
            clean.push(' ');
            clean.push(c);
            clean.push(' ');
        } else {
            clean.push(c);
        }
    }
    let mut out = String::with_capacity(clean.len());
    for c in clean
        .nfd()
        .filter(|c| c.general_category() != GeneralCategory::NonspacingMark)
    {
        out.extend(c.to_lowercase());
    }
    out
}

fn space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r') || c.is_whitespace()
}

/// Control characters, as BERT's tokenizer counts them: every "other"
/// (control, format, unassigned, private use, surrogate) but tabs and new
/// lines.
fn control(c: char) -> bool {
    !matches!(c, '\t' | '\n' | '\r') && c.general_category_group() == GeneralCategoryGroup::Other
}

fn chinese(c: char) -> bool {
    matches!(c as u32,
        0x4E00..=0x9FFF
        | 0x3400..=0x4DBF
        | 0x20000..=0x2A6DF
        | 0x2A700..=0x2B73F
        | 0x2B740..=0x2B81F
        | 0x2B920..=0x2CEAF
        | 0xF900..=0xFAFF
        | 0x2F800..=0x2FA1F)
}

fn punctuation(c: char) -> bool {
    c.is_ascii_punctuation() || c.general_category_group() == GeneralCategoryGroup::Punctuation
}

/// Normalised text in words as BERT's pre-tokenizer splits it: at spaces,
/// which go, and around each punctuation mark, which stays a word alone.
fn pre_tokenize(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    for c in text.chars() {
        if c.is_whitespace() {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
        } else if punctuation(c) {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            out.push(c.to_string());
        } else {
            word.push(c);
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_model_built_in_reads() {
        assert!(ready());
        let v = embed("Ask before adding a dependency.");
        let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5, "{norm}");
        assert_eq!(from_bytes(&to_bytes(&v)), Some(v));
        assert_eq!(from_bytes(&[0; 3]), None);
    }

    #[test]
    fn half_floats_widen_exactly() {
        for (half, f) in [
            (0x0000, 0.0),
            (0x3c00, 1.0),
            (0xc000, -2.0),
            (0x3555, 0.333_251_95),
            (0x7bff, 65504.0),
            (0x0001, 5.960_464_5e-8),
            (0x8400, -6.103_515_6e-5),
        ] {
            assert_eq!(widen(half), f, "{half:#06x}");
        }
        assert_eq!(widen(0x7c00), f32::INFINITY);
        assert!(widen(0x7e00).is_nan());
    }

    #[test]
    fn text_with_no_words_it_knows_is_all_zeros() {
        for t in ["", "   ", "\u{0}\u{fffd}", "\u{e000}"] {
            assert_eq!(embed(t), [0.0; DIM], "{t:?}");
        }
    }

    #[test]
    fn like_texts_are_nearer_than_unlike_ones() {
        let a = embed("Run the tests before you say it's done.");
        let b = embed("Check the test suite passes before handing the work back.");
        let c = embed("What's the capital of France?");
        assert!(cosine(&a, &b) > cosine(&a, &c) + 0.1);
    }

    #[test]
    fn bert_splits_words_as_its_tokenizer_does() {
        assert_eq!(normalize("Café\tNAÏVE\u{200b}x"), "cafe naivex");
        assert_eq!(
            pre_tokenize("don't stop—it's x²!"),
            ["don", "'", "t", "stop", "—", "it", "'", "s", "x²", "!"]
        );
        assert_eq!(pre_tokenize(&normalize("中文ab")), ["中", "文", "ab"]);
    }

    #[test]
    fn no_text_makes_it_panic() {
        let long = "word ".repeat(10_000);
        let odd = "x".repeat(500);
        for t in [
            long.as_str(),
            odd.as_str(),
            "🦀🦀🦀",
            "\u{10ffff}",
            "a\u{0301}\u{0301}",
        ] {
            let _ = embed(t);
        }
    }
}
