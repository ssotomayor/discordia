package com.discordia.app.ui.components

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/**
 * The SVGs of `client/src/features/icons.rs`, one path per element (circles, lines and rects
 * rewritten as paths), so both clients draw the same glyphs. Tinted by `Icon`.
 */
object DxIcons {
    val ChannelList = stroke("channel_list", "M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01")
    val Chat = stroke(
        "chat",
        "M21 11.5a8.4 8.4 0 0 1-.9 3.8 8.5 8.5 0 0 1-7.6 4.7 8.4 8.4 0 0 1-3.8-.9L3 21l1.9-5.7a8.4 8.4 0 0 1-.9-3.8 8.5 8.5 0 0 1 4.7-7.6 8.4 8.4 0 0 1 3.8-.9h.5a8.5 8.5 0 0 1 8 8z",
    )
    val Users = stroke(
        "users",
        "M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2",
        "M5 7a4 4 0 1 0 8 0a4 4 0 1 0 -8 0",
        "M23 21v-2a4 4 0 0 0-3-3.87",
        "M16 3.13a4 4 0 0 1 0 7.75",
    )
    val More = stroke(
        "more",
        "M11 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0",
        "M18 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0",
        "M4 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0",
    )
    val Close = stroke("close", "M18 6L6 18", "M6 6L18 18")
    val Gear = stroke(
        "gear",
        "M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0",
        "M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z",
    )
    val Speaker = stroke(
        "speaker",
        "M11 5 L6 9 L2 9 L2 15 L6 15 L11 19 L11 5Z",
        "M15.54 8.46a5 5 0 0 1 0 7.07",
        "M19.07 4.93a10 10 0 0 1 0 14.14",
    )
    val Camera = stroke(
        "camera",
        "M23 7 L16 12 L23 17 L23 7Z",
        "M3 5h11a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-11a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2Z",
    )
    val Download = stroke(
        "download",
        "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4",
        "M7 10 L12 15 L17 10",
        "M12 15L12 3",
    )
    val Palette = stroke(
        "palette",
        "M13 6.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0",
        "M17 10.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0",
        "M8 7.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0",
        "M6 12.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0",
        "M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z",
    )
    val Bot = stroke(
        "bot",
        "M12 8V4H8",
        "M6 8h12a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-8a2 2 0 0 1 2 -2Z",
        "M2 14h2",
        "M20 14h2",
        "M15 13v2",
        "M9 13v2",
    )
    val Server = stroke(
        "server",
        "M4 2h16a2 2 0 0 1 2 2v4a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-4a2 2 0 0 1 2 -2Z",
        "M4 14h16a2 2 0 0 1 2 2v4a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-4a2 2 0 0 1 2 -2Z",
        "M6 6L6.01 6",
        "M6 18L6.01 18",
    )
    val SignalGood = stroke("signal_good", "M5 20v-4", "M12 20v-9", "M19 20V5")

    /** `UNPLUG_ICON_SVG` in `workspace.rs`. */
    val Unplug = stroke("unplug", "M18.36 6.64a9 9 0 1 1-12.73 0", "M12 2L12 12")
    val Plus = stroke("plus", "M12 5L12 19", "M5 12L19 12")
    val Smile = stroke(
        "smile",
        "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0",
        "M8 14s1.5 2 4 2 4-2 4-2",
        "M9 9L9.01 9",
        "M15 9L15.01 9",
    )
    val Send = stroke("send", "m22 2-7 20-4-9-9-4Z", "M22 2 11 13", width = 1.8f)
    val Sticker = stroke(
        "sticker",
        "M15.5 3H5a2 2 0 0 0-2 2v14c0 1.1.9 2 2 2h14a2 2 0 0 0 2-2V8.5z",
        "M14 3v4a2 2 0 0 0 2 2h4",
        "M8 13h.01",
        "M16 13h.01",
        "M10 16s.8 1 2 1c1.3 0 2-1 2-1",
    )

    /** `GIF` without its `<text>`, which a vector cannot hold: the caller draws the letters. */
    val GifFrame = stroke("gif", "M5 5h14a3 3 0 0 1 3 3v8a3 3 0 0 1 -3 3h-14a3 3 0 0 1 -3 -3v-8a3 3 0 0 1 3 -3Z")
    val Clock = stroke("clock", "M3 12a9 9 0 1 0 18 0a9 9 0 1 0 -18 0", "M12 7L12 12L15 14", width = 2.5f)
    val Image = stroke(
        "image",
        "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z",
        "M7 8.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0",
        "M21 15L16 10L5 21",
    )
    val Paperclip = stroke(
        "paperclip",
        "M21.44 11.05l-9.19 9.19a6 6 0 0 1-8.49-8.49l9.19-9.19a4 4 0 0 1 5.66 5.66l-9.2 9.19a2 2 0 0 1-2.83-2.83l8.49-8.48",
    )
    val File = stroke(
        "file",
        "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z",
        "M14 2L14 8L20 8",
    )

