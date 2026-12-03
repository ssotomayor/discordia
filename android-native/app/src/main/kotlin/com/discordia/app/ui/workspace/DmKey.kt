package com.discordia.app.ui.workspace

/**
 * `identity::pubkey_from_input`: an npub or 64 hex characters, as lowercase hex (trap 12).
 * A failure carries the Rust error in English, which the UI passes through `I18n.message`.
 */
fun pubkeyFromInput(raw: String): Result<String> {
    val input = raw.trim()
    if (input.startsWith("nsec")) return fail("that is a private key — you want the npub, not the nsec")
    if (input.startsWith("npub")) {
        val decoded = when (val result = Bech32.decode(input)) {
            is Bech32.Result.Ok -> result
            Bech32.Result.Parse -> return fail("not a valid npub: parsing failed")
            Bech32.Result.Checksum -> return fail("not a valid npub: no valid bech32 or bech32m checksum")
        }
        if (decoded.hrp != "npub") return fail("expected an npub, got '${decoded.hrp}'")
        if (decoded.bytes.size != 32) return fail("an npub decodes to 32 bytes")
        return Result.success(hex(decoded.bytes))
    }
    val bytes = unhex(input) ?: return fail("not an npub or a hex key")
    if (bytes.size != 32) return fail("a nostr pubkey is 32 bytes (64 hex characters)")
    return Result.success(hex(bytes))
}

/** `identity::npub_of`; a string that is not a hex key comes back as it was. */
fun npubOf(pubkey: String): String = unhex(pubkey)?.takeIf { it.size == 32 }?.let { Bech32.encode("npub", it) } ?: pubkey

private fun fail(message: String): Result<String> = Result.failure(IllegalArgumentException(message))

private fun hex(bytes: ByteArray): String = bytes.joinToString("") { "%02x".format(it.toInt() and 0xFF) }

/** `hex::decode`: even length, either case. */
private fun unhex(text: String): ByteArray? {
    if (text.length % 2 != 0) return null
    val out = ByteArray(text.length / 2)
    for (i in out.indices) {
        val high = Character.digit(text[2 * i], 16)
        val low = Character.digit(text[2 * i + 1], 16)
        if (high < 0 || low < 0) return null
        out[i] = ((high shl 4) or low).toByte()
    }
    return out
}

/** The parts of the `bech32` crate's `decode` the key entry reaches: either checksum, bytes from whole groups. */
internal object Bech32 {
    sealed interface Result {
        class Ok(val hrp: String, val bytes: ByteArray) : Result
        data object Parse : Result
        data object Checksum : Result
    }

    private const val CHARSET = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
    private const val BECH32 = 1
    private const val BECH32M = 0x2bc830a3
    private val GENERATOR = intArrayOf(0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3)

    fun decode(text: String): Result {
        if (text.any { it.isLowerCase() } && text.any { it.isUpperCase() }) return Result.Parse
        val lower = text.lowercase()
        val separator = lower.lastIndexOf('1')
        if (separator < 1 || lower.length - separator - 1 < 6) return Result.Parse
        val hrp = lower.substring(0, separator)
        if (hrp.length > 83 || hrp.any { it.code !in 33..126 }) return Result.Parse
        val data = IntArray(lower.length - separator - 1)
        for (i in data.indices) {
            data[i] = CHARSET.indexOf(lower[separator + 1 + i]).takeIf { it >= 0 } ?: return Result.Parse
        }
        val residue = polymod(expand(hrp) + data)
        if (residue != BECH32 && residue != BECH32M) return Result.Checksum
        return Result.Ok(hrp, toBytes(data.copyOf(data.size - 6)))
    }

    /** Plain bech32, as NIP-19 spells keys. */
    fun encode(hrp: String, bytes: ByteArray): String {
        val data = toGroups(bytes)
        val check = polymod(expand(hrp) + data + IntArray(6)) xor BECH32
        val sum = IntArray(6) { i -> (check shr (5 * (5 - i))) and 31 }
        return hrp + "1" + (data + sum).joinToString("") { CHARSET[it].toString() }
    }

    private fun toGroups(bytes: ByteArray): IntArray {
        val out = ArrayList<Int>((bytes.size * 8 + 4) / 5)
        var acc = 0
        var bits = 0
        for (byte in bytes) {
            acc = ((acc shl 8) or (byte.toInt() and 0xFF)) and 0x1FFF
            bits += 8
            while (bits >= 5) {
                bits -= 5
                out.add((acc shr bits) and 31)
            }
        }
        if (bits > 0) out.add((acc shl (5 - bits)) and 31)
        return out.toIntArray()
    }

    private fun expand(hrp: String): IntArray =
        IntArray(hrp.length * 2 + 1) { i ->
            when {
                i < hrp.length -> hrp[i].code shr 5
                i == hrp.length -> 0
                else -> hrp[i - hrp.length - 1].code and 31
            }
        }

    private fun polymod(values: IntArray): Int {
        var check = 1
        for (value in values) {
            val top = check ushr 25
            check = ((check and 0x1ffffff) shl 5) xor value
            for (i in 0 until 5) if ((top shr i) and 1 == 1) check = check xor GENERATOR[i]
        }
        return check
    }

    private fun toBytes(groups: IntArray): ByteArray {
        val out = ArrayList<Byte>(groups.size * 5 / 8)
        var acc = 0
        var bits = 0
        for (group in groups) {
            acc = ((acc shl 5) or group) and 0xFFF
            bits += 5
            if (bits >= 8) {
                bits -= 8
                out.add(((acc shr bits) and 0xFF).toByte())
            }
        }
        return out.toByteArray()
    }
}
