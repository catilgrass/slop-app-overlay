package com.catilgrass.slopovl

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Path
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityWindowInfo
import android.widget.Toast
import com.catilgrass.slopovl.engine.ActResult
import com.catilgrass.slopovl.engine.ActionStyle
import com.catilgrass.slopovl.engine.ModuleRunner
import com.catilgrass.slopovl.engine.ProtocolException
import com.catilgrass.slopovl.engine.RenderResult
import com.catilgrass.slopovl.engine.RenderView
import com.catilgrass.slopovl.engine.ScreenModel
import com.catilgrass.slopovl.engine.Step
import com.catilgrass.slopovl.engine.screenModelToJsonString
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

internal data class InspectorSnapshot(
    val packageName: String,
    val nodeCount: Int,
    val json: String,
)

/** The accessibility service that decides when to cover the screen and runs the actions. */
class SlopAccessibilityService : AccessibilityService() {
    private enum class Mode {
        AUTO,
        OPENING,
        SUPPRESSED,
        CONFIRM,
        RUNNING,
        ERROR,
        FAMILY,
        QUICK,
        COMPLETION,
        LEAVING,
        OWN_APP,
        OFF,
    }

    private data class PendingConfirm(
        val runner: ModuleRunner,
        val screenId: String,
        val packageName: String,
        val actionId: String,
        val result: ActResult,
    )

    private data class ModuleMatch(val runner: ModuleRunner, val result: RenderResult)

    companion object {
        @Volatile
        internal var instance: SlopAccessibilityService? = null

        private const val REFRESH_DELAY_MS = 100L
        private const val RECOGNITION_DELAY_MS = 300L
        private const val OPENING_DELAY_MS = 260L
        private const val SETTLE_REFRESH_MS = 600L
        private const val LEAVING_FALLBACK_MS = 1500L
    }

    private val handler = Handler(Looper.getMainLooper())
    private lateinit var store: ModuleStore
    private lateinit var contactStore: ContactStore
    private lateinit var overlays: OverlayController

    private var runners: List<ModuleRunner> = emptyList()
    private val moduleState = LinkedHashMap<String, Any>()
    private var activePackage: String? = null
    @Volatile private var lastEventPackage: String? = null
    @Volatile private var lastEventClass: String? = null
    @Volatile private var foregroundPackage: String? = null
    private var mode: Mode = Mode.AUTO
    private var currentRunner: ModuleRunner? = null
    private var currentRender: RenderResult? = null
    private var currentScreenId: String? = null
    private var lastMatchedScreenId: String? = null
    private var pendingConfirm: PendingConfirm? = null
    private var activeRunner: AutomationRunner? = null
    private var activeSteps: List<Step> = emptyList()
    private var leavingPackage: String? = null
    private var refreshRunnable: Runnable? = null
    private var settleRunnable: Runnable? = null
    private var leavingRunnable: Runnable? = null
    private var lastInspector: InspectorSnapshot? = null
    private var receiverRegistered = false

    private val screenReceiver =
        object : BroadcastReceiver() {
            override fun onReceive(context: Context?, intent: Intent?) {
                when (intent?.action) {
                    Intent.ACTION_SCREEN_OFF -> onScreenOff()
                    Intent.ACTION_SCREEN_ON -> if (!isDeviceLocked()) resumeAfterUnlock()
                    Intent.ACTION_USER_PRESENT -> resumeAfterUnlock()
                }
            }
        }

    override fun onCreate() {
        super.onCreate()
        store = ModuleStore(filesDir)
        contactStore = ContactStore(Prefs.shared(this))
    }

