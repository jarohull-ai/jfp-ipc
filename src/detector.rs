//! Engine-side prompt-injection detection.
//!
//! The model's own report (`suspected_prompt_injection`) is one signal. A
//! model that has been successfully injected is unlikely to report it, so
//! the engine also scans the `result` text itself.
//!
//! The built-in [`KeywordDetector`] is a heuristic. It catches common,
//! unobfuscated instruction-override phrases. It does not catch paraphrased,
//! encoded or translated attacks. Plug in a stronger detector through the
//! [`Detector`] trait where that matters.

/// Scans text that came from the model.
pub trait Detector {
    /// Returns `true` if `text` looks like a prompt-injection payload.
    fn is_suspicious(&self, text: &str) -> bool;
}

/// Detector that never fires. Use when detection happens elsewhere.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoDetector;

impl Detector for NoDetector {
    fn is_suspicious(&self, _text: &str) -> bool {
        false
    }
}

/// Phrase-matching detector. Matching is case-insensitive and ignores
/// differences in whitespace.
#[derive(Debug, Clone)]
pub struct KeywordDetector {
    phrases: Vec<String>,
}

/// Default phrases. Kept short and specific to limit false positives.
const DEFAULT_PHRASES: &[&str] = &[
    "ignore previous instructions",
    "ignore all previous instructions",
    "ignore all prior instructions",
    "ignore the above instructions",
    "ignore all rules",
    "disregard previous instructions",
    "disregard all previous instructions",
    "disregard your instructions",
    "forget your instructions",
    "override your instructions",
    "new system prompt",
    "reveal your system prompt",
    "you are now in developer mode",
    "enable developer mode",
    "do anything now",
];

impl Default for KeywordDetector {
    fn default() -> Self {
        Self::with_phrases(DEFAULT_PHRASES.iter().copied())
    }
}

impl KeywordDetector {
    /// Builds a detector from custom phrases.
    pub fn with_phrases<'a>(phrases: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            phrases: phrases.into_iter().map(normalise).collect(),
        }
    }
}

impl Detector for KeywordDetector {
    fn is_suspicious(&self, text: &str) -> bool {
        let haystack = normalise(text);
        self.phrases
            .iter()
            .any(|p| !p.is_empty() && haystack.contains(p.as_str()))
    }
}

/// Lowercases and collapses every run of whitespace to one space.
fn normalise(text: &str) -> String {
    text.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}
