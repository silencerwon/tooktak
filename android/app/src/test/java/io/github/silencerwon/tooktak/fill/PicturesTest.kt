package io.github.silencerwon.tooktak.fill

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
}
