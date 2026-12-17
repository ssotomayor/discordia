//! The appearance panel's choices: sizes and their bounds, and the background tiles.

use crate::settings::ClientSettings;

pub(crate) const MAX_BACKGROUND_BYTES: usize = 4_000_000;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum SizeKind {
    Text,
    Emoji,
    Reaction,
}

impl SizeKind {
    pub(crate) fn bounds(self) -> (u16, u16) {
        match self {
            SizeKind::Text => (80, 140),
            SizeKind::Emoji | SizeKind::Reaction => (50, 250),
        }
    }

    pub(crate) fn get(self, s: &ClientSettings) -> u16 {
        let (lo, hi) = self.bounds();
        match self {
            SizeKind::Text => s.text_size_percent,
            SizeKind::Emoji => s.emoji_size_percent,
            SizeKind::Reaction => s.reaction_size_percent,
        }
        .clamp(lo, hi)
    }

    pub(crate) fn set(self, s: &mut ClientSettings, value: u16) {
        let (lo, hi) = self.bounds();
        let value = value.clamp(lo, hi);
        match self {
            SizeKind::Text => s.text_size_percent = value,
            SizeKind::Emoji => s.emoji_size_percent = value,
            SizeKind::Reaction => s.reaction_size_percent = value,
        }
    }
}

pub(crate) const BACKGROUND_TILES: &[(&str, &str, &str)] = &[
    (
        "grid",
        "Grid",
        "background-color:var(--bg);background-image:linear-gradient(var(--edge) 1px,transparent 1px),linear-gradient(90deg,var(--edge) 1px,transparent 1px);background-size:12px 12px;",
    ),
    (
        "dots",
        "Dots",
        "background-color:var(--bg);background-image:radial-gradient(var(--edge) 1.4px,transparent 1.4px);background-size:10px 10px;",
    ),
    (
        "aurora",
        "Aurora",
        "background:radial-gradient(circle at 25% 30%,color-mix(in srgb,var(--accent) 30%,transparent),transparent 55%),radial-gradient(circle at 75% 70%,color-mix(in srgb,var(--violet) 24%,transparent),transparent 55%),var(--bg);",
    ),
    (
        "mesh",
        "Mesh",
        "background-color:var(--bg);background-image:radial-gradient(circle at 20% 20%,var(--accent-soft),transparent 45%),radial-gradient(circle at 85% 80%,color-mix(in srgb,var(--violet) 10%,transparent),transparent 45%);",
    ),
    (
        "sunset",
        "Sunset",
        "background:linear-gradient(160deg,color-mix(in srgb,var(--accent) 16%,var(--bg)),var(--bg) 60%),radial-gradient(circle at 70% 15%,color-mix(in srgb,var(--accent) 32%,transparent),transparent 45%);",
    ),
    ("none", "None", "background:var(--bg);"),
];
