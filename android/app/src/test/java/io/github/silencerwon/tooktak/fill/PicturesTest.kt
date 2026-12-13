package io.github.silencerwon.tooktak.fill

import android.media.ExifInterface
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PicturesTest {
    @Test
    fun onlyPicturesAreKeptAsAttachments() {
        assertTrue(isPictureType("image/jpeg", shared = "image/*"))
        assertTrue(isPictureType("image/png", shared = "text/plain"))
        assertFalse(isPictureType("text/plain", shared = "text/plain"))
        assertFalse(isPictureType("application/pdf", shared = "image/*"))
    }

    /** Some apps do not say what the file is: then what the sharing said is believed. */
    @Test
    fun aFileWithoutATypeFollowsTheSharing() {
        assertTrue(isPictureType(null, shared = "image/*"))
        assertFalse(isPictureType(null, shared = "text/plain"))
        assertFalse(isPictureType(null, shared = null))
    }

    /** A picture taken with the phone upright is stored on its side. */
    @Test
    fun aPictureIsTurnedAsItsFileSays() {
        assertEquals(0, turnOf(ExifInterface.ORIENTATION_NORMAL))
        assertEquals(90, turnOf(ExifInterface.ORIENTATION_ROTATE_90))
        assertEquals(180, turnOf(ExifInterface.ORIENTATION_ROTATE_180))
        assertEquals(270, turnOf(ExifInterface.ORIENTATION_ROTATE_270))
        assertEquals(0, turnOf(ExifInterface.ORIENTATION_UNDEFINED))
    }

    @Test
    fun onlyCopiesFromBeforeAreCleared() {
        val dir = Files.createTempDirectory("shared").toFile()
        try {
            val old = File(dir, "shared-1.jpg").apply { writeText("a"); setLastModified(1_000_000) }
            val new = File(dir, "shared-2.jpg").apply { writeText("b"); setLastModified(3_000_000) }
            clearShared(dir, before = 2_000_000)
            assertFalse(old.exists())
            assertTrue(new.exists())
            // A folder that is not there yet is nothing to clear.
            clearShared(File(dir, "none"), before = 2_000_000)
        } finally {
            dir.deleteRecursively()
        }
    }
}
