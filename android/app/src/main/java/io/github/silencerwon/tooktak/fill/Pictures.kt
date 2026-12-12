package io.github.silencerwon.tooktak.fill

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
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
            if (side <= LONG_SIDE) {
                decoded
            } else {
                val scale = LONG_SIDE.toFloat() / side
                Bitmap.createScaledBitmap(
                    decoded,
                    (decoded.width * scale).toInt().coerceAtLeast(1),
                    (decoded.height * scale).toInt().coerceAtLeast(1),
                    true,
                )
            }
        }.getOrNull()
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