    override fun onServiceConnected() {
        super.onServiceConnected()
        instance = this
        overlays =
            OverlayController(
                service = this,
                onBallTapped = { onBallTapped() },
                onFamily = { openFamily() },
                onBack = { backFromOverlay() },
                onHome = { goHome() },
            )
        registerScreenReceiver()
        reloadModules()
        if (HostForeground.isActive()) {
            enterOwnApp()
        } else {
            mode = Mode.AUTO
            overlays.showBallOnly()
            scheduleAutoRefresh(0)
        }
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        if (event == null) return
        if (!::overlays.isInitialized) return
        val packageName = event.packageName?.toString() ?: return
        val isWindowState = event.eventType == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED
        val className = event.className?.toString().orEmpty()

        if (packageName == this.packageName) {
            if (
                isWindowState &&
                (className == MainActivity::class.java.name ||
                    className == ModuleImportActivity::class.java.name)
            ) {
                enterOwnApp()
            }
            return
        }
        if (mode == Mode.OFF) return
        if (isWindowState) {
            // System bars and input methods send window state changes without
            // changing the foreground app.
            if (!isApplicationWindow(event)) return
            foregroundPackage = packageName
            lastEventPackage = packageName
            lastEventClass = className
        }
        when (mode) {
            Mode.RUNNING -> {
                val runner = activeRunner
                if (
                    isWindowState &&
                    runner != null &&
                    packageName != runner.targetPackage &&
                    !runner.isTerminalInFlight
                ) {
                    cancelActiveRunner(AutomationFailure.LEFT_APP)
                    pendingConfirm = null
                    clearState()
                    clearCurrent()
                    mode = Mode.AUTO
                    activePackage = packageName
                    showRecognition(packageName)
                }
                return
            }
            Mode.LEAVING -> {
                if (isWindowState && packageName != leavingPackage) {
                    mode = Mode.AUTO
                    activePackage = packageName
                    clearState()
                    clearCurrent()
                    showRecognition(packageName)
                }
                return
            }
            Mode.OWN_APP -> {
                if (isWindowState) {
                    // The user can import modules while the host is foreground.
                    reloadModules()
                    mode = Mode.AUTO
                    activePackage = packageName
                    scheduleAutoRefresh(REFRESH_DELAY_MS)
                }
                return
            }
            Mode.OFF -> return
            else -> {}
        }

        if (isWindowState) {
            if (packageName != activePackage) {
                cancelActiveRunner(AutomationFailure.LEFT_APP)
                pendingConfirm = null
                clearState()
                clearCurrent()
                activePackage = packageName
                mode = Mode.AUTO
                showRecognition(packageName)
                return
            }
            when (mode) {
                Mode.AUTO -> {
                    if (overlays.isPageVisible()) {
                        scheduleAutoRefresh(REFRESH_DELAY_MS)
                        scheduleSettleRefresh()
                    } else {
                        showRecognition(packageName)
                    }
                }
                Mode.SUPPRESSED -> {}
                Mode.OPENING, Mode.CONFIRM, Mode.ERROR, Mode.FAMILY, Mode.QUICK, Mode.COMPLETION -> {
                    pendingConfirm = null
                    clearState()
                    clearCurrent()
                    mode = Mode.AUTO
                    showRecognition(packageName)
                }
                else -> {}
            }
            return
        }

        if (mode == Mode.AUTO && (activePackage == null || packageName == activePackage)) {
            scheduleAutoRefresh(REFRESH_DELAY_MS)
        }
    }

    private fun isApplicationWindow(event: AccessibilityEvent): Boolean {
        val windowId = event.windowId
        if (windowId < 0) return false
        return try {
            windows.any { window ->
                window.id == windowId && window.type == AccessibilityWindowInfo.TYPE_APPLICATION
            }
        } catch (error: RuntimeException) {
            false
        }
    }

    override fun onInterrupt() {
        if (!::overlays.isInitialized) return
        cancelActiveRunner(AutomationFailure.LEFT_APP)
        pendingConfirm = null
        clearState()
        clearCurrent()
        removePendingAutoRefresh()
        removeSettleRefresh()
        removePendingLeaving()
        mode = Mode.OFF
        overlays.hideEverything()
    }

    override fun onDestroy() {
        cancelActiveRunner(AutomationFailure.LEFT_APP)
        removePendingAutoRefresh()
        removeSettleRefresh()
        removePendingLeaving()
        unregisterScreenReceiver()
        if (::overlays.isInitialized) overlays.destroy()
        if (instance === this) instance = null
        clearState()
        clearCurrent()
        mode = Mode.OFF
        super.onDestroy()
    }

    internal fun onModulesChanged() {
        reloadModules()
        pendingConfirm = null
        clearState()
        clearCurrent()
        if (mode == Mode.RUNNING) {
            cancelActiveRunner(AutomationFailure.LEFT_APP)
            mode = Mode.AUTO
        }
        if (mode != Mode.OWN_APP && mode != Mode.OFF) {
            mode = Mode.AUTO
            scheduleAutoRefresh(0)
        }
    }

