package io.github.silencerwon.tooktak.fill

import android.graphics.Bitmap
import com.google.mlkit.genai.common.FeatureStatus
import com.google.mlkit.genai.prompt.Generation
import com.google.mlkit.genai.prompt.GenerativeModel
import com.google.mlkit.genai.prompt.ImagePart
import com.google.mlkit.genai.prompt.TextPart
import com.google.mlkit.genai.prompt.generateContentRequest
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.collect

/**
 * Gemini Nano through the ML Kit Prompt API (research.md R7). The model runs on the phone:
 * the prompt and the picture do not leave it.
 */
class NanoFormFiller : FormFiller {
    private val model: GenerativeModel by lazy { Generation.getClient() }

    @Volatile
    private var modelName: String? = null

    override val name: String
        get() = modelName?.let { "Gemini Nano ($it)" } ?: "Gemini Nano"

    override suspend fun availability(): Availability =
        try {
            when (model.checkStatus()) {
                FeatureStatus.AVAILABLE -> Availability.Ready
                FeatureStatus.DOWNLOADABLE, FeatureStatus.DOWNLOADING -> Availability.Preparing
                else -> Availability.Unavailable
            }
        } catch (error: CancellationException) {
            throw error
        } catch (_: Exception) {
            Availability.Unavailable
        }

    /**
     * Called when the app comes to the screen: starts the download when the model is not on
     * the phone yet, and loads it into memory when it is, so the first form is not slow.
     */
    suspend fun prepare() {
        try {
            when (model.checkStatus()) {
                FeatureStatus.DOWNLOADABLE -> model.download().collect()
                FeatureStatus.AVAILABLE -> {
                    modelName = runCatching { model.getBaseModelName() }.getOrNull()
                    model.warmup()
                }
                else -> Unit
            }
        } catch (error: CancellationException) {
            throw error
        } catch (_: Exception) {
            // The form works without the model.
        }
    }

    override suspend fun run(prompt: String, image: Bitmap?): String {
        val text = TextPart(prompt)
        val request =
            if (image != null) {
                generateContentRequest(ImagePart(image), text) {
                    temperature = 0.2f
                    maxOutputTokens = MAX_OUTPUT_TOKENS
                }
            } else {
                generateContentRequest(text) {
                    temperature = 0.2f
                    maxOutputTokens = MAX_OUTPUT_TOKENS
                }
            }
        return model.generateContent(request).candidates.firstOrNull()?.text.orEmpty()
    }

    private companion object {
        const val MAX_OUTPUT_TOKENS = 256
    }
}
