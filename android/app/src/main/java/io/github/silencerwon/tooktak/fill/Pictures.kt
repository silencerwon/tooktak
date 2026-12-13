package io.github.silencerwon.tooktak.fill

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.media.ExifInterface
import android.net.Uri
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The longer side of a picture given to the model (research.md R7). */
private const val LONG_SIDE = 1_536

/** Decodes a picture for the model, scaled down so its longer side is at most 1,536 pixels. */
suspend fun pictureForModel(path: String): Bitmap? =
    withContext(Dispatchers.IO) {
        runCatching {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(path, bounds)
            val long = maxOf(bounds.outWidth, bounds.outHeight)
            if (long <= 0) return@runCatching null
            var sample = 1
            while (long / (sample * 2) >= LONG_SIDE) sample *= 2
            val decoded = BitmapFactory.decodeFile(path, BitmapFactory.Options().apply { inSampleSize = sample })
                ?: return@runCatching null
            val side = maxOf(decoded.width, decoded.height)
            val scale = if (side <= LONG_SIDE) 1f else LONG_SIDE.toFloat() / side
            val turn = turnOf(runCatching { orientationOf(path) }.getOrDefault(ExifInterface.ORIENTATION_NORMAL))
            if (scale == 1f && turn == 0) {
                decoded
            } else {
                // A camera often stores the picture lying on its side and says so in the file.
                val matrix = Matrix().apply {
                    postScale(scale, scale)
                    postRotate(turn.toFloat())
                }
                Bitmap.createBitmap(decoded, 0, 0, decoded.width, decoded.height, matrix, true)
            }
        }.getOrNull()
    }

private fun orientationOf(path: String): Int =
    ExifInterface(path).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)

/** The degrees, clockwise, that set a picture upright, from the orientation its file states. */
fun turnOf(orientation: Int): Int =
    when (orientation) {
        ExifInterface.ORIENTATION_ROTATE_90, ExifInterface.ORIENTATION_TRANSPOSE -> 90
        ExifInterface.ORIENTATION_ROTATE_180, ExifInterface.ORIENTATION_FLIP_VERTICAL -> 180
        ExifInterface.ORIENTATION_ROTATE_270, ExifInterface.ORIENTATION_TRANSVERSE -> 270
        else -> 0
    }

/**
 * True when a shared file is a picture. `type` is what the app that holds the file says it
 * is; when it says nothing, `shared`, the type of the whole sharing, is believed.
 */
fun isPictureType(type: String?, shared: String?): Boolean = (type ?: shared).orEmpty().startsWith("image/")

/** The pictures among the shared files, in the order they were shared. */
suspend fun picturesOf(context: Context, uris: List<Uri>, shared: String?): List<Uri> =
    withContext(Dispatchers.IO) {
        uris.filter { uri ->
            isPictureType(runCatching { context.contentResolver.getType(uri) }.getOrNull(), shared)
        }
    }

/**
 * Copies shared pictures into the app's cache, in the order they were shared. The address
 * another app gave may stop working when the activity ends, so the copy is made at once.
 */
suspend fun copyShared(context: Context, uris: List<Uri>, dir: File): List<String> =
    withContext(Dispatchers.IO) {
        dir.mkdirs()
        val stamp = System.currentTimeMillis()
        uris.mapIndexedNotNull { index, uri ->
            runCatching {
                val type = context.contentResolver.getType(uri).orEmpty()
                val extension = when {
                    type.endsWith("png") -> "png"
                    type.endsWith("webp") -> "webp"
                    type.endsWith("gif") -> "gif"
                    type.endsWith("heic") || type.endsWith("heif") -> "heic"
                    else -> "jpg"
                }
                val name = if (uris.size == 1) "shared-$stamp.$extension" else "shared-$stamp-${index + 1}.$extension"
                val target = File(dir, name)
                context.contentResolver.openInputStream(uri)?.use { input ->
                    target.outputStream().use { output -> input.copyTo(output) }
                } ?: return@runCatching null
                target.path
            }.getOrNull()
        }
    }

/**
 * Deletes the copies of shared pictures made before `before`. A copy is left behind when the
 * app is closed by the system while the form is open; the next start of the app clears it.
 */
fun clearShared(dir: File, before: Long) {
    dir.listFiles()?.forEach { file -> if (file.lastModified() < before) file.delete() }
}