    val Mic = stroke(
        "mic",
        "M12 1a3 3 0 0 0-3 3v8a3 3 0 0 0 6 0V4a3 3 0 0 0-3-3z",
        "M19 10v2a7 7 0 0 1-14 0v-2",
        "M12 19L12 23",
        "M8 23L16 23",
    )
    val MicOff = stroke(
        "mic_off",
        "M1 1L23 23",
        "M9 9v3a3 3 0 0 0 5.12 2.12M15 9.34V4a3 3 0 0 0-5.94-.6",
        "M17 16.95A7 7 0 0 1 5 12v-2m14 0v2a7 7 0 0 1-.11 1.23",
        "M12 19L12 23",
        "M8 23L16 23",
    )
    val Headphones = stroke(
        "headphones",
        "M3 18v-6a9 9 0 0 1 18 0v6",
        "M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3zM3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z",
    )
    val HeadphonesOff = stroke(
        "headphones_off",
        "M1 1L23 23",
        "M3 18v-6a9 9 0 0 1 18 0v6",
        "M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3zM3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z",
    )
    val CameraOff = stroke(
        "camera_off",
        "M16 16v1a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h2m5.66 0H14a2 2 0 0 1 2 2v3.34l1 1L23 7v10",
        "M1 1L23 23",
    )
    val Screen = stroke(
        "screen",
        "M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2Z",
        "M8 21L16 21",
        "M12 17L12 21",
    )
    val Soundboard = stroke(
        "soundboard",
        "M9 18V5l12-2v13",
        "M3 18a3 3 0 1 0 6 0a3 3 0 1 0 -6 0",
        "M15 16a3 3 0 1 0 6 0a3 3 0 1 0 -6 0",
    )
    val PhoneHangup = stroke(
        "phone_hangup",
        "M3 11a16 16 0 0 1 18 0l1 3a1 1 0 0 1-1.2 1.3l-4-1a1 1 0 0 1-.8-1v-1.8a11 11 0 0 0-8 0v1.8a1 1 0 0 1-.8 1l-4 1A1 1 0 0 1 2 14z",
    )
    val Phone = stroke(
        "phone",
        "M22 16.9v3a2 2 0 0 1-2.2 2A19.8 19.8 0 0 1 3.1 5.2 2 2 0 0 1 5.1 3h3a2 2 0 0 1 2 1.7c.1.9.3 1.8.6 2.6a2 2 0 0 1-.5 2.1L9 10.7a16 16 0 0 0 4.3 4.3l1.3-1.2a2 2 0 0 1 2.1-.5c.8.3 1.7.5 2.6.6a2 2 0 0 1 2.7 3z",
    )
    val Shield = stroke("shield", "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z")
    val SpeakerOff = stroke("speaker_off", "M11 5 L6 9 L2 9 L2 15 L6 15 L11 19 L11 5Z", "M23 9L17 15", "M17 9L23 15")
    val UserPlus = stroke(
        "user_plus",
        "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2",
        "M5 7a4 4 0 1 0 8 0a4 4 0 1 0 -8 0",
        "M19 8L19 14",
        "M22 11L16 11",
    )
    val UpdateAvailable = stroke("update_available", "M12 3v12m-5-5 5 5 5-5M3 15v5h18v-5")
    val UpdateSuccess = stroke("update_success", "M5 12l4 4L19 6")
    val UpdateError = stroke("update_error", "M12 7v6M12 17h.01M21 12a9 9 0 1 1-18 0a9 9 0 0 1 18 0")
    val UpdateBusy = stroke("update_busy", "M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5")
    val UpdateLocal = stroke("update_local", "M12 11v6M12 7h.01")
    val Eye = stroke("eye", "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z", "M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0")
    val Expand = stroke("expand", "M8 3H3v5m13-5h5v5M3 16v5h5m13-5v5h-5")
    val Contract = stroke("contract", "M3 8h5V3m8 0v5h5M8 21v-5H3m13 5v-5h5")
    val Layout = stroke(
        "layout",
        "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z",
        "M9 3L9 21",
        "M9 12L21 12",
    )
    val Check = stroke("check", "M20 6L9 17L4 12", width = 2.5f)
    val Copy = stroke(
        "copy",
        "M11 9h9a2 2 0 0 1 2 2v9a2 2 0 0 1 -2 2h-9a2 2 0 0 1 -2 -2v-9a2 2 0 0 1 2 -2Z",
        "M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1",
    )
    val UserX = stroke(
        "user_x",
        "M16 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2",
        "M4.5 7a4 4 0 1 0 8 0a4 4 0 1 0 -8 0",
        "M18 8L23 13",
        "M23 8L18 13",
    )
    val Award = stroke("award", "M5 8a7 7 0 1 0 14 0a7 7 0 1 0 -14 0", "M8.21 13.89L7 23L12 20L17 23L15.79 13.88")
    val Play: ImageVector = ImageVector.Builder(
        name = "play",
        defaultWidth = 24.dp,
        defaultHeight = 24.dp,
        viewportWidth = 24f,
        viewportHeight = 24f,
    ).apply {
        addPath(
            pathData = addPathNodes("M6 4L20 12L6 20Z"),
            fill = SolidColor(Color.Black),
            stroke = SolidColor(Color.Black),
            strokeLineWidth = 2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        )
    }.build()
    val Search = stroke("search", "M3 11a8 8 0 1 0 16 0a8 8 0 1 0 -16 0", "M21 21L16.65 16.65")
    val Pin = stroke(
        "pin",
        "M12 17L12 22",
        "M5 17h14v-1.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V6h1a2 2 0 0 0 0-4H8a2 2 0 0 0 0 4h1v4.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24z",
    )
    val Sliders = stroke(
        "sliders",
        "M4 21L4 14", "M4 10L4 3", "M12 21L12 12", "M12 8L12 3", "M20 21L20 16", "M20 12L20 3",
        "M1 14L7 14", "M9 8L15 8", "M17 16L23 16",
    )
    val Calendar = stroke("calendar", "M5 5h14a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2Z", "M16 3L16 7", "M8 3L8 7", "M3 11L21 11")
    val Bookmark = stroke("bookmark", "M6 4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v17l-6-4-6 4z")
    val Poll = stroke("poll", "M4 6L14 6", "M4 12L20 12", "M4 18L10 18")
    val SignalPoor = stroke("signal_poor","M5 20v-4", "M12 20v-9", "M19 20V5", faded = setOf(2))
    val SignalLost = stroke("signal_lost", "M5 20v-4", "M12 20v-9", "M19 20V5", faded = setOf(1, 2))

