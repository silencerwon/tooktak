package io.github.silencerwon.tooktak.sync

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import com.google.android.gms.auth.api.identity.AuthorizationRequest
import com.google.android.gms.auth.api.identity.AuthorizationResult
import com.google.android.gms.auth.api.identity.ClearTokenRequest
import com.google.android.gms.auth.api.identity.Identity
import com.google.android.gms.common.api.Scope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.tasks.await

/** What asking for an access token came to. */
sealed interface TokenResult {
    /** A token to use now. It is kept in memory only and never written anywhere. */
    class Token(val value: String) : TokenResult

    /** The user has to choose an account and allow access on a screen first. */
    class NeedsConsent(val intent: PendingIntent) : TokenResult

    class Failed(val message: String) : TokenResult
}

/** Where the synchronization gets its access token. */
interface TokenSource {
    suspend fun token(): TokenResult

    /** Forgets a token Google refused, so the next one asked for is new. */
    suspend fun invalidate(token: String)
}

/**
 * Access tokens from Google Play services (research.md R3). The app asks for the one
 * permission `drive.file`, holds no client secret and stores no token: Play services keeps
 * and renews them.
 */
class Auth(context: Context) : TokenSource {
    private val client = Identity.getAuthorizationClient(context.applicationContext)

    private val request: AuthorizationRequest =
        AuthorizationRequest.builder().setRequestedScopes(listOf(Scope(DRIVE_FILE))).build()

    private fun read(result: AuthorizationResult): TokenResult {
        val pending = result.pendingIntent
        val token = result.accessToken
        return when {
            result.hasResolution() && pending != null -> TokenResult.NeedsConsent(pending)
            token != null -> TokenResult.Token(token)
            else -> TokenResult.Failed("Google이 접근 토큰을 주지 않음")
        }
    }

    override suspend fun token(): TokenResult =
        try {
            read(client.authorize(request).await())
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            TokenResult.Failed(error.message ?: "Google 로그인을 할 수 없음")
        }

    /** Reads what the consent screen returned. */
    fun fromConsent(data: Intent?): TokenResult =
        try {
            read(client.getAuthorizationResultFromIntent(data))
        } catch (error: Exception) {
            TokenResult.Failed("연결하지 않음")
        }

    override suspend fun invalidate(token: String) {
        try {
            client.clearToken(ClearTokenRequest.builder().setToken(token).build()).await()
        } catch (error: CancellationException) {
            throw error
        } catch (_: Exception) {
            // Nothing to forget.
        }
    }

    private companion object {
        /** The only permission Tooktak asks for: files the app itself made. */
        const val DRIVE_FILE = "https://www.googleapis.com/auth/drive.file"
    }
}
