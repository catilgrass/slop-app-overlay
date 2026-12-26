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

internal data class OverlayStrip(
    val message: String,
    val actionLabel: String? = null,
    val actionIcon: String? = null,
    val onAction: (() -> Unit)? = null,
)

/** Owns the floating controls and the floating panel that a person opens explicitly. */
internal class OverlayController(
    private val service: AccessibilityService,
    private val onBallTapped: () -> Unit,
    private val onFamily: () -> Unit,
    private val onBack: () -> Unit,
    private val onHome: () -> Unit,
) {
    private val windowManager = service.getSystemService(Context.WINDOW_SERVICE) as WindowManager
    private val prefs = Prefs.shared(service)

    private var ballView: View? = null
    private var ballParams: WindowManager.LayoutParams? = null
    private var stripView: View? = null
    private var stripMessage: String? = null
    private var stripActionLabel: String? = null
    private var pillView: View? = null
    private var pageView: View? = null
    private var pageParams: WindowManager.LayoutParams? = null
    private var runningMessage: TextView? = null
    private var runningProgress: ProgressBar? = null

    fun isPageVisible(): Boolean = pageView != null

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

    fun showStatusAndBall(strip: OverlayStrip) {
        removePage()
        removePill()
        runningMessage = null
        runningProgress = null
        addBall()
        if (stripView != null && stripMessage == strip.message && stripActionLabel == strip.actionLabel) {
            return
        }
        removeStrip()
        addStrip(strip)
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
        val hadPage = pageView != null
        removePage()
        removeStrip()
        removePill()
        removeBall()
        val geometry = pageGeometry()
        val built = buildPage(spec, geometry)
        val params = buildPageParams(geometry, built.panelHeight)
        if (!hadPage) {
            built.root.alpha = 0f
            built.root.translationY = service.dp(20).toFloat()
        }
        try {
            windowManager.addView(built.root, params)
        } catch (error: RuntimeException) {
            return null
        }
        pageView = built.root
        pageParams = params
        if (!hadPage) {
            built.root.animate()
                .alpha(1f)
                .translationY(0f)
                .setDuration(220L)
                .start()
        }
        return built
    }

    private data class PageGeometry(
        val windowWidth: Int,
        val panelWidth: Int,
        val maxPanelHeight: Int,
        val shadow: Int,
    )

    private fun pageGeometry(): PageGeometry {
        val full = fullScreenSize()
        val top = statusBarHeight(service)
        val bottom = bottomInset()
        val available = (full[1] - top - bottom).coerceAtLeast(service.dp(320))
        val shadow = service.dp(UiTokens.PANEL_SHADOW_DP)
        val side = service.dp(UiTokens.PANEL_SIDE_MARGIN_DP)
        val windowWidth = (full[0] - side * 2).coerceAtLeast(service.dp(240))
        val panelWidth = (windowWidth - shadow * 2).coerceAtLeast(service.dp(200))
        val maxPanelHeight =
            (available * UiTokens.PANEL_MAX_HEIGHT_FRACTION).toInt()
                .coerceAtLeast(service.dp(240))
                .coerceAtMost((available - service.dp(48)).coerceAtLeast(service.dp(200)))
        return PageGeometry(windowWidth, panelWidth, maxPanelHeight, shadow)
    }

    private fun buildPageParams(geometry: PageGeometry, panelHeight: Int): WindowManager.LayoutParams {
        // The panel is deliberately smaller than the display so the original app stays visible.
        val params =
            WindowManager.LayoutParams(
                geometry.windowWidth,
                panelHeight + geometry.shadow * 2,
                WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                    WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
                    WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
                PixelFormat.TRANSLUCENT,
            ).apply { gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL }
        params.y = bottomInset() + service.dp(UiTokens.PANEL_BOTTOM_MARGIN_DP)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            // The explicit bottom offset already excludes the navigation bar.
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
                background =
                    service.buttonGradient(
                        Palette.PRIMARY_GRADIENT_START,
                        Palette.PRIMARY_GRADIENT_END,
                        Palette.PRIMARY_PRESSED_START,
                        Palette.PRIMARY_PRESSED_END,
                        32,
                    )
                foreground = service.rippleForeground(32, Palette.RIPPLE_LIGHT)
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

    private fun addStrip(strip: OverlayStrip) {
        if (stripView != null) return
        val frame = FrameLayout(service).apply { setPadding(service.dp(12), 0, service.dp(12), 0) }
        val row =
            LinearLayout(service).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(service.dp(16), service.dp(8), service.dp(16), service.dp(8))
                background = service.roundedDrawable(Palette.CARD, 16, Palette.BORDER, 1)
                elevation = service.dp(6).toFloat()
                minimumHeight = service.dp(UiTokens.TOUCH_DP)
            }
        val message =
            service.textView(strip.message, UiTokens.BODY_SP, Palette.FG).apply {
                maxLines = 2
                ellipsize = TextUtils.TruncateAt.END
                accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
                gravity = Gravity.CENTER_VERTICAL
            }
        val action = strip.actionLabel
        val onAction = strip.onAction
        val hasAction = action != null && onAction != null
        if (action != null && onAction != null) {
            message.layoutParams =
                LinearLayout.LayoutParams(
                    0,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    1f,
                )
            row.addView(message)
            row.addView(
                buildButton(
                    label = action,
                    detail = null,
                    icon = strip.actionIcon,
                    style = ActionStyle.Primary,
                    horizontal = true,
                    textSizeSp = UiTokens.BODY_SP,
                    iconSizeDp = 22,
                    paddingHorizontalDp = 16,
                    paddingVerticalDp = 6,
                    onClick = onAction,
                ),
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { marginStart = service.dp(UiTokens.GAP_DP) },
            )
        } else {
            message.gravity = Gravity.CENTER
            message.maxWidth =
                (
                    service.resources.displayMetrics.widthPixels -
                        service.dp(2 * (UiTokens.GAP_DP + 12 + 16))
                ).coerceAtLeast(service.dp(160))
            message.layoutParams =
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                )
            row.addView(message)
        }
        frame.addView(
            row,
            FrameLayout.LayoutParams(
                if (hasAction) {
                    FrameLayout.LayoutParams.MATCH_PARENT
                } else {
                    FrameLayout.LayoutParams.WRAP_CONTENT
                },
                FrameLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        val params =
            WindowManager.LayoutParams(
                if (hasAction) {
                    WindowManager.LayoutParams.MATCH_PARENT
                } else {
                    WindowManager.LayoutParams.WRAP_CONTENT
                },
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                    WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
                PixelFormat.TRANSLUCENT,
            )
        params.gravity =
            if (hasAction) {
                Gravity.TOP or Gravity.START
            } else {
                Gravity.TOP or Gravity.CENTER_HORIZONTAL
            }
        params.y = statusBarHeight(service) + service.dp(8)
        try {
            windowManager.addView(frame, params)
        } catch (error: RuntimeException) {
            return
        }
        stripView = frame
        stripMessage = strip.message
        stripActionLabel = strip.actionLabel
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
        stripMessage = null
        stripActionLabel = null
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

    private fun buildPage(spec: OverlaySpec, geometry: PageGeometry): BuiltPage {
        val panel =
            LinearLayout(service).apply {
                orientation = LinearLayout.VERTICAL
                background =
                    service.roundedDrawable(
                        Palette.BG,
                        UiTokens.PANEL_RADIUS_DP,
                        Palette.BORDER,
                        1,
                    )
                val padding = service.dp(UiTokens.PAGE_PADDING_DP)
                setPadding(padding, padding, padding, padding)
                elevation = service.dp(10).toFloat()
                clipToOutline = true
            }
        val centered = spec.actions.isEmpty() && spec.metrics.isEmpty()
        panel.addView(
            buildHeaderRow(),
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        if (!centered) {
            panel.addView(
                buildTitleBlock(
                    spec.title,
                    spec.subtitle,
                    centered = false,
                    greeting = spec.greeting,
                ),
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply {
                    topMargin = service.dp(8)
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
        val scrollLayout =
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            )
        panel.addView(scroll, scrollLayout)
        if (spec.bottomButtons.isNotEmpty()) {
            panel.addView(
                buildBottomBar(spec.bottomButtons),
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = service.dp(UiTokens.GAP_DP) },
            )
        }
        panel.measure(
            View.MeasureSpec.makeMeasureSpec(geometry.panelWidth, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED),
        )
        val panelHeight = panel.measuredHeight.coerceAtMost(geometry.maxPanelHeight)
        scrollLayout.height = 0
        scrollLayout.weight = 1f
        scroll.layoutParams = scrollLayout
        val wrapper =
            FrameLayout(service).apply {
                val shadow = geometry.shadow
                setPadding(shadow, shadow, shadow, shadow)
                clipChildren = false
                clipToPadding = false
            }
        wrapper.addView(
            panel,
            FrameLayout.LayoutParams(geometry.panelWidth, panelHeight),
        )
        return BuiltPage(wrapper, messageView, progressView, panelHeight)
    }

    private fun buildHeaderRow(): LinearLayout {
        val row =
            LinearLayout(service).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
        row.addView(
            buildButton(
                label = "返回",
                detail = null,
                icon = "back",
                style = ActionStyle.Normal,
                horizontal = true,
                textSizeSp = UiTokens.BODY_SP,
                iconSizeDp = 22,
                paddingHorizontalDp = 8,
                paddingVerticalDp = 4,
                onClick = onBack,
            ),
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        row.addView(
            View(service),
            LinearLayout.LayoutParams(0, 1, 1f),
        )
        row.addView(
            buildButton(
                label = "主页",
                detail = null,
                icon = "home",
                style = ActionStyle.Normal,
                horizontal = true,
                textSizeSp = UiTokens.BODY_SP,
                iconSizeDp = 22,
                paddingHorizontalDp = 8,
                paddingVerticalDp = 4,
                onClick = onHome,
            ),
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { marginStart = service.dp(8) },
        )
        return row
    }

    private fun buildTitleBlock(
        title: String,
        subtitle: String?,
        centered: Boolean,
        greeting: String? = null,
    ): LinearLayout {
        val block =
            LinearLayout(service).apply {
                orientation = LinearLayout.VERTICAL
                if (centered) gravity = Gravity.CENTER_HORIZONTAL
            }
        if (greeting != null) {
            block.addView(
                service.textView(greeting, UiTokens.BODY_SP, Palette.MUTED).apply {
                    if (centered) gravity = Gravity.CENTER
                },
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { bottomMargin = service.dp(4) },
            )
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
        val normalStart: Int
        val normalEnd: Int
        val pressedStart: Int
        val pressedEnd: Int
        val textColor: Int
        val rippleColor: Int
        val strokeColor: Int?
        when (style) {
            ActionStyle.Primary -> {
                normalStart = Palette.PRIMARY_GRADIENT_START
                normalEnd = Palette.PRIMARY_GRADIENT_END
                pressedStart = Palette.PRIMARY_PRESSED_START
                pressedEnd = Palette.PRIMARY_PRESSED_END
                textColor = Palette.WHITE
                rippleColor = Palette.RIPPLE_LIGHT
                strokeColor = null
            }
            ActionStyle.Danger -> {
                normalStart = Palette.DANGER_GRADIENT_START
                normalEnd = Palette.DANGER_GRADIENT_END
                pressedStart = Palette.DANGER_PRESSED_START
                pressedEnd = Palette.DANGER_PRESSED_END
                textColor = Palette.WHITE
                rippleColor = Palette.RIPPLE_LIGHT
                strokeColor = null
            }
            ActionStyle.Normal -> {
                normalStart = Palette.NORMAL_GRADIENT_START
                normalEnd = Palette.NORMAL_GRADIENT_END
                pressedStart = Palette.NORMAL_PRESSED_START
                pressedEnd = Palette.NORMAL_PRESSED_END
                textColor = Palette.FG
                rippleColor = Palette.RIPPLE_DARK
                strokeColor = Palette.BORDER
            }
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
                    service.buttonGradient(
                        normalStart,
                        normalEnd,
                        pressedStart,
                        pressedEnd,
                        UiTokens.BUTTON_RADIUS_DP,
                        strokeColor,
                        if (strokeColor != null) 1 else 0,
                    )
                foreground =
                    service.rippleForeground(
                        UiTokens.BUTTON_RADIUS_DP,
                        rippleColor,
                    )
                isClickable = true
                isFocusable = true
                minimumHeight = service.dp(UiTokens.TOUCH_DP)
                contentDescription = if (detail != null) "$label $detail" else label
                applyButtonRole()
                installPressFeedback()
                setOnClickListener { onClick() }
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
        val panelHeight: Int,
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

        private fun press() {
            view.isPressed = true
            view.animate().cancel()
            view.animate()
                .scaleX(0.92f)
                .scaleY(0.92f)
                .alpha(0.94f)
                .setDuration(90L)
                .start()
            view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
        }

        private fun release() {
            view.isPressed = false
            view.animate().cancel()
            view.animate()
                .scaleX(1f)
                .scaleY(1f)
                .alpha(1f)
                .setDuration(240L)
                .start()
        }

        override fun onTouch(target: View, event: MotionEvent): Boolean {
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downX = event.rawX
                    downY = event.rawY
                    startX = params.x
                    startY = params.y
                    moved = false
                    press()
                    return true
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = event.rawX - downX
                    val dy = event.rawY - downY
                    if (!moved && hypot(dx, dy) > slop) {
                        moved = true
                        release()
                    }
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
                    release()
                    return true
                }
                MotionEvent.ACTION_CANCEL -> {
                    moved = false
                    release()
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
