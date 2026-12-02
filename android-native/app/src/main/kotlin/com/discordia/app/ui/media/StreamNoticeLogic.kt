package com.discordia.app.ui.media

import com.discordia.app.i18n.StringKey

/** `visible_health_reason`: a low bitrate alone is told only while diagnostics are open. */
fun visibleHealthReason(reason: String, diagnostics: Boolean): String =
    if (!diagnostics && (reason == "sender-bitrate" || reason == "local-bitrate")) "" else reason

/** `StreamQualityNotice`'s quality line, from `screenQualityReason`. */
fun qualityMessage(reason: String): StringKey? = when (reason) {
    "sender" -> StringKey("Quality limited by the broadcaster’s connection. Quality will recover automatically when possible.")
    "receiver" -> StringKey("Simulcast is sending you a lower resolution for your connection. Full quality will recover automatically when possible.")
    else -> null
}

/** `StreamQualityNotice`'s health explanation for a `healthNotice` reason. */
fun healthMessage(reason: String): StringKey? = when (reason) {
    "receiver-network" -> StringKey("Your reception is losing packets and affecting playback. Your network path may be congested.")
    "receiver-device" -> StringKey("Your device appears unable to decode or display this stream smoothly.")
    "receiver-output" -> StringKey("Video data is arriving, but very few frames can be played. The cause is not yet known.")
    "sender-network" -> StringKey("The broadcaster reports an upload connection limitation.")
    "sender-device" -> StringKey("The broadcaster reports a capture or encoding limitation on their device.")
    "sender-capture" -> StringKey("The broadcaster's screen capture is too slow. They can lower stream FPS or reduce the game's graphics load.")
    "sender-encoder" -> StringKey("The broadcaster's video encoding is too slow. They can lower stream resolution or FPS.")
    "sender-output" -> StringKey("The broadcaster is producing very few video frames while capture continues. The cause is not yet known.")
    "sender-bitrate" -> StringKey("The broadcaster has little bitrate allocated for the selected quality. The image may lose detail; the cause is not yet known.")
    "sender-voice" -> StringKey("The broadcaster's video bitrate was reduced to protect the voice call.")
    "local-network" -> StringKey("Your upload connection is limiting this stream.")
    "local-device" -> StringKey("Your device is struggling to capture or encode this stream smoothly.")
    "local-capture" -> StringKey("Screen capture is too slow on your device. Lower stream FPS or reduce the game's graphics load.")
    "local-encoder" -> StringKey("Video encoding is too slow on your device. Lower stream resolution or FPS.")
    "local-output" -> StringKey("Your stream is producing very few video frames while capture continues. The cause is not yet known.")
    "local-bitrate" -> StringKey("Your stream has little bitrate allocated for the selected quality. The image may lose detail; the cause is not yet known.")
    "local-voice" -> StringKey("Your video bitrate was reduced to protect the voice call.")
    "waiting-video" -> StringKey("No playable video has arrived yet. Discordia is retrying the connection automatically.")
    "unstable" -> StringKey("Playback is interrupted. There is not enough information to identify the cause.")
    else -> null
}

/** `stream_health_code`: what a report quotes. */
fun healthCode(reason: String): String = when (reason) {
    "sender-capture", "local-capture" -> "TX-CAPTURE"
    "sender-encoder", "local-encoder" -> "TX-ENCODER"
    "sender-output", "local-output" -> "TX-OUTPUT"
    "sender-bitrate", "local-bitrate" -> "TX-BITRATE"
    "sender-voice", "local-voice" -> "TX-VOICE"
    "sender-network", "local-network" -> "TX-NETWORK"
    "sender-device", "local-device" -> "TX-DEVICE"
    "receiver-network" -> "RX-NETWORK"
    "receiver-device" -> "RX-PLAYBACK"
    "receiver-output" -> "RX-OUTPUT"
    "waiting-video" -> "RX-STARTUP"
    "unstable" -> "STREAM-UNSTABLE"
    else -> ""
}
