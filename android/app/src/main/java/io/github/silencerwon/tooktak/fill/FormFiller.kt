package io.github.silencerwon.tooktak.fill

import android.graphics.Bitmap
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.withTimeout
import uniffi.tooktak_mobile.Draft

enum class Availability { Ready, Preparing, Unavailable }

/**
 * Something that runs a model on this device (contracts/extract.md). An implementation sends
 * the prompt as it is and returns the reply as it is; it sends nothing off the device.
 * Another model is added by writing another implementation.
 */
interface FormFiller {
    /** Shown in the settings. */
    val name: String

    suspend fun availability(): Availability

    /** The reply of the model. Throws when the model fails. */
    suspend fun run(prompt: String, image: Bitmap?): String
}

/** How filling the form ended. */
sealed interface FillOutcome {
    data class Done(val draft: Draft) : FillOutcome

    /** The model ran and gave nothing usable, failed, or took too long. */
    data object Failed : FillOutcome

    /** There is no model to run on this device right now. */
    data object Unavailable : FillOutcome
}

/**
 * Fills the form from a shared text: the core writes the prompt and reads the reply, the
 * filler runs the model in between. Gives up after `timeoutMs` (FR-040).
 */
class Filling(
    private val filler: FormFiller,
    private val prompt: (text: String, hasImage: Boolean) -> String,
    private val parse: (reply: String) -> Draft?,
    private val timeoutMs: Long = 10_000,
) {
    suspend fun fill(text: String, image: Bitmap?, hasImage: Boolean = image != null): FillOutcome {
        if (filler.availability() != Availability.Ready) return FillOutcome.Unavailable
        // With no text and no picture the model would make a task up.
        if (text.isBlank() && !hasImage) return FillOutcome.Failed
        return try {
            val reply = withTimeout(timeoutMs) { filler.run(prompt(text, hasImage), image) }
            parse(reply)?.let(FillOutcome::Done) ?: FillOutcome.Failed
        } catch (_: TimeoutCancellationException) {
            FillOutcome.Failed
        } catch (error: kotlinx.coroutines.CancellationException) {
            throw error
        } catch (_: Exception) {
            FillOutcome.Failed
        }
    }
}
