package com.gromi.app.ui.components

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** Ports `gnome_avatar.rs`, the picture of someone who has not set one; change both together. */
object GnomeAvatar {
    /** Hat, then the ground behind it. */
    val HATS: List<Pair<Color, Color>> = listOf(
        Color(0xFFA70638) to Color(0xFFE9B7B4),
        Color(0xFFD9480F) to Color(0xFFF6C8AA),
        Color(0xFFD99A0B) to Color(0xFFF6DCA8),
        Color(0xFF3F9E4D) to Color(0xFFCFDDB9),
        Color(0xFF168F8F) to Color(0xFFC5D9CA),
        Color(0xFF2F6FD6) to Color(0xFFCBD1DB),
        Color(0xFF7A4CD9) to Color(0xFFDEC8DC),
        Color(0xFFC7367F) to Color(0xFFF1C3C6),
    )

    /** The key's first byte; a name, where no key is known, sums its UTF-8 bytes instead. */
    fun hatOf(key: String): Int {
        val byte = if (key.length >= 2 && key[0].isHex() && key[1].isHex()) {
            key.substring(0, 2).toInt(16)
        } else {
            key.encodeToByteArray().sumOf { it.toInt() and 0xFF } and 0xFF
        }
        return byte % HATS.size
    }

    fun of(key: String): ImageVector = gnomes[hatOf(key)].value

    private fun Char.isHex() = this in '0'..'9' || this in 'a'..'f' || this in 'A'..'F'

    private val gnomes = HATS.map { (hat, ground) -> lazy { gnome(hat, ground) } }

    private const val OUTLINE = 0xFF370D37
    private const val HAT_PATH = "M59.7 194.5C53.1 177.3 61.4 162.5 73.6 145.8C84 115.4 104 76.1 123.6 53.5C144.9 27.8 165.8 14.4 196.3 15.7C222.6 15.7 243.2 28.6 255.7 47.8C264.7 62.5 258 76.3 245.5 76.8C233 77.5 225.2 62.5 215.2 62.5Q207 62 203.3 71Q201 77.1 190.4 73.6C194.5 103.7 202.1 116.3 211.4 144.7C218.7 158.7 234.6 172.1 226.1 194.4C214 181.2 204.2 181.7 184.4 172.4C166.6 164.1 159.7 152.1 143.6 152.1C126.8 152.1 121.6 160.3 111 165.5C80 180.2 76.2 174.3 59.7 194.5Z"

    private fun gnome(hat: Color, ground: Color): ImageVector {
        val outline = SolidColor(Color(OUTLINE))
        fun ImageVector.Builder.fill(color: Color, d: String) =
            addPath(addPathNodes(d), pathFillType = PathFillType.EvenOdd, fill = SolidColor(color))
        return ImageVector.Builder("Gnome", 274.dp, 274.dp, 274f, 274f)
            .addGroup(translationX = -20f, translationY = -8f)
            .fill(ground, "M20 8H294V282H20Z")
            .fill(Color(OUTLINE), "M58 185Q74 133 143 132Q215 137 234 199C241 222 225 239 211.5 240C206 254 189 262 177 258C162 271 142 268 130 255.5L94 275C87 278.5 81.8 274.5 84.4 267L92.6 243.3Q85 242.5 78.3 235C63 232 53 215 58 185Z")
            .fill(Color.White, "M65.1 201.6C69 182 93 180 117.7 174Q143 165 171 174.8C187 177.6 205 183 214 190C224 196.6 232.5 205.7 225.1 218.5Q218 231.8 206.3 230.4C202 246.4 186 254.6 175.3 248.2C160.8 264 140 259.3 131.5 245L93 267.5L104.4 234C86.5 239 76.2 225.7 81 208.5Q73.6 212.7 73 221.3C67 216.5 64 210 65.1 201.6Z")
            .addPath(addPathNodes(HAT_PATH), pathFillType = PathFillType.EvenOdd, stroke = outline, strokeLineWidth = 9f, strokeLineJoin = StrokeJoin.Round)
            .fill(hat, HAT_PATH)
            .fill(Color(OUTLINE), "M78 155.7Q88.3 136.3 113 131.3Q94.5 140.9 78 155.7Z")
            .fill(Color(OUTLINE), "M116.4 174.4C116.4 144 171.7 144.3 171.7 174.9C171.7 188.6 160 198.9 144.7 198.9C128.7 198.9 116.4 187.8 116.4 174.4Z")
            .fill(Color(0xFFFFBD97), "M121.2 174.6C121.2 150.4 166.9 150.2 166.9 175.1C166.9 185.9 157.1 194.5 144.6 194.5C131.3 194.5 121.2 185.7 121.2 174.6Z")
            .clearGroup()
            .build()
    }
}