    /** `SMARTPHONE`: a filled 10×14 outline with a cut-out screen. */
    val Smartphone: ImageVector = ImageVector.Builder(
        name = "smartphone",
        defaultWidth = 10.dp,
        defaultHeight = 14.dp,
        viewportWidth = 10f,
        viewportHeight = 14f,
    ).apply {
        addPath(
            pathData = addPathNodes("M2 0h6a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H2a2 2 0 0 1-2-2V2a2 2 0 0 1 2-2Zm0 2v8h6V2H2Zm2 10v1h2v-1H4Z"),
            pathFillType = PathFillType.EvenOdd,
            fill = SolidColor(Color.Black),
        )
    }.build()

    /** `CROWN`: filled and stroked, with the base line stroked only. */
    val Crown: ImageVector = ImageVector.Builder(
        name = "crown",
        defaultWidth = 24.dp,
        defaultHeight = 24.dp,
        viewportWidth = 24f,
        viewportHeight = 24f,
    ).apply {
        addPath(
            pathData = addPathNodes(
                "M11.562 3.266a.5.5 0 0 1 .876 0L15.39 8.87a1 1 0 0 0 1.516.294L21.183 5.5a.5.5 0 0 1 .798.519l-2.834 10.246a1 1 0 0 1-.956.734H5.81a1 1 0 0 1-.957-.734L2.02 6.02a.5.5 0 0 1 .798-.519l4.276 3.664a1 1 0 0 0 1.516-.294z",
            ),
            fill = SolidColor(Color.Black),
            stroke = SolidColor(Color.Black),
            strokeLineWidth = 2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        )
        addPath(
            pathData = addPathNodes("M5 21h14"),
            stroke = SolidColor(Color.Black),
            strokeLineWidth = 2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        )
    }.build()

    private fun stroke(name: String, vararg paths: String, width: Float = 2f, faded: Set<Int> = emptySet()): ImageVector =
        ImageVector.Builder(
            name = name,
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        ).apply {
            paths.forEachIndexed { index, path ->
                addPath(
                    pathData = addPathNodes(path),
                    stroke = SolidColor(Color.Black),
                    strokeAlpha = if (index in faded) 0.25f else 1f,
                    strokeLineWidth = width,
                    strokeLineCap = StrokeCap.Round,
                    strokeLineJoin = StrokeJoin.Round,
                )
            }
        }.build()
}
