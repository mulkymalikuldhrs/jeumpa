//! jeumpa-aceh — Bahasa Aceh detection and word extraction, fully offline.
//!
//! Ported from JeumpaLM (`src/python/aceh.py`) with the network parts left
//! behind: no translation endpoint, no dictionary scraping, no HTTP server.
//! What survives is the part a local decision engine can actually use —
//! the lexicon, the ratio-based detector, and the suffix rules.
//!
//! Piagam #6: no server, no account, no network. This crate has no
//! dependencies at all.

mod lexicon;

pub use lexicon::LEXICON;

/// Confidence at or above this is reported as Bahasa Aceh.
/// Same threshold as JeumpaLM's `enrich_prompt`.
pub const DETECT_THRESHOLD: f32 = 0.15;

/// Result of looking at one piece of text.
#[derive(Debug, Clone, PartialEq)]
pub struct Detection {
    /// Matched words divided by total words, rounded to 4 decimals.
    pub confidence: f32,
    /// `confidence >= DETECT_THRESHOLD`.
    pub detected: bool,
    /// Distinct matched words, in order of first appearance.
    pub matched: Vec<String>,
    /// Number of words considered.
    pub total: usize,
}

/// Split text into lowercase words. Letters, `-` and `'` are kept; everything
/// else separates words. Accented letters count as letters.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_alphabetic() || ch == '-' || ch == '\'' {
            for low in ch.to_lowercase() {
                cur.push(low);
            }
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// A word is Aceh when it is in the lexicon or carries an Aceh suffix.
pub fn is_aceh_word(word: &str) -> bool {
    LEXICON.contains(&word) || word.ends_with("nyan") || word.ends_with("nyoe")
}

/// Share of words that look like Bahasa Aceh. Empty text scores `0.0`.
pub fn detect(text: &str) -> f32 {
    analyse(text).confidence
}

/// Confidence plus the matched words, for callers that want to show evidence.
pub fn analyse(text: &str) -> Detection {
    let words = tokenize(text);
    if words.is_empty() {
        return Detection {
            confidence: 0.0,
            detected: false,
            matched: Vec::new(),
            total: 0,
        };
    }
    let mut matched: Vec<String> = Vec::new();
    let mut hits = 0usize;
    for w in &words {
        if is_aceh_word(w) {
            hits += 1;
            if !matched.contains(w) {
                matched.push(w.clone());
            }
        }
    }
    let confidence = ((hits as f64 / words.len() as f64) * 10_000.0).round() as f32 / 10_000.0;
    Detection {
        confidence,
        detected: confidence >= DETECT_THRESHOLD,
        matched,
        total: words.len(),
    }
}

/// How many words the built-in lexicon holds.
pub fn lexicon_size() -> usize {
    LEXICON.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_text_is_not_aceh() {
        assert_eq!(detect(""), 0.0);
        assert_eq!(tokenize("   ").len(), 0);
    }

    #[test]
    fn plain_indonesian_scores_zero() {
        let d = analyse("harga saham hari ini naik tajam");
        assert_eq!(d.confidence, 0.0);
        assert!(!d.detected);
    }

    #[test]
    fn indonesian_with_dan_is_not_aceh() {
        // `dan` used to be in the lexicon, so this sentence scored 0.3333.
        let text = "saya dan kamu pergi ke pasar";
        assert!(text.split_whitespace().any(|w| w == "dan"));
        let d = analyse(text);
        assert_eq!(d.confidence, 0.0, "matched={:?}", d.matched);
        assert!(!d.detected);
    }

    #[test]
    fn indonesian_paragraph_stays_below_threshold() {
        let text = "dalam rapat itu dan kami membahas susah dan mudah, \
                    tak ada yang lewat begitu saja di sana";
        let d = analyse(text);
        assert!(
            d.confidence < DETECT_THRESHOLD,
            "confidence={} matched={:?}",
            d.confidence,
            d.matched
        );
        assert!(!d.detected);
    }

    #[test]
    fn ordinary_indonesian_words_are_not_in_lexicon() {
        for w in [
            "dan", "dalam", "kamu", "susah", "le", "si", "tak", "sana", "kadang", "sabab",
            "sangkut", "galak", "awak",
        ] {
            assert!(!LEXICON.contains(&w), "{w} is ordinary Bahasa Indonesia");
        }
    }

    #[test]
    fn aceh_sentence_is_detected() {
        let d = analyse("peue haba gata, ka teuka u gampong nyoe?");
        assert!(d.detected, "confidence={}", d.confidence);
        assert!(d.confidence > 0.5);
        assert!(d.matched.contains(&"gata".to_string()));
    }

    #[test]
    fn suffix_rules_match() {
        assert!(is_aceh_word("ureuengnyan"));
        assert!(is_aceh_word("gampongnyoe"));
        assert!(!is_aceh_word("saham"));
    }

    #[test]
    fn lexicon_is_deduplicated() {
        let mut sorted = LEXICON.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), LEXICON.len());
        assert!(lexicon_size() > 100);
    }

    #[test]
    fn words_keep_accents_and_apostrophes() {
        assert_eq!(tokenize("H'an lôn jak"), vec!["h'an", "lôn", "jak"]);
    }
}
