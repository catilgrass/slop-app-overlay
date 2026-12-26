package com.catilgrass.slopovl

import android.accessibilityservice.AccessibilityService
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.os.Build
import android.text.SpannableString
import android.text.Spanned
import android.text.TextUtils
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.text.style.StyleSpan
import android.util.DisplayMetrics
import android.util.TypedValue
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowInsets
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.TextView
import com.catilgrass.slopovl.engine.ActionStyle
import com.catilgrass.slopovl.engine.Layout
import com.catilgrass.slopovl.engine.RenderMetric
import com.catilgrass.slopovl.engine.Tone
import kotlin.math.hypot

internal data class OverlayAction(
    val label: String,
    val detail: String? = null,
    val icon: String,
    val style: ActionStyle,
    val onClick: () -> Unit,
)

internal data class OverlayButton(
    val label: String,
    val icon: String?,
    val style: ActionStyle,
    val onClick: () -> Unit,
)

internal data class OverlaySpec(
    val title: String,
    val subtitle: String? = null,
    val greeting: String? = null,
    val showOriginal: Boolean = true,
    val onOriginal: () -> Unit = {},
    val metrics: List<RenderMetric> = emptyList(),
    val layout: Layout = Layout.List,
    val message: String? = null,
    val actions: List<OverlayAction> = emptyList(),
    val contentButtons: List<OverlayButton> = emptyList(),
    val statusIcon: String? = null,
    val statusColor: Int = Palette.PRIMARY,
    val progress: Float? = null,
    val bottomButtons: List<OverlayButton>,
)

