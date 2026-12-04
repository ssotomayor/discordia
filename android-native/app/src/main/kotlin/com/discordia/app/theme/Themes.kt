package com.discordia.app.theme

import androidx.compose.ui.graphics.Color

/** `app::ThemeDef`; [label] is the catalog key. */
class ThemeDef(val id: String, val label: String, val swatch: Color, val colors: EmberColors, val light: Boolean = false)

private fun rgba(red: Int, green: Int, blue: Int, alpha: Float) = Color(red / 255f, green / 255f, blue / 255f, alpha)

private fun palette(
    bg: Long, bg2: Long, panel: Long, panel2: Long,
    edge: Color, edgeStrong: Color,
    text: Long, textMuted: Long, textDim: Long,
    accent: Long, accentSoft: Color, accentStrong: Long,
    up: Long, violet: Long, amber: Long, danger: Long,
    panelSolid: Long = panel,
    onAccent: Long = 0xFF121110,
) = EmberColors(
    bg = Color(bg), bgSolid = Color(bg), bg2 = Color(bg2), panelSolid = Color(panelSolid), panel = Color(panel), panel2 = Color(panel2),
    edge = edge, edgeStrong = edgeStrong, border = edge, borderStrong = edgeStrong,
    text = Color(text), textMuted = Color(textMuted), textDim = Color(textDim),
    accent = Color(accent), accentSoft = accentSoft, accentStrong = Color(accentStrong), onAccent = Color(onAccent),
    up = Color(up), success = Color(up), violet = Color(violet), amber = Color(amber), warn = Color(amber), danger = Color(danger),
)

/** `app::THEMES`, in their order; the first is the fallback for an id this build does not know. */
val THEMES: List<ThemeDef> = listOf(
    ThemeDef("ember", "Ember", Color(0xFFE8933A), EmberColors.Default),
    ThemeDef(
        "midnight", "Midnight", Color(0xFF6EA8FF),
        palette(
            0xFF080B12, 0xFF0D1220, 0xFF0C111C, 0xFF111827,
            rgba(110, 168, 255, .16f), rgba(110, 168, 255, .45f),
            0xFFE8EEFC, 0xFF8B98B5, 0xFF586179,
            0xFF6EA8FF, rgba(110, 168, 255, .13f), 0xFF9CC2FF,
            0xFF5FE0C0, 0xFFA99BFF, 0xFFFFCF7A, 0xFFF2777A,
        ),
    ),
    ThemeDef(
        "violet", "Violet", Color(0xFFC084FC),
        palette(
            0xFF100A16, 0xFF180F22, 0xFF160F1E, 0xFF1D1428,
            rgba(192, 132, 252, .16f), rgba(192, 132, 252, .45f),
            0xFFF2E9FB, 0xFFA495B8, 0xFF6A5C7C,
            0xFFC084FC, rgba(192, 132, 252, .13f), 0xFFD3A6FF,
            0xFF6EE7B7, 0xFFFF9ED8, 0xFFFFC46B, 0xFFF2777A,
        ),
    ),
    ThemeDef(
        "forest", "Forest", Color(0xFF7BD88F),
        palette(
            0xFF0A0F0B, 0xFF0F160F, 0xFF0D130D, 0xFF121A12,
            rgba(123, 216, 143, .16f), rgba(123, 216, 143, .42f),
            0xFFE9F4EA, 0xFF93A894, 0xFF5C6B5D,
            0xFF7BD88F, rgba(123, 216, 143, .13f), 0xFFA6E8B4,
            0xFF7BD88F, 0xFFB98CFF, 0xFFFFC46B, 0xFFF2777A,
        ),
    ),
    ThemeDef(
        "daylight", "Day", Color(0xFFE8730A),
        palette(
            0xFFF3EDE2, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFF7F1E8,
            rgba(180, 120, 60, .22f), rgba(120, 80, 40, .42f),
            0xFF2A2320, 0xFF6B615A, 0xFFA99E92,
            0xFFE8730A, rgba(232, 115, 10, .12f), 0xFFC65F00,
            0xFF2F9E6A, 0xFF8B5CF6, 0xFFC77D1A, 0xFFC0392B,
            onAccent = 0xFF2A2320,
        ),
        light = true,
    ),
    ThemeDef(
        "github", "GitHub Dark", Color(0xFF58A6FF),
        palette(
            0xFF0D1117, 0xFF161B22, 0xFF161B22, 0xFF21262D,
            Color(0xFF30363D), Color(0xFF6E7681),
            0xFFE6EDF3, 0xFF9DA7B3, 0xFF8B949E,
            0xFF58A6FF, rgba(88, 166, 255, .14f), 0xFF79C0FF,
            0xFF3FB950, 0xFFBC8CFF, 0xFFD29922, 0xFFF85149,
        ),
    ),
    ThemeDef(
        "one-dark-pro", "One Dark Pro", Color(0xFF61AFEF),
        palette(
            0xFF282C34, 0xFF21252B, 0xFF21252B, 0xFF2C313C,
            Color(0xFF3E4451), Color(0xFF697383),
            0xFFD7DAE0, 0xFFABB2BF, 0xFF9DA5B4,
            0xFF61AFEF, rgba(97, 175, 239, .14f), 0xFF8BC5F3,
            0xFF98C379, 0xFFC678DD, 0xFFE5C07B, 0xFFE06C75,
        ),
    ),
    ThemeDef(
        "dracula", "Dracula", Color(0xFFBD93F9),
        palette(
            0xFF282A36, 0xFF21222C, 0xFF21222C, 0xFF343746,
            Color(0xFF44475A), Color(0xFF747A99),
            0xFFF8F8F2, 0xFFC1C0D4, 0xFFAAA8C1,
            0xFFBD93F9, rgba(189, 147, 249, .14f), 0xFFD6B9FF,
            0xFF50FA7B, 0xFFFF79C6, 0xFFF1FA8C, 0xFFFF5555,
        ),
    ),
    ThemeDef(
        "ayu-mirage", "Ayu Mirage", Color(0xFFFFCC66),
        palette(
            0xFF1F2430, 0xFF242936, 0xFF242936, 0xFF2B3242,
            Color(0xFF3C4659), Color(0xFF778399),
            0xFFCCCAC2, 0xFFB8B6AD, 0xFFA1A6B2,
            0xFFFFCC66, rgba(255, 204, 102, .14f), 0xFFFFDF99,
            0xFFBAE67E, 0xFFD4BFFF, 0xFFFFA759, 0xFFFF6666,
        ),
    ),
    ThemeDef(
        "monokai-pro", "Monokai Pro", Color(0xFFFFD866),
        palette(
            0xFF2D2A2E, 0xFF221F22, 0xFF272528, 0xFF363337,
            Color(0xFF49454A), Color(0xFF79727B),
            0xFFFCFCFA, 0xFFC1BDC2, 0xFFA9A3AA,
            0xFFFFD866, rgba(255, 216, 102, .14f), 0xFFFFE59A,
            0xFFA9DC76, 0xFFAB9DF2, 0xFFFC9867, 0xFFFF6188,
        ),
    ),
)

/** `theme_vars`: an unknown id falls back to Ember. */
fun themeOf(id: String): ThemeDef = THEMES.firstOrNull { it.id == id } ?: THEMES[0]

/** `#rrggbb` as `accent_palette::Color::parse` reads it; anything else is null. */
fun parseHexColor(raw: String): Color? {
    val hex = raw.removePrefix("#").takeIf { raw.startsWith("#") } ?: return null
    if (hex.length != 6 || !hex.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) return null
    return Color(0xFF000000 or hex.toLong(16))
}
