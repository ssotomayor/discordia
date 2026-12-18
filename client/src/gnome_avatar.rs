//! The picture of someone who has not set one: the brand's gnome, its hat in a
//! colour the key picks, so it differs between people and stays theirs.
//! `android-native`'s `GnomeAvatar.kt` ports this; change both together.

use std::sync::LazyLock;

const MARK: &str = include_str!("../assets/brand/gromi-mark-small.svg");
const BRAND_HAT: &str = "#a70638";

/// Hat, then the ground behind it: the hat washed a quarter into the brand cream,
/// light under both themes so the mark's dark outline reads on it.
pub(crate) const HATS: [(&str, &str); 8] = [
    ("#A70638", "#E9B7B4"),
    ("#D9480F", "#F6C8AA"),
    ("#D99A0B", "#F6DCA8"),
    ("#3F9E4D", "#CFDDB9"),
    ("#168F8F", "#C5D9CA"),
    ("#2F6FD6", "#CBD1DB"),
    ("#7A4CD9", "#DEC8DC"),
    ("#C7367F", "#F1C3C6"),
];

/// The key's first byte; a name, where no key is known, sums its bytes instead.
pub(crate) fn hat_of(key: &str) -> usize {
    let byte = key
        .get(..2)
        .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))
        .and_then(|h| u8::from_str_radix(h, 16).ok())
        .unwrap_or_else(|| key.bytes().fold(0u8, |sum, b| sum.wrapping_add(b)));
    usize::from(byte) % HATS.len()
}

static SVGS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let paths = MARK.split_once("</title>").map_or(MARK, |(_, rest)| rest);
    HATS.iter()
        .map(|(hat, ground)| {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="20 8 274 274" aria-hidden="true" fill-rule="evenodd"><rect x="20" y="8" width="274" height="274" fill="{ground}"/>{}"#,
                paths.replace(BRAND_HAT, hat)
            )
        })
        .collect()
});

pub(crate) fn svg(key: &str) -> &'static str {
    &SVGS[hat_of(key)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brand_mark_still_has_one_hat_to_recolour() {
        assert_eq!(MARK.matches(BRAND_HAT).count(), 1);
        for (i, (hat, _)) in HATS.iter().enumerate() {
            assert!(SVGS[i].contains(hat) && !SVGS[i].contains(BRAND_HAT));
        }
    }

    #[test]
    fn a_key_picks_by_its_first_byte_and_a_name_by_its_bytes() {
        assert_eq!(hat_of("0a7f"), 10 % HATS.len());
        assert_eq!(hat_of("ffee"), 255 % HATS.len());
        assert_eq!(hat_of("ab"), hat_of("abcdef"));
        assert_eq!(
            hat_of("zoe"),
            usize::from(b'z'.wrapping_add(b'o').wrapping_add(b'e')) % HATS.len()
        );
        assert_eq!(hat_of(""), 0);
    }
}
