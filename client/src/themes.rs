//! The app's themes: what the appearance panel offers and the root's variables.

pub struct ThemeDef {
    pub id: &'static str,
    pub label: &'static str,
    pub swatch: &'static str,
    vars: &'static str,
}

pub const THEMES: &[ThemeDef] = &[
    ThemeDef {
        id: "burrow",
        label: "Burrow",
        swatch: "#C4174E",
        vars: "--bg:#1C1220; --bg2:#2A1D2F; --panel-solid:#241828; --panel:#241828; --panel2:#2C1E31; \
               --edge:#33243A; --edge-strong:#46334D; \
               --border:#3A2A40; --border-strong:#55405C; \
               --text:#FFF2DD; --text-muted:#BBA8B8; --text-dim:#A48FA2; \
               --accent:#C4174E; --accent-soft:rgba(196,23,78,.16); --accent-strong:#F2809A; \
               --up:#6FAE5E; --success:#6FAE5E; --violet:#C79BE8; --amber:#F2C14E; --warn:#F2C14E; --danger:#FF8A7D; --on-accent:#FFF2DD; --window:#120A14;",
    },
    ThemeDef {
        id: "midnight",
        label: "Midnight",
        swatch: "#6ea8ff",
        vars: "--bg:#080b12; --bg2:#0d1220; --panel-solid:#0c111c; --panel:#0c111c; --panel2:#111827; \
               --edge:rgba(110,168,255,.16); --edge-strong:rgba(110,168,255,.45); \
               --border:rgba(110,168,255,.16); --border-strong:rgba(110,168,255,.45); \
               --text:#e8eefc; --text-muted:#8b98b5; --text-dim:#586179; \
               --accent:#6ea8ff; --accent-soft:rgba(110,168,255,.13); --accent-strong:#9cc2ff; \
               --up:#5fe0c0; --success:#5fe0c0; --violet:#a99bff; --amber:#ffcf7a; --warn:#ffcf7a; --danger:#f2777a; --on-accent:#121110; --window:#05070c;",
    },
    ThemeDef {
        id: "violet",
        label: "Violet",
        swatch: "#c084fc",
        vars: "--bg:#100a16; --bg2:#180f22; --panel-solid:#160f1e; --panel:#160f1e; --panel2:#1d1428; \
               --edge:rgba(192,132,252,.16); --edge-strong:rgba(192,132,252,.45); \
               --border:rgba(192,132,252,.16); --border-strong:rgba(192,132,252,.45); \
               --text:#f2e9fb; --text-muted:#a495b8; --text-dim:#6a5c7c; \
               --accent:#c084fc; --accent-soft:rgba(192,132,252,.13); --accent-strong:#d3a6ff; \
               --up:#6ee7b7; --success:#6ee7b7; --violet:#ff9ed8; --amber:#ffc46b; --warn:#ffc46b; --danger:#f2777a; --on-accent:#121110; --window:#09060d;",
    },
    ThemeDef {
        id: "forest",
        label: "Forest",
        swatch: "#7bd88f",
        vars: "--bg:#0a0f0b; --bg2:#0f160f; --panel-solid:#0d130d; --panel:#0d130d; --panel2:#121a12; \
               --edge:rgba(123,216,143,.16); --edge-strong:rgba(123,216,143,.42); \
               --border:rgba(123,216,143,.16); --border-strong:rgba(123,216,143,.42); \
               --text:#e9f4ea; --text-muted:#93a894; --text-dim:#5c6b5d; \
               --accent:#7bd88f; --accent-soft:rgba(123,216,143,.13); --accent-strong:#a6e8b4; \
               --up:#7bd88f; --success:#7bd88f; --violet:#b98cff; --amber:#ffc46b; --warn:#ffc46b; --danger:#f2777a; --on-accent:#121110; --window:#060907;",
    },
    ThemeDef {
        id: "meadow",
        label: "Meadow",
        swatch: "#A70638",
        vars: "--bg:#FFF2DD; --bg2:#FFFFFF; --panel-solid:#FFFFFF; --panel:#FFFFFF; --panel2:#FFF8EC; \
               --edge:#F0DFC6; --edge-strong:#DDC9AE; \
               --border:#EAD9C0; --border-strong:#CBB497; \
               --text:#370D37; --text-muted:#734F70; --text-dim:#7B5D77; \
               --accent:#A70638; --accent-soft:rgba(167,6,56,.12); --accent-strong:#8A042E; \
               --up:#357431; --success:#357431; --violet:#7B3FB8; --amber:#8F5B00; --warn:#8F5B00; --danger:#B3261E; --on-accent:#FFF2DD; --window:#EDDCC2; \
               color-scheme:light;",
    },
    ThemeDef {
        id: "github",
        label: "GitHub Dark",
        swatch: "#58a6ff",
        vars: "--bg:#0d1117; --bg2:#161b22; --panel-solid:#161b22; --panel:#161b22; --panel2:#21262d; \
               --edge:#30363d; --edge-strong:#6e7681; --border:#30363d; --border-strong:#6e7681; \
               --text:#e6edf3; --text-muted:#9da7b3; --text-dim:#8b949e; \
               --accent:#58a6ff; --accent-soft:rgba(88,166,255,.14); --accent-strong:#79c0ff; \
               --up:#3fb950; --success:#3fb950; --violet:#bc8cff; --amber:#d29922; --warn:#d29922; --danger:#f85149; --on-accent:#121110; --window:#080b0f;",
    },
    ThemeDef {
        id: "one-dark-pro",
        label: "One Dark Pro",
        swatch: "#61afef",
        vars: "--bg:#282c34; --bg2:#21252b; --panel-solid:#21252b; --panel:#21252b; --panel2:#2c313c; \
               --edge:#3e4451; --edge-strong:#697383; --border:#3e4451; --border-strong:#697383; \
               --text:#d7dae0; --text-muted:#abb2bf; --text-dim:#9da5b4; \
               --accent:#61afef; --accent-soft:rgba(97,175,239,.14); --accent-strong:#8bc5f3; \
               --up:#98c379; --success:#98c379; --violet:#c678dd; --amber:#e5c07b; --warn:#e5c07b; --danger:#e06c75; --on-accent:#121110; --window:#1e2127;",
    },
    ThemeDef {
        id: "dracula",
        label: "Dracula",
        swatch: "#bd93f9",
        vars: "--bg:#282a36; --bg2:#21222c; --panel-solid:#21222c; --panel:#21222c; --panel2:#343746; \
               --edge:#44475a; --edge-strong:#747a99; --border:#44475a; --border-strong:#747a99; \
               --text:#f8f8f2; --text-muted:#c1c0d4; --text-dim:#aaa8c1; \
               --accent:#bd93f9; --accent-soft:rgba(189,147,249,.14); --accent-strong:#d6b9ff; \
               --up:#50fa7b; --success:#50fa7b; --violet:#ff79c6; --amber:#f1fa8c; --warn:#f1fa8c; --danger:#ff5555; --on-accent:#121110; --window:#1e1f29;",
    },
    ThemeDef {
        id: "ayu-mirage",
        label: "Ayu Mirage",
        swatch: "#ffcc66",
        vars: "--bg:#1f2430; --bg2:#242936; --panel-solid:#242936; --panel:#242936; --panel2:#2b3242; \
               --edge:#3c4659; --edge-strong:#778399; --border:#3c4659; --border-strong:#778399; \
               --text:#cccac2; --text-muted:#b8b6ad; --text-dim:#a1a6b2; \
               --accent:#ffcc66; --accent-soft:rgba(255,204,102,.14); --accent-strong:#ffdf99; \
               --up:#bae67e; --success:#bae67e; --violet:#d4bfff; --amber:#ffa759; --warn:#ffa759; --danger:#ff6666; --on-accent:#121110; --window:#171b24;",
    },
    ThemeDef {
        id: "monokai-pro",
        label: "Monokai Pro",
        swatch: "#ffd866",
        vars: "--bg:#2d2a2e; --bg2:#221f22; --panel-solid:#272528; --panel:#272528; --panel2:#363337; \
               --edge:#49454a; --edge-strong:#79727b; --border:#49454a; --border-strong:#79727b; \
               --text:#fcfcfa; --text-muted:#c1bdc2; --text-dim:#a9a3aa; \
               --accent:#ffd866; --accent-soft:rgba(255,216,102,.14); --accent-strong:#ffe59a; \
               --up:#a9dc76; --success:#a9dc76; --violet:#ab9df2; --amber:#fc9867; --warn:#fc9867; --danger:#ff6188; --on-accent:#121110; --window:#221f23;",
    },
];