/** Owns the floating ball, the strip and every full-screen overlay window. */
internal class OverlayController(
    private val service: AccessibilityService,
    private val onBallTapped: () -> Unit,
    private val onFamily: () -> Unit,
) {
    private val windowManager = service.getSystemService(Context.WINDOW_SERVICE) as WindowManager
    private val prefs = Prefs.shared(service)

    private var ballView: View? = null
    private var ballParams: WindowManager.LayoutParams? = null
    private var stripView: View? = null
    private var pillView: View? = null
    private var pageView: View? = null
    private var pageParams: WindowManager.LayoutParams? = null
    private var runningMessage: TextView? = null
    private var runningProgress: ProgressBar? = null

    fun showPage(spec: OverlaySpec) {
        showPageInternal(spec)
        runningMessage = null
        runningProgress = null
    }

    fun showRunningPage(spec: OverlaySpec) {
        val built = showPageInternal(spec)
        runningMessage = built?.message
        runningProgress = built?.progress
    }

    fun updateRunningMessage(text: String) {
        runningMessage?.text = text
    }

    fun updateRunningProgress(value: Float) {
        runningProgress?.progress = (value.coerceIn(0f, 1f) * 1000).toInt()
    }

    fun showBallOnly() {
        removePage()
        removeStrip()
        removePill()
        runningMessage = null
        runningProgress = null
        addBall()
    }

    fun showStripAndBall() {
        removePage()
        removePill()
        runningMessage = null
        runningProgress = null
        addBall()
        addStrip()
    }

    fun showSecurePill() {
        removePage()
        removeStrip()
        removeBall()
        runningMessage = null
        runningProgress = null
        addPill()
    }

    fun hideEverything() {
        removePage()
        removeStrip()
        removePill()
        removeBall()
        runningMessage = null
        runningProgress = null
    }

    fun destroy() {
        hideEverything()
    }

    fun onConfigurationChanged() {
        val view = ballView ?: return
        val params = ballParams ?: return
        val full = fullScreenSize()
        params.x = params.x.coerceIn(0, (full[0] - view.width).coerceAtLeast(0))
        params.y = clampBallY(params.y, view.height, full[1])
        windowManager.updateViewLayout(view, params)
    }

    private fun showPageInternal(spec: OverlaySpec): BuiltPage? {
        removePage()
        removeStrip()
        removePill()
        removeBall()
        val built = buildPage(spec)
        val params = buildPageParams()
        try {
            windowManager.addView(built.root, params)
        } catch (error: RuntimeException) {
            return null
        }
        pageView = built.root
        pageParams = params
        return built
    }

    private fun buildPageParams(): WindowManager.LayoutParams {
        // The explicit bounds are in display coordinates; otherwise a large overlay is re-anchored.
        val params =
            WindowManager.LayoutParams(
                WindowManager.LayoutParams.MATCH_PARENT,
                WindowManager.LayoutParams.MATCH_PARENT,
                WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                    WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
                    WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
                PixelFormat.TRANSLUCENT,
            ).apply { gravity = Gravity.TOP or Gravity.START }
        val top = statusBarHeight(service)
        val bottom = bottomInset()
        val full = fullScreenSize()
        params.width = full[0]
        params.y = top
        params.height = (full[1] - top - bottom).coerceAtLeast(service.dp(320))
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            // The frame already leaves room for the bars; fitting it again shifts it down.
            params.fitInsetsTypes = 0
            params.fitInsetsSides = 0
        }
        return params
    }

    // Before API 30 the WindowMetrics API is unavailable; the real display size includes system bars.
    @Suppress("DEPRECATION")
    private fun fullScreenSize(): IntArray {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val bounds = windowManager.maximumWindowMetrics.bounds
            return intArrayOf(bounds.width(), bounds.height())
        }
        val display = windowManager.defaultDisplay
        val metrics = DisplayMetrics()
        display.getRealMetrics(metrics)
        return intArrayOf(metrics.widthPixels, metrics.heightPixels)
    }

    private fun bottomInset(): Int =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            windowManager.currentWindowMetrics.windowInsets
                .getInsets(WindowInsets.Type.navigationBars())
                .bottom
        } else {
            navigationBarHeight(service)
        }

    fun setPageTouchable(touchable: Boolean) {
        val view = pageView ?: return
        val params = pageParams ?: return
        val flag = WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
        params.flags = if (touchable) params.flags and flag.inv() else params.flags or flag
        try {
            windowManager.updateViewLayout(view, params)
        } catch (error: RuntimeException) {
            // The page can disappear while an automation step is finishing.
        }
    }

    private fun addBall() {
        if (ballView != null) return
        val size = service.dp(64)
        val view =
            TextView(service).apply {
                text = "帮我"
                setTextSize(TypedValue.COMPLEX_UNIT_SP, UiTokens.BODY_SP)
                setTextColor(Palette.WHITE)
                typeface = Typeface.create("sans-serif", Typeface.BOLD)
                gravity = Gravity.CENTER
                background = service.roundedDrawable(Palette.PRIMARY, 32)
                contentDescription = "帮我"
                elevation = service.dp(6).toFloat()
                isClickable = true
                isFocusable = true
            }
        val full = fullScreenSize()
        val savedX = prefs.getInt(Prefs.KEY_BALL_X, -1)
        val savedY = prefs.getInt(Prefs.KEY_BALL_Y, -1)
        val params =
            WindowManager.LayoutParams(
                size,
                size,
                WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                    WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
                PixelFormat.TRANSLUCENT,
            )
        params.gravity = Gravity.TOP or Gravity.START
        params.x =
            (if (savedX >= 0) savedX else full[0] - size - service.dp(8))
                .coerceIn(0, (full[0] - size).coerceAtLeast(0))
        params.y =
            (if (savedY >= 0) savedY else service.dp(180))
                .let { clampBallY(it, size, full[1]) }
        view.setOnClickListener { onBallTapped() }
        view.setOnTouchListener(BallTouch(view, params))
        try {
            windowManager.addView(view, params)
        } catch (error: RuntimeException) {
            return
        }
        ballView = view
        ballParams = params
    }

    private fun addStrip() {
        if (stripView != null) return
        val frame = FrameLayout(service).apply { setPadding(service.dp(12), 0, service.dp(12), 0) }
        val row =
            LinearLayout(service).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(service.dp(16), service.dp(8), service.dp(16), service.dp(8))
                background = service.roundedDrawable(Palette.CARD, 16, Palette.BORDER, 1)
                elevation = service.dp(6).toFloat()
            }
        val message =
            service.textView("这个页面我还不认识", 22f, Palette.FG).apply {
                layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
                maxLines = 2
                ellipsize = TextUtils.TruncateAt.END
            }
        val familyButton =
            buildButton(
                label = "叫家人",
                detail = null,
                icon = null,
                style = ActionStyle.Primary,
                horizontal = true,
                textSizeSp = 22f,
                iconSizeDp = 22,
                paddingHorizontalDp = 16,
                paddingVerticalDp = 6,
                onClick = onFamily,
            )
        row.addView(message)
        row.addView(
            familyButton,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { marginStart = service.dp(UiTokens.GAP_DP) },
        )
        frame.addView(
            row,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        val params =
            WindowManager.LayoutParams(
                WindowManager.LayoutParams.MATCH_PARENT,
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                    WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
                PixelFormat.TRANSLUCENT,
            )
        params.gravity = Gravity.TOP or Gravity.START
        params.y = statusBarHeight(service) + service.dp(8)
        try {
            windowManager.addView(frame, params)
        } catch (error: RuntimeException) {
            return
        }
        stripView = frame
    }

    private fun addPill() {
        if (pillView != null) return
        val view =
            buildButton(
                label = "叫家人",
                detail = null,
                icon = null,
                style = ActionStyle.Primary,
                horizontal = true,
                textSizeSp = 22f,
                iconSizeDp = 22,
                paddingHorizontalDp = 24,
                paddingVerticalDp = 8,
                onClick = onFamily,
            )
        val params =
            WindowManager.LayoutParams(
                WindowManager.LayoutParams.WRAP_CONTENT,
                service.dp(64),
                WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                    WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
                PixelFormat.TRANSLUCENT,
            )
        params.gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
        params.y = bottomInset() + service.dp(24)
        try {
            windowManager.addView(view, params)
        } catch (error: RuntimeException) {
            return
        }
        pillView = view
    }

    private fun removeBall() {
        removeWindow(ballView)
        ballView = null
        ballParams = null
    }

    private fun removeStrip() {
        removeWindow(stripView)
        stripView = null
    }

    private fun removePill() {
        removeWindow(pillView)
        pillView = null
    }

    private fun removePage() {
        removeWindow(pageView)
        pageView = null
        pageParams = null
        runningMessage = null
        runningProgress = null
    }

    private fun removeWindow(view: View?) {
        if (view == null) return
        try {
            windowManager.removeViewImmediate(view)
        } catch (error: RuntimeException) {
            // The window may already be gone; there is nothing else to clean up.
        }
    }

    private fun buildPage(spec: OverlaySpec): BuiltPage {
        val root =
            LinearLayout(service).apply {
                orientation = LinearLayout.VERTICAL
                setBackgroundColor(Palette.BG)
                val padding = service.dp(UiTokens.PAGE_PADDING_DP)
                setPadding(padding, padding, padding, padding)
            }
        val centered = spec.actions.isEmpty() && spec.metrics.isEmpty()
        val headerGreeting = if (centered) null else spec.greeting
        val hasHeaderRow = headerGreeting != null || spec.showOriginal
        if (hasHeaderRow) {
            root.addView(
                buildHeaderRow(
                    greeting = headerGreeting,
                    showOriginal = spec.showOriginal,
                    onOriginal = spec.onOriginal,
                ),
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ),
            )
        }
        if (!centered) {
            root.addView(
                buildTitleBlock(spec.title, spec.subtitle, centered = false),
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply {
                    if (hasHeaderRow) topMargin = service.dp(8)
                },
            )
        }

        val scroll = ScrollView(service)
        scroll.isFillViewport = true
        val content =
            LinearLayout(service).apply {
                orientation = LinearLayout.VERTICAL
                if (centered) gravity = Gravity.CENTER
            }
        var messageView: TextView? = null
        var progressView: ProgressBar? = null
        if (centered) {
            val card = buildCenteredCard(spec)
            content.addView(
                card.card,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ),
            )
            messageView = card.message
            progressView = card.progress
        } else {
            addMetrics(content, spec.metrics)
            if (spec.message != null) {
                val message = buildMessage(spec.message, centered = false)
                content.addView(
                    message,
                    LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.MATCH_PARENT,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                    ).apply { topMargin = service.dp(16) },
                )
                messageView = message
            }
            addActions(content, spec.actions, spec.layout)
            addContentButtons(content, spec.contentButtons)
        }
        scroll.addView(
            content,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        root.addView(
            scroll,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )
        if (spec.bottomButtons.isNotEmpty()) {
            root.addView(
                buildBottomBar(spec.bottomButtons),
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = service.dp(UiTokens.GAP_DP) },
            )
        }
        return BuiltPage(root, messageView, progressView)
    }

    private fun buildHeaderRow(
        greeting: String?,
        showOriginal: Boolean,
        onOriginal: () -> Unit,
    ): LinearLayout {
        val row =
            LinearLayout(service).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
        if (greeting != null) {
            row.addView(
                service.textView(greeting, UiTokens.BODY_SP, Palette.MUTED).apply {
                    gravity = Gravity.CENTER_VERTICAL
                },
                LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
            )
        } else if (showOriginal) {
            row.addView(
                View(service),
                LinearLayout.LayoutParams(0, 1, 1f),
            )
        }
        if (showOriginal) {
            row.addView(
                buildOriginalButton(onOriginal),
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { marginStart = service.dp(UiTokens.GAP_DP) },
            )
        }
        return row
    }

    private fun buildOriginalButton(onOriginal: () -> Unit): LinearLayout {
        val root =
            LinearLayout(service).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER
                setPadding(service.dp(8), 0, service.dp(8), 0)
                minimumHeight = service.dp(UiTokens.TOUCH_DP)
                background =
                    service.buttonDrawable(
                        0x00000000,
                        Palette.NORMAL_PRESSED,
                        UiTokens.BUTTON_RADIUS_DP,
                    )
                isClickable = true
                isFocusable = true
                contentDescription = "看原页面"
                applyButtonRole()
                setOnClickListener {
                    performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                    onOriginal()
                }
            }
        root.addView(
            service.iconView("back", Palette.MUTED, 22),
            LinearLayout.LayoutParams(
                service.dp(22),
                service.dp(22),
            ).apply { marginEnd = service.dp(8) },
        )
        root.addView(
            service.textView("看原页面", UiTokens.BODY_SP, Palette.MUTED).apply {
                gravity = Gravity.CENTER
            },
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        return root
    }

    private fun buildTitleBlock(
        title: String,
        subtitle: String?,
        centered: Boolean,
    ): LinearLayout {
        val block =
            LinearLayout(service).apply {
                orientation = LinearLayout.VERTICAL
                if (centered) gravity = Gravity.CENTER_HORIZONTAL
            }
        block.addView(
            service.textView(title, UiTokens.PAGE_TITLE_SP, Palette.FG, bold = true).apply {
                if (centered) gravity = Gravity.CENTER
            },
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        if (subtitle != null) {
            block.addView(
                service.textView(subtitle, UiTokens.BODY_SP, Palette.MUTED).apply {
                    if (centered) gravity = Gravity.CENTER
                    setLineSpacing(0f, 1.15f)
                },
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = service.dp(8) },
            )
        }
        return block
    }

    private fun buildMessage(text: String, centered: Boolean): TextView =
        service.textView(text, UiTokens.BODY_SP, Palette.FG).apply {
            if (centered) gravity = Gravity.CENTER
            setLineSpacing(0f, 1.15f)
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }

    private fun buildCenteredCard(spec: OverlaySpec): CenteredCard {
        val card =
            LinearLayout(service).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                setPadding(
                    service.dp(UiTokens.CARD_PADDING_DP),
                    service.dp(UiTokens.CARD_PADDING_DP),
                    service.dp(UiTokens.CARD_PADDING_DP),
                    service.dp(UiTokens.CARD_PADDING_DP),
                )
                background =
                    service.roundedDrawable(
                        Palette.CARD,
                        UiTokens.CARD_RADIUS_DP,
                        Palette.BORDER,
                        1,
                    )
            }
        if (spec.statusIcon != null) {
            card.addView(
                service.iconView(spec.statusIcon, spec.statusColor, 48),
                LinearLayout.LayoutParams(
                    service.dp(48),
                    service.dp(48),
                ).apply { bottomMargin = service.dp(UiTokens.GAP_DP) },
            )
        }
        card.addView(
            buildTitleBlock(spec.title, spec.subtitle, centered = true),
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        var messageView: TextView? = null
        var progressView: ProgressBar? = null
        if (spec.progress != null) {
            val bar =
                ProgressBar(service, null, android.R.attr.progressBarStyleHorizontal).apply {
                    isIndeterminate = false
                    max = 1000
                    progress = (spec.progress.coerceIn(0f, 1f) * 1000).toInt()
                    progressTintList = ColorStateList.valueOf(Palette.PRIMARY)
                    progressBackgroundTintList = ColorStateList.valueOf(Palette.BORDER)
                    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
                }
            card.addView(
                bar,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    service.dp(16),
                ).apply { topMargin = service.dp(16) },
            )
            progressView = bar
        }
        if (spec.message != null) {
            val message = buildMessage(spec.message, centered = true)
            card.addView(
                message,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = service.dp(16) },
            )
            messageView = message
        }
        addContentButtons(card, spec.contentButtons)
        return CenteredCard(card, messageView, progressView)
    }

    private fun buildBottomBar(buttons: List<OverlayButton>): LinearLayout {
        val bar =
            LinearLayout(service).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER
            }
        for (button in buttons) {
            val view =
                buildButton(
                    label = button.label,
                    detail = null,
                    icon = button.icon,
                    style = button.style,
                    horizontal = true,
                    textSizeSp = UiTokens.BODY_SP,
                    iconSizeDp = 24,
                    paddingHorizontalDp = 8,
                    paddingVerticalDp = 6,
                    onClick = button.onClick,
                )
            view.minimumHeight = service.dp(UiTokens.PRIMARY_TOUCH_DP)
            bar.addView(
                view,
                LinearLayout.LayoutParams(
                    0,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    1f,
                ).apply {
                    setMargins(
                        service.dp(6),
                        service.dp(6),
                        service.dp(6),
                        0,
                    )
                },
            )
        }
        return bar
    }

    private fun addMetrics(container: LinearLayout, metrics: List<RenderMetric>) {
        if (metrics.isEmpty()) return
        // Three 22sp labels and values do not fit three columns on a 360dp phone.
        val widthDp =
            service.resources.displayMetrics.widthPixels / service.resources.displayMetrics.density
        val perRow =
            when {
                metrics.size <= 1 -> 1
                metrics.size == 2 -> 2
                metrics.size == 3 && widthDp >= 600f -> 3
                else -> 2
            }
        var index = 0
        while (index < metrics.size) {
            val row =
                LinearLayout(service).apply {
                    orientation = LinearLayout.HORIZONTAL
                }
            val end = minOf(index + perRow, metrics.size)
            val count = end - index
            for (position in index until end) {
                row.addView(
                    buildMetric(metrics[position]),
                    LinearLayout.LayoutParams(
                        0,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                        // An odd final card takes the full row instead of leaving a hole.
                        if (count == 1 && perRow > 1) 2f else 1f,
                    ).apply {
                        setMargins(service.dp(6), service.dp(6), service.dp(6), service.dp(6))
                    },
                )
            }
            container.addView(
                row,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ),
            )
            index = end
        }
    }

    private fun buildMetric(metric: RenderMetric): LinearLayout {
        val card =
            LinearLayout(service).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(service.dp(8), service.dp(12), service.dp(8), service.dp(12))
                background =
                    service.roundedDrawable(
                        Palette.CARD,
                        UiTokens.CARD_RADIUS_DP,
                        Palette.BORDER,
                        1,
                    )
                isFocusable = true
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
                contentDescription =
                    listOf(metric.label, metric.value, metric.unit)
                        .filter { it.isNotEmpty() }
                        .joinToString(" ")
            }
        val label =
            service.textView(metric.label, UiTokens.BODY_SP, Palette.MUTED).apply {
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
        card.addView(
            label,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        val valueColor =
            when (metric.tone) {
                Tone.Normal -> Palette.FG
                Tone.Ok -> Palette.SUCCESS
                Tone.Warn -> Palette.WARN
                Tone.Danger -> Palette.DANGER
            }
        val text = metric.value + if (metric.unit.isNotEmpty()) " ${metric.unit}" else ""
        val spanned = SpannableString(text)
        val valueEnd = metric.value.length
        spanned.setSpan(
            RelativeSizeSpan(1.55f),
            0,
            valueEnd,
            Spanned.SPAN_EXCLUSIVE_EXCLUSIVE,
        )
        spanned.setSpan(StyleSpan(Typeface.BOLD), 0, valueEnd, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        spanned.setSpan(
            ForegroundColorSpan(valueColor),
            0,
            valueEnd,
            Spanned.SPAN_EXCLUSIVE_EXCLUSIVE,
        )
        if (metric.unit.isNotEmpty()) {
            spanned.setSpan(
                ForegroundColorSpan(Palette.MUTED),
                valueEnd,
                text.length,
                Spanned.SPAN_EXCLUSIVE_EXCLUSIVE,
            )
        }
        val value =
            TextView(service).apply {
                setTextSize(TypedValue.COMPLEX_UNIT_SP, UiTokens.BODY_SP)
                setTextColor(Palette.FG)
                typeface = Typeface.create("sans-serif", Typeface.NORMAL)
                this.text = spanned
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
        card.addView(
            value,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = service.dp(4) },
        )
        val progress = metric.progress?.takeIf { it.total > 0.0 }
        if (progress != null) {
            val ratio = (progress.current / progress.total).coerceIn(0.0, 1.0)
            val bar =
                ProgressBar(service, null, android.R.attr.progressBarStyleHorizontal).apply {
                    isIndeterminate = false
                    max = 1000
                    this.progress = (ratio * 1000).toInt()
                    progressTintList = ColorStateList.valueOf(toneColor(metric.tone))
                    progressBackgroundTintList = ColorStateList.valueOf(Palette.BORDER)
                    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
                }
            card.addView(
                bar,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    service.dp(16),
                ).apply { topMargin = service.dp(8) },
            )
        } else {
            // Keep cards in the same row aligned whether or not they carry a bar.
            card.addView(
                View(service),
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    service.dp(16),
                ).apply { topMargin = service.dp(8) },
            )
        }
        return card
    }

    private fun addActions(
        container: LinearLayout,
        actions: List<OverlayAction>,
        layout: Layout,
    ) {
        if (actions.isEmpty()) return
        if (layout == Layout.Grid) {
            var index = 0
            while (index < actions.size) {
                val row =
                    LinearLayout(service).apply {
                        orientation = LinearLayout.HORIZONTAL
                    }
                var placed = 0
                while (placed < 3) {
                    val action = actions.getOrNull(index + placed)
                    if (action == null) {
                        row.addView(
                            View(service),
                            LinearLayout.LayoutParams(0, 1, 1f),
                        )
                    } else {
                        val view =
                            buildButton(
                                label = action.label,
                                detail = action.detail,
                                icon = action.icon,
                                style = action.style,
                                horizontal = false,
                                textSizeSp = UiTokens.BODY_SP,
                                iconSizeDp = 24,
                                paddingHorizontalDp = 4,
                                paddingVerticalDp = 6,
                                onClick = action.onClick,
                            )
                        view.minimumHeight = service.dp(96)
                        row.addView(
                            view,
                            LinearLayout.LayoutParams(
                                0,
                                LinearLayout.LayoutParams.WRAP_CONTENT,
                                1f,
                            ).apply {
                                setMargins(
                                    service.dp(6),
                                    service.dp(6),
                                    service.dp(6),
                                    service.dp(6),
                                )
                            },
                        )
                    }
                    placed += 1
                }
                container.addView(
                    row,
                    LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.MATCH_PARENT,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                    ).apply { topMargin = service.dp(6) },
                )
                index += 3
            }
        } else {
            for (action in actions) {
                val view =
                    buildButton(
                        label = action.label,
                        detail = action.detail,
                        icon = action.icon,
                        style = action.style,
                        horizontal = true,
                        textSizeSp = UiTokens.ACTION_LABEL_SP,
                        iconSizeDp = 28,
                        paddingHorizontalDp = 18,
                        paddingVerticalDp = 10,
                        onClick = action.onClick,
                    )
                view.minimumHeight = service.dp(if (action.detail != null) 96 else 84)
                container.addView(
                    view,
                    LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.MATCH_PARENT,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                    ).apply { topMargin = service.dp(UiTokens.GAP_DP) },
                )
            }
        }
    }

    private fun addContentButtons(container: LinearLayout, buttons: List<OverlayButton>) {
        if (buttons.isEmpty()) return
        if (buttons.size == 1) {
            val button = buttons[0]
            val view =
                buildButton(
                    label = button.label,
                    detail = null,
                    icon = button.icon,
                    style = button.style,
                    horizontal = true,
                    textSizeSp = UiTokens.ACTION_LABEL_SP,
                    iconSizeDp = 26,
                    paddingHorizontalDp = 16,
                    paddingVerticalDp = 10,
                    onClick = button.onClick,
                )
            view.minimumHeight = service.dp(84)
            container.addView(
                view,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = service.dp(16) },
            )
            return
        }
        val row =
            LinearLayout(service).apply {
                orientation = LinearLayout.HORIZONTAL
            }
        for (button in buttons) {
            val view =
                buildButton(
                    label = button.label,
                    detail = null,
                    icon = button.icon,
                    style = button.style,
                    horizontal = true,
                    textSizeSp = UiTokens.ACTION_LABEL_SP,
                    iconSizeDp = 26,
                    paddingHorizontalDp = 8,
                    paddingVerticalDp = 10,
                    onClick = button.onClick,
                )
            view.minimumHeight = service.dp(84)
            row.addView(
                view,
                LinearLayout.LayoutParams(
                    0,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    1f,
                ).apply {
                    setMargins(service.dp(6), service.dp(6), service.dp(6), service.dp(6))
                },
            )
        }
        container.addView(
            row,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = service.dp(UiTokens.GAP_DP) },
        )
    }

    private fun buildButton(
        label: String,
        detail: String?,
        icon: String?,
        style: ActionStyle,
        horizontal: Boolean,
        textSizeSp: Float,
        iconSizeDp: Int,
        paddingHorizontalDp: Int,
        paddingVerticalDp: Int,
        onClick: () -> Unit,
    ): LinearLayout {
        val (fill, pressed, textColor) =
            when (style) {
                ActionStyle.Primary -> Triple(Palette.PRIMARY, Palette.PRIMARY_PRESSED, Palette.WHITE)
                ActionStyle.Danger -> Triple(Palette.DANGER, Palette.DANGER_PRESSED, Palette.WHITE)
                ActionStyle.Normal ->
                    Triple(Palette.CARD, Palette.NORMAL_PRESSED, Palette.FG)
            }
        val detailColor = if (style == ActionStyle.Normal) Palette.MUTED else 0xE6FFFFFF.toInt()
        val root =
            LinearLayout(service).apply {
                orientation = if (horizontal) LinearLayout.HORIZONTAL else LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                setPadding(
                    service.dp(paddingHorizontalDp),
                    service.dp(paddingVerticalDp),
                    service.dp(paddingHorizontalDp),
                    service.dp(paddingVerticalDp),
                )
                background =
                    if (style == ActionStyle.Normal) {
                        service.buttonDrawable(
                            fill,
                            pressed,
                            UiTokens.BUTTON_RADIUS_DP,
                            Palette.BORDER,
                            1,
                        )
                    } else {
                        service.buttonDrawable(fill, pressed, UiTokens.BUTTON_RADIUS_DP)
                    }
                isClickable = true
                isFocusable = true
                minimumHeight = service.dp(UiTokens.TOUCH_DP)
                contentDescription = if (detail != null) "$label $detail" else label
                applyButtonRole()
                setOnClickListener {
                    performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                    onClick()
                }
            }
        if (icon != null) {
            val iconView = service.iconView(icon, textColor, iconSizeDp)
            root.addView(
                iconView,
                LinearLayout.LayoutParams(
                    service.dp(iconSizeDp),
                    service.dp(iconSizeDp),
                ).apply {
                    if (horizontal) {
                        marginEnd = service.dp(10)
                    } else {
                        bottomMargin = service.dp(4)
                    }
                },
            )
        }
        val labelView =
            service.textView(label, textSizeSp, textColor, bold = true).apply {
                gravity = Gravity.CENTER
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
        if (detail == null) {
            root.addView(
                labelView,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ),
            )
        } else {
            val inner =
                LinearLayout(service).apply {
                    orientation = LinearLayout.VERTICAL
                    gravity = Gravity.CENTER
                }
            inner.addView(
                labelView,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ),
            )
            val detailView =
                service.textView(detail, UiTokens.BODY_SP, detailColor).apply {
                    gravity = Gravity.CENTER
                    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
                }
            inner.addView(
                detailView,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ),
            )
            root.addView(
                inner,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ),
            )
        }
        return root
    }

    private fun toneColor(tone: Tone): Int =
        when (tone) {
            Tone.Normal -> Palette.PRIMARY
            Tone.Ok -> Palette.SUCCESS
            Tone.Warn -> Palette.WARN
            Tone.Danger -> Palette.DANGER
        }

    private data class BuiltPage(
        val root: View,
        val message: TextView?,
        val progress: ProgressBar?,
    )

    private data class CenteredCard(
        val card: LinearLayout,
        val message: TextView?,
        val progress: ProgressBar?,
    )

    private inner class BallTouch(
        private val view: View,
        private val params: WindowManager.LayoutParams,
    ) : View.OnTouchListener {
        private val slop = ViewConfiguration.get(service).scaledTouchSlop
        private var downX = 0f
        private var downY = 0f
        private var startX = 0
        private var startY = 0
        private var moved = false

        override fun onTouch(target: View, event: MotionEvent): Boolean {
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downX = event.rawX
                    downY = event.rawY
                    startX = params.x
                    startY = params.y
                    moved = false
                    return true
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = event.rawX - downX
                    val dy = event.rawY - downY
                    if (!moved && hypot(dx, dy) > slop) moved = true
                    if (moved) {
                        params.x = startX + dx.toInt()
                        params.y = startY + dy.toInt()
                        clamp()
                        windowManager.updateViewLayout(view, params)
                    }
                    return true
                }
                MotionEvent.ACTION_UP -> {
                    if (moved) {
                        val width = service.resources.displayMetrics.widthPixels
                        params.x =
                            if (params.x + view.width / 2 < width / 2) {
                                0
                            } else {
                                width - view.width
                            }
                        clamp()
                        windowManager.updateViewLayout(view, params)
                        prefs
                            .edit()
                            .putInt(Prefs.KEY_BALL_X, params.x)
                            .putInt(Prefs.KEY_BALL_Y, params.y)
                            .apply()
                    } else {
                        view.performClick()
                    }
                    return true
                }
                MotionEvent.ACTION_CANCEL -> {
                    moved = false
                    return true
                }
            }
            return false
        }

        private fun clamp() {
            val full = fullScreenSize()
            params.x = params.x.coerceIn(0, (full[0] - view.width).coerceAtLeast(0))
            params.y = clampBallY(params.y, view.height, full[1])
        }
    }

    private fun clampBallY(y: Int, ballHeight: Int, screenHeight: Int): Int {
        val top = statusBarHeight(service)
        val bottom = bottomInset()
        val maxY = (screenHeight - bottom - ballHeight).coerceAtLeast(top)
        return y.coerceIn(top, maxY)
    }
}
