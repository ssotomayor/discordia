package com.gromi.app.platform

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class BoundsTest {
    @Test
    fun cameraPhotosAreSampledOnlyAboveTheCoreLimit() {
        assertEquals(1, DocumentRules.photoSample(4000, 4000))
        assertEquals(2, DocumentRules.photoSample(5000, 4000))
        assertEquals(4, DocumentRules.photoSample(8000, 6000))
        assertEquals(2, DocumentRules.photoSample(9000, 500))
        assertEquals(1, DocumentRules.photoSample(-1, 0))
        assertEquals(1, DocumentRules.photoSample(50000, 50000))
    }

    @get:Rule
    val folder = TemporaryFolder()

    @Test
    fun anUpdateMustBeExactlyTheExpectedNewerVersion() {
        assertTrue(UpdateRules.acceptsVersion(update = 900, expected = 900, installed = 862))
        assertFalse("The archive must be the version the release named", UpdateRules.acceptsVersion(901, 900, 862))
        assertFalse("Reinstalling the same version is refused", UpdateRules.acceptsVersion(862, 862, 862))
        assertFalse("A downgrade is refused", UpdateRules.acceptsVersion(800, 800, 862))
    }

    @Test
    fun anUpdateMustBeSignedByTheInstalledCertificates() {
        assertTrue(UpdateRules.sameSigner(setOf("a"), setOf("a")))
        assertFalse(UpdateRules.sameSigner(setOf("a"), setOf("b")))
        assertFalse(UpdateRules.sameSigner(setOf("a"), setOf("a", "b")))
        assertFalse("No certificate is no proof", UpdateRules.sameSigner(emptySet(), emptySet()))
    }

    @Test
    fun onlyTheDownloadersFileIsInstallable() {
        val updates = folder.newFolder("gromi", "updates")
        val apk = File(updates, UpdateRules.APK)
        assertFalse("A missing file is not installable", UpdateRules.validFile(apk, updates))
        apk.writeText("apk")
        assertTrue(UpdateRules.validFile(apk, updates))
        assertTrue(UpdateRules.validFile(File(updates, "../updates/${UpdateRules.APK}"), updates))
        assertFalse(UpdateRules.validFile(File(updates, "other.apk").apply { writeText("x") }, updates))
        assertFalse(UpdateRules.validFile(File(folder.root, UpdateRules.APK).apply { writeText("x") }, updates))
    }

    @Test
    fun aPickedNameCannotLeaveItsFolder() {
        assertEquals("photo.png", DocumentRules.safeName("photo.png"))
        assertEquals("passwd", DocumentRules.safeName("../../etc/passwd"))
        assertEquals("b.txt", DocumentRules.safeName("a\\b.txt"))
        assertEquals("ab", DocumentRules.safeName("a\u0000\u007fb"))
        assertEquals("attachment", DocumentRules.safeName(null))
        assertEquals("attachment", DocumentRules.safeName(".."))
        assertEquals("attachment", DocumentRules.safeName("dir/"))
        assertEquals(200, DocumentRules.safeName("x".repeat(300)).length)
        val longName = DocumentRules.safeName("📷".repeat(100) + ".jpg")
        assertEquals("📷".repeat(62) + ".jpg", longName)
        assertEquals("report.pdf", DocumentRules.saveTitle("exports/report.pdf"))
    }

    @Test
    fun aCopyStopsAtItsBound() {
        assertEquals(32 * 1024 * 1024, DocumentRules.MAX_BYTES)
        val exact = ByteArrayOutputStream()
        DocumentRules.copyBounded(ByteArrayInputStream(ByteArray(20_000)), exact, limit = 20_000)
        assertEquals(20_000, exact.size())
        try {
            DocumentRules.copyBounded(ByteArrayInputStream(ByteArray(20_001)), ByteArrayOutputStream(), limit = 20_000)
            fail("One byte over the bound must be refused")
        } catch (error: IllegalArgumentException) {
            assertEquals("Selected file exceeds 32 MiB", error.message)
        }
    }
}
