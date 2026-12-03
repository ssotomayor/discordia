//! A colour as the accent pickers hold it: six hex digits in, hue, saturation and value inside.

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Color {
    pub(crate) hue: f64,
    pub(crate) saturation: f64,
    pub(crate) value: f64,
}

impl Color {
    pub(crate) fn parse(hex: &str) -> Option<Self> {
        let hex = hex.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let number = u32::from_str_radix(hex, 16).ok()?;
        Some(Self::rgb([
            (number >> 16) as u8,
            (number >> 8) as u8,
            number as u8,
        ]))
    }

    pub(crate) fn rgb(rgb: [u8; 3]) -> Self {
        let [r, g, b] = rgb.map(|v| f64::from(v) / 255.0);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let hue = if delta == 0.0 {
            0.0
        } else if max == r {
            60.0 * ((g - b) / delta).rem_euclid(6.0)
        } else if max == g {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        Self {
            hue,
            saturation: if max == 0.0 { 0.0 } else { delta / max },
            value: max,
        }
    }

    pub(crate) fn channels(self) -> [u8; 3] {
        let chroma = self.value * self.saturation;
        let x = chroma * (1.0 - ((self.hue / 60.0).rem_euclid(2.0) - 1.0).abs());
        let rgb = match (self.hue.rem_euclid(360.0) / 60.0) as u8 {
            0 => [chroma, x, 0.0],
            1 => [x, chroma, 0.0],
            2 => [0.0, chroma, x],
            3 => [0.0, x, chroma],
            4 => [x, 0.0, chroma],
            _ => [chroma, 0.0, x],
        };
        rgb.map(|v| {
            ((v + self.value - chroma) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8
        })
    }

    pub(crate) fn hex(self) -> String {
        let [r, g, b] = self.channels();
        format!("#{r:02x}{g:02x}{b:02x}")
    }
}

/// The guild accent dialog's Apply: sent only when it changes and I may manage the guild.
pub(crate) fn guild_accent_change(
    s: &crate::state::AppState,
    guild_id: crate::protocol::Id,
    accent: Option<String>,
) -> Option<crate::protocol::ClientMessage> {
    let current = s.guilds.iter().find(|g| g.id == guild_id);
    let changed = current.is_some_and(|g| g.accent != accent)
        && s.can(guild_id, crate::protocol::Permission::ManageGuild);
    changed.then_some(crate::protocol::ClientMessage::SetGuildAccent { guild_id, accent })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_hex_round_trips_and_invalid_values_are_refused() {
        for r in [0, 51, 128, 224, 255] {
            for g in [0, 40, 160, 255] {
                for b in [0, 106, 200, 255] {
                    let color = Color::rgb([r, g, b]);
                    assert_eq!(color.channels(), [r, g, b]);
                    assert_eq!(Color::parse(&color.hex()).unwrap().channels(), [r, g, b]);
                }
            }
        }
        for invalid in [
            "",
            "#fff",
            "#zzzzzz",
            "#fffffff",
            "#+00123",
            "#é1234",
            "#000000; color:red",
        ] {
            assert!(Color::parse(invalid).is_none());
        }
    }
}
