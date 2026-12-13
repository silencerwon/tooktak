package io.github.silencerwon.tooktak.sync

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.tooktak_mobile.MobileException
import uniffi.tooktak_mobile.SyncProgress
import uniffi.tooktak_mobile.SyncReport

private val EMPTY = SyncReport(0u, 0u, 0u, 0u, 0u, 0u, emptyList())

/** A store whose synchronizations wait until the test lets them end. */
private class FakeDoor(var isConnected: Boolean = true) : SyncDoor {
    val calls = mutableListOf<String>()
    val gates = ArrayDeque<CompletableDeferred<Unit>>()

    /** Tokens the store refuses. */
    val refused = mutableSetOf<String>()

    /** When set, a synchronization waits here before it ends. */
    var hold = false

    override suspend fun connected(): Boolean = isConnected

    private suspend fun run(name: String, token: String, progress: SyncProgress): SyncReport {
        calls += "$name:$token"
        if (token in refused) throw MobileException.Auth("거절됨")
        progress.onProgress(1u, 2u)
        if (hold) {
            val gate = CompletableDeferred<Unit>()
            gates += gate
            gate.await()
        }
        return EMPTY
    }

    override suspend fun connect(token: String, progress: SyncProgress): SyncReport {
        val report = run("connect", token, progress)
        isConnected = true
        return report
    }

    override suspend fun sync(token: String, progress: SyncProgress): SyncReport = run("sync", token, progress)
}

private class FakeTokens(var next: () -> TokenResult = { TokenResult.Token("t1") }) : TokenSource {
    val invalidated = mutableListOf<String>()

    override suspend fun token(): TokenResult = next()