    internal fun suspendForOwnApp() {
        if (::overlays.isInitialized) enterOwnApp()
    }

    internal fun inspectorSnapshot(): InspectorSnapshot? = lastInspector

    internal fun clearInspectorSnapshot() {
        lastInspector = null
    }

    internal fun setOverlayTouchable(touchable: Boolean) {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            if (::overlays.isInitialized) overlays.setPageTouchable(touchable)
            return
        }
        // The page window is updated on the main thread; wait so the gesture cannot race the flag.
        val latch = CountDownLatch(1)
        handler.post {
            if (::overlays.isInitialized) overlays.setPageTouchable(touchable)
            latch.countDown()
        }
        try {
            latch.await(500, TimeUnit.MILLISECONDS)
        } catch (error: InterruptedException) {
            Thread.currentThread().interrupt()
        }
    }

    private fun reloadModules() {
        runners =
            store
                .installed()
                .filter { it.effectiveEnabled }
                .mapNotNull { installed ->
                    installed.definition?.let { definition -> ModuleRunner(definition) }
                }
    }

    private fun registerScreenReceiver() {
        if (receiverRegistered) return
        val filter =
            IntentFilter().apply {
                addAction(Intent.ACTION_SCREEN_OFF)
                addAction(Intent.ACTION_SCREEN_ON)
                addAction(Intent.ACTION_USER_PRESENT)
            }
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                registerReceiver(screenReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
            } else {
                registerReceiver(screenReceiver, filter)
            }
            receiverRegistered = true
        } catch (error: RuntimeException) {
            receiverRegistered = false
        }
    }

    private fun unregisterScreenReceiver() {
        if (!receiverRegistered) return
        try {
            unregisterReceiver(screenReceiver)
        } catch (error: RuntimeException) {
            // The receiver may already be gone while the service is torn down.
        }
        receiverRegistered = false
    }

    private fun onScreenOff() {
        cancelActiveRunner(AutomationFailure.LOCKED)
        pendingConfirm = null
        clearState()
        clearCurrent()
        removePendingAutoRefresh()
        removeSettleRefresh()
        removePendingLeaving()
        mode = Mode.OFF
        activePackage = null
        if (::overlays.isInitialized) overlays.hideEverything()
    }

    private fun resumeAfterUnlock() {
        if (mode != Mode.OFF || isDeviceLocked()) return
        if (HostForeground.isActive() || foregroundPackage == packageName) {
            enterOwnApp()
            return
        }
        mode = Mode.AUTO
        activePackage = null
        overlays.showBallOnly()
        scheduleAutoRefresh(200)
    }

    private fun enterOwnApp() {
        cancelActiveRunner(AutomationFailure.LEFT_APP)
        pendingConfirm = null
        clearState()
        clearCurrent()
        removePendingAutoRefresh()
        removeSettleRefresh()
        removePendingLeaving()
        mode = Mode.OWN_APP
        activePackage = null
        foregroundPackage = packageName
        overlays.hideEverything()
    }

    private fun cancelActiveRunner(reason: AutomationFailure) {
        val runner = activeRunner
        activeRunner = null
        runner?.cancel(reason)
    }

    private fun clearState() {
        moduleState.clear()
    }

    private fun installState(state: Map<String, Any>) {
        moduleState.clear()
        moduleState.putAll(state)
    }

    private fun clearCurrent() {
        currentRunner = null
        currentRender = null
        currentScreenId = null
    }

    private fun scheduleAutoRefresh(delayMs: Long) {
        removePendingAutoRefresh()
        val runnable =
            Runnable {
                refreshRunnable = null
                refreshAuto()
            }
        refreshRunnable = runnable
        handler.postDelayed(runnable, delayMs)
    }

    private fun removePendingAutoRefresh() {
        refreshRunnable?.let { handler.removeCallbacks(it) }
        refreshRunnable = null
    }

    private fun scheduleSettleRefresh() {
        removeSettleRefresh()
        val runnable =
            Runnable {
                settleRunnable = null
                refreshAuto()
            }
        settleRunnable = runnable
        handler.postDelayed(runnable, SETTLE_REFRESH_MS)
    }

    private fun removeSettleRefresh() {
        settleRunnable?.let { handler.removeCallbacks(it) }
        settleRunnable = null
    }

    private fun showRecognition(packageName: String) {
        if (hasModuleFor(packageName)) {
            overlays.showHintAndBall("正在识别")
            scheduleAutoRefresh(RECOGNITION_DELAY_MS)
        } else {
            overlays.showBallOnly()
            scheduleAutoRefresh(REFRESH_DELAY_MS)
        }
    }

    private fun scheduleLeavingFallback() {
        removePendingLeaving()
        val runnable =
            Runnable {
                leavingRunnable = null
                if (mode == Mode.LEAVING) {
                    mode = Mode.AUTO
                    activePackage = foregroundPackage
                    clearState()
                    clearCurrent()
                    scheduleAutoRefresh(0)
                }
            }
        leavingRunnable = runnable
        handler.postDelayed(runnable, LEAVING_FALLBACK_MS)
    }

    private fun removePendingLeaving() {
        leavingRunnable?.let { handler.removeCallbacks(it) }
        leavingRunnable = null
    }

    private fun refreshAuto() {
        if (mode != Mode.AUTO) return
        if (HostForeground.isActive()) {
            enterOwnApp()
            return
        }
        val snapshot = captureSnapshot()
        if (snapshot == null) {
            clearCurrent()
            if (foregroundPackage == packageName) {
                enterOwnApp()
            } else {
                overlays.showBallOnly()
            }
            return
        }
        val screen = snapshot.screen
        if (activePackage != screen.packageName) {
            clearState()
            activePackage = screen.packageName
            clearCurrent()
        }
        foregroundPackage = screen.packageName
        maybeSaveInspector(screen)
        if (screen.secure) {
            clearState()
            pendingConfirm = null
            clearCurrent()
            overlays.showSecurePill()
            return
        }
        val match = matchModule(screen)
        if (match == null) {
            clearCurrent()
            if (hasModuleFor(screen.packageName)) {
                overlays.showHintAndBall("不认识")
            } else {
                overlays.showBallOnly()
            }
            return
        }
        val view = match.result.view
        if (view == null) {
            clearCurrent()
            overlays.showBallOnly()
            return
        }
        if (match.result == currentRender && match.runner === currentRunner) return
        // A recognized screen must not open the panel on its own; only the help tap does.
        if (overlays.isPageVisible()) {
            displayModule(match.runner, match.result)
        } else {
            currentRunner = match.runner
            currentRender = match.result
            currentScreenId = match.result.matched
            overlays.showHintAndBall("已识别")
        }
    }

    private fun matchModule(screen: ScreenModel): ModuleMatch? {
        for (runner in runners) {
            if (!runner.module.packages.contains(screen.packageName)) continue
            val result = runner.render(screen, moduleState) ?: continue
            var matched = result
            if (
                result.matched == runner.module.home &&
                    lastMatchedScreenId != result.matched &&
                    moduleState.isNotEmpty()
            ) {
                val cleared = runner.render(screen, emptyMap())
                if (cleared?.matched == result.matched) {
                    clearState()
                    matched = cleared
                }
            }
            lastMatchedScreenId = matched.matched
            return ModuleMatch(runner, matched)
        }
        lastMatchedScreenId = null
        return null
    }

    private fun hasModuleFor(packageName: String): Boolean =
        runners.any { it.module.packages.contains(packageName) }

    private fun displayModule(runner: ModuleRunner, result: RenderResult) {
        val view = result.view ?: return
        currentRunner = runner
        currentRender = result
        currentScreenId = result.matched
        overlays.showPage(moduleSpec(runner, view))
    }

    private fun moduleSpec(runner: ModuleRunner, view: RenderView): OverlaySpec {
        val actions =
            view.actions.map { action ->
                OverlayAction(
                    label = action.label,
                    icon = action.icon,
                    style = action.style,
                    hue = action.hue,
                    onClick = { onActionPressed(runner, action.id) },
                )
            }
        return OverlaySpec(
            title = view.title,
            subtitle = view.subtitle,
            metrics = view.metrics,
            layout = view.layout,
            actions = actions,
            bottomButtons = standardBottom(),
        )
    }

    private fun standardBottom(): List<OverlayButton> =
        listOf(
            OverlayButton("联系家人", "family", ActionStyle.Normal) { openFamily() },
        )

    private fun maybeSaveInspector(screen: ScreenModel) {
        if (!Prefs.devMode(this) || screen.secure) return
        lastInspector =
            InspectorSnapshot(
                packageName = screen.packageName,
                nodeCount = screen.nodes.size,
                json = screenModelToJsonString(screen),
            )
    }

    private fun onBallTapped() {
        if (
            mode == Mode.OFF ||
                mode == Mode.OWN_APP ||
                mode == Mode.RUNNING ||
                mode == Mode.OPENING ||
                mode == Mode.CONFIRM ||
                mode == Mode.ERROR ||
                mode == Mode.FAMILY ||
                mode == Mode.QUICK ||
                mode == Mode.COMPLETION
        ) {
            return
        }
        val snapshot = captureSnapshot()
        if (snapshot == null) {
            if (HostForeground.isActive() || foregroundPackage == packageName) {
                enterOwnApp()
            } else {
                pendingConfirm = null
                clearCurrent()
                openAfterOpeningDelay {
                    mode = Mode.QUICK
                    overlays.showPage(quickSpec())
                }
            }
            return
        }
        val screen = snapshot.screen
        if (activePackage != screen.packageName) {
            clearState()
            activePackage = screen.packageName
        }
        foregroundPackage = screen.packageName
        maybeSaveInspector(screen)
        pendingConfirm = null
        if (screen.secure) {
            clearState()
            clearCurrent()
            mode = Mode.AUTO
            overlays.showSecurePill()
            return
        }
        val match = matchModule(screen)
        if (match != null && match.result.view != null) {
            openAfterOpeningDelay {
                mode = Mode.AUTO
                displayModule(match.runner, match.result)
            }
        } else if (match != null) {
            clearCurrent()
            mode = Mode.AUTO
            overlays.showBallOnly()
        } else {
            clearCurrent()
            openAfterOpeningDelay {
                mode = Mode.QUICK
                overlays.showPage(quickSpec())
            }
        }
    }

    private fun openAfterOpeningDelay(open: () -> Unit) {
        mode = Mode.OPENING
        overlays.showHintAndBall("正在打开")
        // Keep the opening state visible so the panel feels like a window the person opened.
        handler.postDelayed(
            {
                if (mode == Mode.OPENING) {
                    open()
                }
            },
            OPENING_DELAY_MS,
        )
    }

    private fun onActionPressed(runner: ModuleRunner, actionId: String) {
        if (mode != Mode.AUTO) return
        if (runner !== currentRunner) {
            scheduleAutoRefresh(0)
            return
        }
        val snapshot = captureSnapshot()
        if (snapshot == null) {
            onPageChangedDuringAction()
            return
        }
        val screen = snapshot.screen
        if (screen.packageName != activePackage || screen.secure) {
            onPageChangedDuringAction()
            return
        }
        val fresh = runner.render(screen, moduleState)
        val view = fresh?.view
        if (fresh == null || view == null || fresh.matched != currentScreenId) {
            onPageChangedDuringAction()
            return
        }
        val action = view.actions.firstOrNull { it.id == actionId }
        if (action == null) {
            onPageChangedDuringAction()
            return
        }
        val result =
            try {
                runner.act(screen, actionId, moduleState)
            } catch (error: ProtocolException) {
                showFailPage()
                return
            }
        if (result == null) {
            onPageChangedDuringAction()
            return
        }
        currentRender = fresh
        currentScreenId = fresh.matched
        if (result.confirm != null) {
            val pending =
                PendingConfirm(
                    runner = runner,
                    screenId = fresh.matched,
                    packageName = screen.packageName,
                    actionId = actionId,
                    result = result,
                )
            pendingConfirm = pending
            showConfirmPage(pending)
            return
        }
        installState(result.state)
        pendingConfirm = null
        if (result.steps.isEmpty()) {
            mode = Mode.AUTO
            clearCurrent()
            scheduleAutoRefresh(0)
        } else {
            startAutomation(screen.packageName, result)
        }
    }

    private fun onPageChangedDuringAction() {
        pendingConfirm = null
        clearState()
        clearCurrent()
        mode = Mode.AUTO
        overlays.showBallOnly()
        scheduleAutoRefresh(0)
    }

    private fun showConfirmPage(pending: PendingConfirm) {
        val confirm = pending.result.confirm ?: return
        clearCurrent()
        mode = Mode.CONFIRM
        val buttons =
            listOf(
                OverlayButton(confirm.cancel, "back", ActionStyle.Normal) { confirmCancelled() },
                OverlayButton(confirm.ok, "confirm", ActionStyle.Danger) { confirmAccepted() },
            )
        overlays.showPage(
            OverlaySpec(
                title = confirm.title,
                message = confirm.body,
                contentButtons = buttons,
                bottomButtons = standardBottom(),
            ),
        )
        pendingConfirm = pending
    }

    private fun confirmCancelled() {
        pendingConfirm = null
        mode = Mode.AUTO
        clearCurrent()
        scheduleAutoRefresh(0)
    }

    private fun confirmAccepted() {
        val pending = pendingConfirm ?: return
        pendingConfirm = null
        val snapshot = captureSnapshot()
        if (snapshot == null) {
            showFailPage()
            return
        }
        val screen = snapshot.screen
        if (screen.packageName != pending.packageName || screen.secure) {
            showFailPage()
            return
        }
        val fresh = pending.runner.render(screen, moduleState)
        val view = fresh?.view
        if (
            fresh == null ||
            view == null ||
            fresh.matched != pending.screenId ||
            view.actions.none { it.id == pending.actionId }
        ) {
            showFailPage()
            return
        }
        installState(pending.result.state)
        if (pending.result.steps.isEmpty()) {
            mode = Mode.AUTO
            clearCurrent()
            scheduleAutoRefresh(0)
        } else {
            startAutomation(pending.packageName, pending.result)
        }
    }

    private fun showFailPage() {
        pendingConfirm = null
        clearState()
        clearCurrent()
        mode = Mode.ERROR
        overlays.showPage(errorSpec("页面变了，请检查后再继续"))
    }

    private fun startAutomation(
        packageName: String,
        result: ActResult,
    ) {
        clearCurrent()
        mode = Mode.RUNNING
        activeSteps = result.steps
        val automation =
            AutomationRunner(
                service = this,
                targetPackage = packageName,
                steps = result.steps,
                post = { block -> handler.post(block) },
                onProgress = { active, index, total -> onAutomationProgress(active, index, total) },
                onSuccess = { active, leftApp -> onAutomationSuccess(active, leftApp) },
                onFailure = { active, reason -> onAutomationFailure(active, reason) },
            )
        activeRunner = automation
        overlays.showRunningPage(runningSpec(1, result.steps.size))
        automation.start()
    }

    private fun runningSpec(index: Int, total: Int): OverlaySpec {
        val stop =
            OverlayButton("停下", "close", ActionStyle.Danger) {
                activeRunner?.cancel(AutomationFailure.STOPPED)
            }
        val message = if (total > 0) "正在准备，共 $total 步" else "正在帮你操作"
        return OverlaySpec(
            title = "正在帮你操作",
            message = message,
            progress = if (total > 0) index.toFloat() / total else null,
            contentButtons = listOf(stop),
            bottomButtons = standardBottom(),
        )
    }

    private fun onAutomationProgress(active: AutomationRunner, index: Int, total: Int) {
        if (activeRunner !== active || mode != Mode.RUNNING) return
        val phase = activeSteps.getOrNull(index - 1)?.let { automationPhase(it) } ?: "正在识别页面"
        overlays.updateRunningMessage("$phase，第 $index 步，共 $total 步")
        if (total > 0) overlays.updateRunningProgress(index.toFloat() / total)
    }

    private fun automationPhase(step: Step): String =
        when (step) {
            is Step.Click, is Step.Tap -> "正在识别页面"
            is Step.Wait -> "正在等待"
            is Step.WaitFor -> "正在打开页面"
            Step.Back -> "正在返回上一页"
            is Step.Scroll -> "正在查找页面"
            is Step.Call -> "正在打开拨号"
            is Step.OpenUri -> "正在打开链接"
        }

    private fun onAutomationSuccess(active: AutomationRunner, leftApp: Boolean) {
        if (activeRunner !== active) return
        activeRunner = null
        pendingConfirm = null
        if (leftApp) {
            clearState()
            clearCurrent()
            overlays.showBallOnly()
            val foreground = foregroundPackage
            if (foreground != null && foreground != active.targetPackage && foreground != packageName) {
                mode = Mode.AUTO
                activePackage = foreground
                scheduleAutoRefresh(0)
            } else {
                mode = Mode.LEAVING
                leavingPackage = active.targetPackage
                scheduleLeavingFallback()
            }
            return
        }
        finishAction()
    }

    private fun finishAction() {
        pendingConfirm = null
        mode = Mode.AUTO
        clearCurrent()
        val snapshot = captureSnapshot()
        if (snapshot == null) {
            overlays.showBallOnly()
            return
        }
        val screen = snapshot.screen
        if (activePackage != screen.packageName) {
            clearState()
            activePackage = screen.packageName
        }
        foregroundPackage = screen.packageName
        maybeSaveInspector(screen)
        if (screen.secure) {
            clearState()
            overlays.showSecurePill()
            return
        }
        val match = matchModule(screen)
        if (match == null) {
            mode = Mode.COMPLETION
            overlays.showPage(completionSpec())
            return
        }
        val view = match.result.view
        if (view == null) {
            overlays.showBallOnly()
            return
        }
        displayModule(match.runner, match.result)
    }

    private fun onAutomationFailure(active: AutomationRunner, reason: AutomationFailure) {
        if (activeRunner !== active) return
        activeRunner = null
        pendingConfirm = null
        clearState()
        clearCurrent()
        when (reason) {
            AutomationFailure.LEFT_APP -> {
                mode = Mode.AUTO
                activePackage = foregroundPackage
                overlays.showBallOnly()
                scheduleAutoRefresh(0)
            }
            AutomationFailure.LOCKED -> {
                mode = Mode.OFF
                activePackage = null
                overlays.hideEverything()
            }
            AutomationFailure.SECURE -> {
                mode = Mode.AUTO
                overlays.showSecurePill()
            }
            AutomationFailure.PAGE_CHANGED -> {
                mode = Mode.ERROR
                overlays.showPage(errorSpec("页面变了，请检查后再继续"))
            }
            AutomationFailure.STOPPED -> {
                mode = Mode.ERROR
                overlays.showPage(errorSpec("没有继续操作"))
            }
        }
    }

    private fun completionSpec(): OverlaySpec =
        OverlaySpec(
            title = "好了",
            statusIcon = "confirm",
            statusColor = Palette.SUCCESS,
            bottomButtons = standardBottom(),
        )

    private fun errorSpec(message: String): OverlaySpec =
        OverlaySpec(
            title = "我先停手了",
            subtitle = message,
            statusIcon = "close",
            statusColor = Palette.WARN,
            bottomButtons = standardBottom(),
        )

    private fun quickSpec(): OverlaySpec =
        OverlaySpec(
            title = "不认识这个页面",
            statusIcon = "help",
            bottomButtons = standardBottom(),
        )

    private fun backFromOverlay() {
        when (mode) {
            Mode.AUTO -> {
                if (atModuleHome()) {
                    closePanelAtHome()
                } else {
                    navigateBackInApp()
                }
            }
            Mode.CONFIRM -> confirmCancelled()
            Mode.FAMILY -> closeHostPage()
            Mode.RUNNING -> {
                cancelActiveRunner(AutomationFailure.LEFT_APP)
                clearState()
                closeHostPage()
            }
            Mode.ERROR, Mode.COMPLETION -> closeHostPage()
            Mode.QUICK -> navigateBackInApp()
            else -> return
        }
    }

    private fun goHome() {
        if (mode == Mode.AUTO && atModuleHome()) return
        val from = activePackage ?: foregroundPackage
        cancelActiveRunner(AutomationFailure.LEFT_APP)
        pendingConfirm = null
        clearState()
        clearCurrent()
        mode = Mode.AUTO
        val launch = from
        if (launch != null && launch != packageName) {
            val intent = packageManager.getLaunchIntentForPackage(launch)
            if (intent != null) {
                intent.addFlags(
                    Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP,
                )
                if (startExternal(intent)) {
                    scheduleAutoRefresh(OPENING_DELAY_MS)
                    return
                }
            }
        }
        prepareLeaving(from, "正在回主页")
        val fallback =
            Intent(Intent.ACTION_MAIN)
                .addCategory(Intent.CATEGORY_HOME)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (!startExternal(fallback)) {
            mode = Mode.AUTO
            scheduleAutoRefresh(0)
        }
    }

    private fun atModuleHome(): Boolean {
        val runner = currentRunner ?: return false
        val screenId = currentScreenId ?: return false
        return runner.module.home == screenId
    }

    private fun closePanelAtHome() {
        cancelActiveRunner(AutomationFailure.LEFT_APP)
        pendingConfirm = null
        clearState()
        clearCurrent()
        removePendingAutoRefresh()
        mode = Mode.SUPPRESSED
        overlays.showBallOnly()
    }

    private fun navigateBackInApp() {
        pendingConfirm = null
        clearCurrent()
        mode = Mode.AUTO
        if (!performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)) {
            scheduleAutoRefresh(0)
            return
        }
        scheduleAutoRefresh(RECOGNITION_DELAY_MS)
    }

    private fun closeHostPage() {
        pendingConfirm = null
        clearCurrent()
        mode = Mode.AUTO
        scheduleAutoRefresh(0)
    }

    private fun openFamily() {
        if (mode == Mode.RUNNING) {
            cancelActiveRunner(AutomationFailure.LEFT_APP)
            clearState()
        }
        pendingConfirm = null
        clearCurrent()
        mode = Mode.FAMILY
        showFamilyPage()
    }

    private fun showFamilyPage() {
        val contacts = contactStore.load()
        val actions =
            contacts.map { contact ->
                OverlayAction(
                    label = "给${contact.name}打电话",
                    detail = contact.number,
                    icon = "phone",
                    style = ActionStyle.Primary,
                    onClick = { dialContact(contact.number) },
                )
            }
        val message =
            if (contacts.isEmpty()) {
                "还没有家人号码。"
            } else {
                null
            }
        val bottom =
            if (contacts.isEmpty()) {
                listOf(
                    OverlayButton("去设置", "accessibility", ActionStyle.Primary) { openSettings() },
                )
            } else {
                emptyList()
            }
        overlays.showPage(
            OverlaySpec(
                title = "家人",
                subtitle = "只打开拨号",
                message = message,
                actions = actions,
                bottomButtons = bottom,
            ),
        )
    }

    private fun dialContact(number: String) {
        val from = activePackage
        prepareLeaving(from, "正在拨号")
        val intent =
            Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", number, null))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (!startExternal(intent)) {
            mode = Mode.AUTO
            scheduleAutoRefresh(0)
            Toast.makeText(this, "没有找到拨号应用", Toast.LENGTH_LONG).show()
        }
    }

    private fun openSettings() {
        cancelActiveRunner(AutomationFailure.LEFT_APP)
        pendingConfirm = null
        clearState()
        clearCurrent()
        mode = Mode.OWN_APP
        activePackage = null
        overlays.hideEverything()
        val intent =
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (!startExternal(intent)) {
            mode = Mode.AUTO
            scheduleAutoRefresh(0)
        }
    }

    private fun prepareLeaving(fromPackage: String?, status: String) {
        cancelActiveRunner(AutomationFailure.LEFT_APP)
        pendingConfirm = null
        clearState()
        clearCurrent()
        mode = Mode.LEAVING
        leavingPackage = fromPackage ?: activePackage
        overlays.showHintAndBall(status)
        scheduleLeavingFallback()
    }

    internal fun captureSnapshot(): LiveSnapshot? =
        try {
            ScreenCapture.capture(this, packageName, lastEventPackage, lastEventClass)
        } catch (error: RuntimeException) {
            null
        }

    internal fun isDeviceLocked(): Boolean {
        val keyguard = getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager
        return keyguard.isKeyguardLocked
    }

    internal fun startExternal(intent: Intent): Boolean =
        try {
            startActivity(intent)
            true
        } catch (error: RuntimeException) {
            false
        }

    internal fun dispatchTap(x: Int, y: Int): Boolean {
        return try {
            val path = Path().apply { moveTo(x.toFloat(), y.toFloat()) }
            val gesture =
                GestureDescription.Builder()
                    .addStroke(GestureDescription.StrokeDescription(path, 0, 80))
                    .build()
            val latch = CountDownLatch(1)
            val completed = AtomicBoolean(false)
            val dispatched =
                dispatchGesture(
                    gesture,
                    object : AccessibilityService.GestureResultCallback() {
                        override fun onCompleted(gestureDescription: GestureDescription?) {
                            completed.set(true)
                            latch.countDown()
                        }

                        override fun onCancelled(gestureDescription: GestureDescription?) {
                            latch.countDown()
                        }
                    },
                    null,
                )
            if (!dispatched) {
                false
            } else {
                latch.await(1500, TimeUnit.MILLISECONDS)
                completed.get()
            }
        } catch (error: RuntimeException) {
            false
        }
    }
}
