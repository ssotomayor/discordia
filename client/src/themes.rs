//! The app's themes: what the appearance panel offers and the root's variables.

pub struct ThemeDef {
    pub id: &'static str,
    pub label: &'static str,
    pub swatch: &'static str,
    vars: &'static str,
}

pub const THEMES: &[ThemeDef] = &[
    ThemeDef {
        id: "ember",
        label: "Ember",
        swatch: "#e8933a",
        vars: "--bg:#121110; --bg2:#1e1b17; --panel-solid:#17150f; --panel:#17150f; --panel2:#1b1813; \
               --edge:#262219; --edge-strong:#322c24; \
               --border:#2a2621; --border-strong:#3a342b; \
               --text:#f2ece3; --text-muted:#9a9287; --text-dim:#857d72; \
               --accent:#e8933a; --accent-soft:rgba(232,147,58,.16); --accent-strong:#f5ab5c; \
               --up:#6dbf6a; --success:#6dbf6a; --violet:#b98cff; --amber:#ffc46b; --warn:#ffc46b; --danger:#e8776a; --on-accent:#121110; --window:#0a0908;",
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
        id: "daylight",
        label: "Day",
        swatch: "#e8730a",
        vars: "--bg:#f3ede2; --bg2:#ffffff; --panel-solid:#ffffff; --panel:#ffffff; --panel2:#f7f1e8; \
               --edge:rgba(180,120,60,.22); --edge-strong:rgba(120,80,40,.42); \
               --border:rgba(180,120,60,.22); --border-strong:rgba(120,80,40,.42); \
               --text:#2a2320; --text-muted:#6b615a; --text-dim:#a99e92; \
               --accent:#e8730a; --accent-soft:rgba(232,115,10,.12); --accent-strong:#c65f00; \
               --up:#2f9e6a; --success:#2f9e6a; --violet:#8b5cf6; --amber:#c77d1a; --warn:#c77d1a; --danger:#c0392b; --on-accent:#2a2320; --window:#e6ddcd; \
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