/// Ink for text on a picked accent, as Android's `withAccent` picks it: white on a dark
/// accent, Burrow's ground on any other, since a theme's cream ink vanishes on a light one.
pub fn ink_on(accent: &str) -> Option<&'static str> {
    let hex = accent.strip_prefix('#').filter(|h| h.len() == 6)?;
    let channel = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16)
            .ok()
            .map(|v| v as f64 / 255.0)
    };
    let lin = |x: f64| {
        if x <= 0.03928 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    let l = 0.2126 * lin(channel(0)?) + 0.7152 * lin(channel(2)?) + 0.0722 * lin(channel(4)?);
    Some(if l <= 0.2 { "#FFFFFF" } else { "#1C1220" })
}

/// Marks the app root so the logo takes its light-ground colouring.
pub fn is_light(id: &str) -> bool {
    theme_vars(id).contains("color-scheme:light")
}

pub fn theme_vars(id: &str) -> &'static str {
    THEMES
        .iter()
        .find(|t| t.id == id)
        .map(|t| t.vars)
        .unwrap_or(THEMES[0].vars)
}

#[cfg(test)]
mod contrast {
    use super::theme_vars;

    fn var(theme: &str, name: &str) -> [f64; 3] {
        let vars = theme_vars(theme);
        let start = vars.find(&format!("--{name}:")).expect(name) + name.len() + 3;
        let hex = vars[start..].trim_start().trim_start_matches('#');
        [0, 2, 4].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap() as f64 / 255.0)
    }

    fn luminance(c: [f64; 3]) -> f64 {
        let lin = |x: f64| {
            if x <= 0.03928 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
    }

    fn ratio(a: [f64; 3], b: [f64; 3]) -> f64 {
        let (hi, lo) = {
            let (x, y) = (luminance(a), luminance(b));
            if x > y { (x, y) } else { (y, x) }
        };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn gromi_themes_keep_text_and_accent_fills_readable() {
        for theme in ["burrow", "meadow"] {
            for ground in ["bg", "bg2", "panel", "panel2"] {
                for ink in [
                    "text",
                    "text-muted",
                    "text-dim",
                    "accent-strong",
                    "success",
                    "warn",
                    "danger",
                ] {
                    let r = ratio(var(theme, ink), var(theme, ground));
                    assert!(r >= 4.5, "{theme}: {ink} on {ground} is {r:.2}:1");
                }
            }
            let r = ratio(var(theme, "on-accent"), var(theme, "accent"));
            assert!(r >= 4.5, "{theme}: on-accent on accent is {r:.2}:1");
        }
    }

    #[test]
    fn a_picked_accent_gets_ink_it_can_carry() {
        assert_eq!(super::ink_on("#ffd866"), Some("#1C1220"));
        assert_eq!(super::ink_on("#2a2a7a"), Some("#FFFFFF"));
        assert_eq!(super::ink_on("not a colour"), None);
    }
}
