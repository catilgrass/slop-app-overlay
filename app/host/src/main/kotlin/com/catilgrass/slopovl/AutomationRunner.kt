package com.catilgrass.slopovl

import android.accessibilityservice.AccessibilityService
import android.content.Intent
import android.net.Uri
import android.view.accessibility.AccessibilityNodeInfo
import com.catilgrass.slopovl.engine.ScrollDirection
import com.catilgrass.slopovl.engine.Selector
import com.catilgrass.slopovl.engine.Step
import com.catilgrass.slopovl.engine.ancestors
import com.catilgrass.slopovl.engine.centerOf
import com.catilgrass.slopovl.engine.clickableTarget
import com.catilgrass.slopovl.engine.find
import java.util.concurrent.atomic.AtomicReference

/** Why a running action stopped. */
internal enum class AutomationFailure {
    /** The person pressed stop. */
    STOPPED,
    /** Another app became foreground. */
    LEFT_APP,
    /** The screen locked. */
    LOCKED,
    /** A password page or a sensitive package took over. */
    SECURE,
    /** The expected screen element was missing or the step failed. */
    PAGE_CHANGED,
}

/** Runs one action's steps on a worker thread and posts every result to the main thread. */
internal class AutomationRunner(
    private val service: SlopAccessibilityService,
    val targetPackage: String,
    private val steps: List<Step>,
    private val post: (Runnable) -> Unit,
    private val onProgress: (AutomationRunner, Int, Int) -> Unit,
    private val onSuccess: (AutomationRunner, Boolean) -> Unit,
    private val onFailure: (AutomationRunner, AutomationFailure) -> Unit,
) {
    private val stop = AtomicReference<AutomationFailure?>(null)
    @Volatile private var terminalInFlight = false
    private var worker: Thread? = null

    /** True once a call or URI launch has left the target app on purpose. */
    val isTerminalInFlight: Boolean
        get() = terminalInFlight

    fun start() {
        val thread = Thread({ runSteps() }, "slop-automation")
        thread.isDaemon = true
        worker = thread
        thread.start()
    }

    fun cancel(reason: AutomationFailure) {
        stop.compareAndSet(null, reason)
        worker?.interrupt()
    }

    private fun runSteps() {
        try {
            for ((index, step) in steps.withIndex()) {
                checkStopped()
                post { onProgress(this, index + 1, steps.size) }
                when (step) {
                    is Step.Click -> click(step.selector)
                    is Step.Tap -> tap(step)
                    Step.Back -> back()
                    is Step.Wait -> waitStep(step.ms)
                    is Step.WaitFor -> waitFor(step)
                    is Step.Scroll -> scroll(step)
                    is Step.Call -> {
                        launchDialer(step.number)
                        return
                    }
                    is Step.OpenUri -> {
                        launchUri(step.uri)
                        return
                    }
                }
            }
            checkStopped()
            post { onSuccess(this, false) }
        } catch (error: StopSignal) {
            post { onFailure(this, error.reason) }
        } catch (error: StepFailure) {
            post { onFailure(this, error.reason) }
        } catch (error: InterruptedException) {
            post { onFailure(this, stop.get() ?: AutomationFailure.PAGE_CHANGED) }
        } catch (error: RuntimeException) {
            post { onFailure(this, AutomationFailure.PAGE_CHANGED) }
        }
    }

    private fun guard(): LiveSnapshot {
        checkStopped()
        if (service.isDeviceLocked()) throw StepFailure(AutomationFailure.LOCKED)
        val snapshot = service.captureSnapshot() ?: throw StepFailure(AutomationFailure.PAGE_CHANGED)
        if (snapshot.screen.secure) throw StepFailure(AutomationFailure.SECURE)
        if (snapshot.screen.packageName != targetPackage) {
            throw StepFailure(AutomationFailure.LEFT_APP)
        }
        return snapshot
    }

    private fun click(selector: Selector) {
        val snapshot = guard()
        val node = selector.find(snapshot.screen) ?: throw StepFailure(AutomationFailure.PAGE_CHANGED)
        val target =
            clickableTarget(snapshot.screen, node)
                ?: throw StepFailure(AutomationFailure.PAGE_CHANGED)
        val reference =
            snapshot.ref(target.id) ?: throw StepFailure(AutomationFailure.PAGE_CHANGED)
        if (!reference.performAction(AccessibilityNodeInfo.ACTION_CLICK)) {
            throw StepFailure(AutomationFailure.PAGE_CHANGED)
        }
    }

    private fun tap(step: Step.Tap) {
        val snapshot = guard()
        val selector = step.selector
        val point =
            if (selector != null) {
                val node =
                    selector.find(snapshot.screen)
                        ?: throw StepFailure(AutomationFailure.PAGE_CHANGED)
                centerOf(node) ?: throw StepFailure(AutomationFailure.PAGE_CHANGED)
            } else {
                step.point ?: throw StepFailure(AutomationFailure.PAGE_CHANGED)
            }
        // The running page sits above the target and would swallow the synthetic touch.
        service.setOverlayTouchable(false)
        try {
            val dispatched = service.dispatchTap(point.x, point.y)
            if (!dispatched) {
                throw StepFailure(AutomationFailure.PAGE_CHANGED)
            }
        } finally {
            service.setOverlayTouchable(true)
        }
    }

    private fun back() {
        guard()
        if (!service.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)) {
            throw StepFailure(AutomationFailure.PAGE_CHANGED)
        }
    }

    private fun waitStep(ms: Int) {
        var remaining = ms
        while (remaining > 0) {
            checkStopped()
            val chunk = minOf(remaining, 100)
            Thread.sleep(chunk.toLong())
            remaining -= chunk
        }
    }

    private fun waitFor(step: Step.WaitFor) {
        val deadline = System.currentTimeMillis() + step.timeout
        while (true) {
            checkStopped()
            if (service.isDeviceLocked()) throw StepFailure(AutomationFailure.LOCKED)
            // An activity transition can briefly expose no application window; keep waiting for the node.
            val snapshot = service.captureSnapshot()
            if (snapshot != null) {
                if (snapshot.screen.secure) throw StepFailure(AutomationFailure.SECURE)
                if (snapshot.screen.packageName != targetPackage) {
                    throw StepFailure(AutomationFailure.LEFT_APP)
                }
                if (step.selector.find(snapshot.screen) != null) {
                    return
                }
            }
            val remaining = deadline - System.currentTimeMillis()
            if (remaining <= 0) {
                throw StepFailure(AutomationFailure.PAGE_CHANGED)
            }
            Thread.sleep(minOf(remaining, 100L))
        }
    }

    private fun scroll(step: Step.Scroll) {
        val snapshot = guard()
        val node = step.selector.find(snapshot.screen) ?: throw StepFailure(AutomationFailure.PAGE_CHANGED)
        val candidates = listOf(node) + ancestors(snapshot.screen, node)
        val reference =
            candidates.firstNotNullOfOrNull { candidate ->
                snapshot.ref(candidate.id)?.takeIf { it.isScrollable }
            } ?: throw StepFailure(AutomationFailure.PAGE_CHANGED)
        val action =
            if (step.direction == ScrollDirection.Down) {
                AccessibilityNodeInfo.ACTION_SCROLL_FORWARD
            } else {
                AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD
            }
        if (!reference.performAction(action)) {
            throw StepFailure(AutomationFailure.PAGE_CHANGED)
        }
    }

    private fun launchDialer(number: String) {
        guard()
        terminalInFlight = true
        val intent =
            Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", number, null))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (!service.startExternal(intent)) {
            terminalInFlight = false
            throw StepFailure(AutomationFailure.PAGE_CHANGED)
        }
        post { onSuccess(this, true) }
    }

    private fun launchUri(uri: String) {
        guard()
        terminalInFlight = true
        val intent =
            Intent(Intent.ACTION_VIEW, Uri.parse(uri))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (!service.startExternal(intent)) {
            terminalInFlight = false
            throw StepFailure(AutomationFailure.PAGE_CHANGED)
        }
        post { onSuccess(this, true) }
    }

    private fun checkStopped() {
        stop.get()?.let { reason -> throw StopSignal(reason) }
    }

    private class StopSignal(val reason: AutomationFailure) : Exception()

    private class StepFailure(val reason: AutomationFailure) : Exception()
}