    override suspend fun invalidate(token: String) {
        invalidated += token
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class SyncRunnerTest {
    private class Setup(scope: TestScope, connected: Boolean = true) {
        val door = FakeDoor(connected)
        val tokens = FakeTokens()
        var onScreen = true
        var finished = 0
        val ends = mutableListOf<SyncEnd>()
        val runner = SyncRunner(scope.backgroundScope, door, tokens, { onScreen }, { finished++ })

        init {
            scope.backgroundScope.launch(UnconfinedTestDispatcher(scope.testScheduler)) { runner.ends.toList(ends) }
        }
    }

    @Test
    fun requestsThatArriveWhileRunningBecomeOneRunAfterwards() = runTest {
        val s = Setup(this)
        s.door.hold = true
        s.runner.request()
        runCurrent()
        assertEquals(RunState.Running(1, 2), s.runner.state.value)

        repeat(3) { s.runner.request() }
        runCurrent()
        assertEquals(listOf("sync:t1"), s.door.calls)

        s.door.gates.removeFirst().complete(Unit)
        runCurrent()
        assertEquals(listOf("sync:t1", "sync:t1"), s.door.calls)

        s.door.gates.removeFirst().complete(Unit)
        runCurrent()
        assertEquals(2, s.door.calls.size)
        assertEquals(RunState.Idle, s.runner.state.value)
        assertEquals(listOf<SyncEnd>(SyncEnd.Ok(EMPTY), SyncEnd.Ok(EMPTY)), s.ends)
        assertEquals(2, s.finished)
    }

    @Test
    fun aConnectionAskedForWhileRunningIsMadeAfterwards() = runTest {
        val s = Setup(this)
        s.door.hold = true
        s.runner.request()
        runCurrent()

        s.runner.connect("fresh")
        runCurrent()
        assertEquals(listOf("sync:t1"), s.door.calls)

        s.door.gates.removeFirst().complete(Unit)
        runCurrent()
        assertEquals(listOf("sync:t1", "connect:fresh"), s.door.calls)

        s.door.gates.removeFirst().complete(Unit)
        runCurrent()
        assertEquals(2, s.door.calls.size)
        assertEquals(RunState.Idle, s.runner.state.value)
    }

    @Test
    fun nothingStartsWhenNotConnected() = runTest {
        val s = Setup(this, connected = false)
        s.runner.request()
        runCurrent()
        assertTrue(s.door.calls.isEmpty())
        assertTrue(s.ends.isEmpty())
        assertEquals(RunState.Idle, s.runner.state.value)
    }

    @Test
    fun nothingStartsWhileTheAppIsNotOnScreen() = runTest {
        val s = Setup(this)
        s.onScreen = false
        s.runner.request()
        s.runner.connect("fresh")
        runCurrent()
        assertTrue(s.door.calls.isEmpty())
    }

    @Test
    fun aRunThatWasAskedForIsDroppedWhenTheAppLeftTheScreen() = runTest {
        val s = Setup(this)
        s.door.hold = true
        s.runner.request()
        runCurrent()
        s.runner.request()
        s.onScreen = false
        s.door.gates.removeFirst().complete(Unit)
        runCurrent()
        // The one that was running finished; the second did not start.
        assertEquals(1, s.door.calls.size)
        assertEquals(1, s.ends.size)
    }

    @Test
    fun failingToGetATokenEndsTheRunWithoutCallingTheStore() = runTest {
        val s = Setup(this)
        s.tokens.next = { TokenResult.Failed("네트워크 없음") }
        s.runner.request()
        runCurrent()
        assertEquals(listOf<SyncEnd>(SyncEnd.Failed("네트워크 없음", signIn = false)), s.ends)
        assertTrue(s.door.calls.isEmpty())
    }

    @Test
    fun aTokenThatNeedsTheConsentScreenAsksToSignInAgain() = runTest {
        val s = Setup(this)
        // What the runner does when Play services answers with the consent screen. The
        // screen itself (a PendingIntent) cannot be made in a JVM test.
        s.tokens.next = { throw MobileException.Auth("Google 로그인이 필요함") }
        s.runner.request()
        runCurrent()
        assertEquals(listOf<SyncEnd>(SyncEnd.Failed("Google 로그인이 필요함", signIn = true)), s.ends)
        assertEquals(s.ends.last(), s.runner.last.value)
    }

    @Test
    fun aRefusedTokenIsForgottenAndAskedForOnce() = runTest {
        val s = Setup(this)
        s.door.refused += "old"
        val given = ArrayDeque(listOf("old", "new"))
        s.tokens.next = { TokenResult.Token(given.removeFirst()) }
        s.runner.request()
        runCurrent()
        assertEquals(listOf("old"), s.tokens.invalidated)
        assertEquals(listOf("sync:old", "sync:new"), s.door.calls)
        assertEquals(listOf<SyncEnd>(SyncEnd.Ok(EMPTY)), s.ends)
    }

    @Test
    fun aTokenRefusedTwiceEndsAsSignInAgain() = runTest {
        val s = Setup(this)
        s.door.refused += "t1"
        s.runner.request()
        runCurrent()
        assertEquals(listOf("sync:t1", "sync:t1"), s.door.calls)
        assertEquals(listOf<SyncEnd>(SyncEnd.Failed("거절됨", signIn = true)), s.ends)
    }

    @Test
    fun connectingUsesTheTokenOfTheConsentScreen() = runTest {
        val s = Setup(this, connected = false)
        s.runner.connect("fresh")
        runCurrent()
        assertEquals(listOf("connect:fresh"), s.door.calls)
        assertEquals(1, s.ends.size)

        // After that, a request synchronizes with a token asked for silently.
        s.runner.request()
        runCurrent()
        assertEquals(listOf("connect:fresh", "sync:t1"), s.door.calls)
    }

    @Test
    fun aFailureOfTheStoreIsReportedWithItsSentence() = runTest {
        val s = Setup(this)
        s.tokens.next = { TokenResult.Token("t1") }
        val door = object : SyncDoor {
            override suspend fun connected() = true

            override suspend fun connect(token: String, progress: SyncProgress): SyncReport = EMPTY

            override suspend fun sync(token: String, progress: SyncProgress): SyncReport =
                throw MobileException.Offline("Google Drive에 닿지 못함")
        }
        val ends = mutableListOf<SyncEnd>()
        val runner = SyncRunner(backgroundScope, door, s.tokens, { true })
        backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { runner.ends.toList(ends) }
        runner.request()
        runCurrent()
        assertEquals(listOf<SyncEnd>(SyncEnd.Failed("Google Drive에 닿지 못함", signIn = false)), ends)
        // The next request runs again.
        runner.request()
        runCurrent()
        assertEquals(2, ends.size)
    }
}
