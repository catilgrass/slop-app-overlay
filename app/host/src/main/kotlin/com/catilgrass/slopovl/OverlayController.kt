package com.catilgrass.slopovl

import android.accessibilityservice.AccessibilityService
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Paint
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
import android.widget.HorizontalScrollView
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
    val hue: Int? = null,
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
    private var hintView: TextView? = null
    private var hintParams: WindowManager.LayoutParams? = null
    private var hintShownText: String? = null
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
        removeHint()
        removePill()
        runningMessage = null
        runningProgress = null
        addBall()
    }

    fun showHintAndBall(hint: String) {
        removePage()
        removePill()
        runningMessage = null
        runningProgress = null
        addBall()
        showHint(hint)
    }

    fun showSecurePill() {
        removePage()
        removeHint()
        removeBall()
        runningMessage = null
        runningProgress = null
        addPill()
    }

    fun hideEverything() {
        removePage()
        removeHint()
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
        updateHintPosition()
    }

    private fun showPageInternal(spec: OverlaySpec): BuiltPage? {
        val hadPage = pageView != null
        removePage()
        removeHint()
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
        val size = service.dp(UiTokens.BALL_DP)
        val view =
            TextView(service).apply {
                text = "帮我"
                setTextSize(TypedValue.COMPLEX_UNIT_SP, UiTokens.BODY_SP)
                setTextColor(Palette.WHITE)
                typeface = HostFonts.bold(service)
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

    private fun showHint(text: String) {
        if (text.isBlank()) {
            removeHint()
            return
        }
        val existing = hintView
        if (existing != null) {
            if (hintShownText == text) {
                updateHintPosition()
                return
            }
            hintShownText = text
            existing.text = text
            measureHint(existing)
            updateHintPosition()
            return
        }
        val view =
            service.textView(text, UiTokens.HINT_SP, Palette.MUTED).apply {
                maxLines = 1
                ellipsize = TextUtils.TruncateAt.END
                maxWidth = service.dp(UiTokens.HINT_MAX_WIDTH_DP)
                gravity = Gravity.CENTER
                setPadding(service.dp(10), service.dp(4), service.dp(10), service.dp(4))
                background =
                    service.roundedDrawable(
                        0xE6FFFFFF.toInt(),
                        16,
                        Palette.BORDER,
                        1,
                    )
                accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
            }
        measureHint(view)
        val params =
            WindowManager.LayoutParams(
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                    WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
                    WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE,
                PixelFormat.TRANSLUCENT,
            ).apply { gravity = Gravity.TOP or Gravity.START }
        hintParams = params
        placeHint(view, params)
        try {
            windowManager.addView(view, params)
        } catch (error: RuntimeException) {
            hintParams = null
            return
        }
        hintView = view
        hintShownText = text
    }

    private fun measureHint(view: TextView) {
        val full = fullScreenSize()
        view.measure(
            View.MeasureSpec.makeMeasureSpec(full[0], View.MeasureSpec.AT_MOST),
            View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED),
        )
    }

    private fun placeHint(view: View, params: WindowManager.LayoutParams) {
        val ball = ballParams ?: return
        val full = fullScreenSize()
        val ballSize = service.dp(UiTokens.BALL_DP)
        val gap = service.dp(UiTokens.HINT_GAP_DP)
        val width = view.measuredWidth.coerceAtLeast(view.width)
        val height = view.measuredHeight.coerceAtLeast(view.height)
        val left = ball.x - width - gap
        val right = ball.x + ballSize + gap
        params.x =
            when {
                left >= 0 -> left
                right + width <= full[0] -> right
                else -> left.coerceIn(0, (full[0] - width).coerceAtLeast(0))
            }
        params.y =
            (ball.y + (ballSize - height) / 2)
                .coerceIn(0, (full[1] - height).coerceAtLeast(0))
    }

    private fun updateHintPosition() {
        val view = hintView ?: return
        val params = hintParams ?: return
        placeHint(view, params)
        try {
            windowManager.updateViewLayout(view, params)
        } catch (error: RuntimeException) {
            // A state change can remove the hint while the ball is still moving.
        }
    }

    private fun removeHint() {
        removeWindow(hintView)
        hintView = null
        hintParams = null
        hintShownText = null
    }

    private fun addPill() {
        if (pillView != null) return
        val view =
            buildButton(
                label = "联系家人",
                detail = null,
                icon = "family",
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
        removeHint()
        removeWindow(ballView)
        ballView = null
        ballParams = null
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
        val contentWidth =
            (geometry.panelWidth - 2 * service.dp(UiTokens.PAGE_PADDING_DP))
                .coerceAtLeast(service.dp(160))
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
            val inlineSubtitle =
                spec.subtitle != null &&
                    titleFitsInline(spec.title, spec.subtitle, contentWidth)
            panel.addView(
                buildTitleBlock(
                    spec.title,
                    spec.subtitle,
                    centered = false,
                    inlineSubtitle = inlineSubtitle,
                    subtitleSizeSp = UiTokens.META_SP,
                ),
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply {
                    topMargin = service.dp(4)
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
            addMetrics(content, spec.metrics, contentWidth)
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
            addActions(content, spec.actions, spec.layout, contentWidth)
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
                ).apply { topMargin = service.dp(UiTokens.COMPACT_GAP_DP) },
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
            buildNavIconButton("back", "返回上一级", onBack),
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
            buildNavIconButton("home", "回到软件主页", onHome),
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { marginStart = service.dp(8) },
        )
        return row
    }

    private fun buildNavIconButton(
        icon: String,
        description: String,
        onClick: () -> Unit,
    ): FrameLayout {
        val size = service.dp(UiTokens.NAV_TOUCH_DP)
        val root =
            FrameLayout(service).apply {
                minimumWidth = size
                minimumHeight = size
                background = service.roundedDrawable(0x00000000, 32)
                foreground = service.rippleForeground(32, Palette.RIPPLE_DARK)
                isClickable = true
                isFocusable = true
                contentDescription = description
                applyButtonRole()
                installPressFeedback()
                setOnClickListener { onClick() }
            }
        root.addView(
            service.iconView(icon, Palette.PRIMARY, UiTokens.NAV_ICON_DP),
            FrameLayout.LayoutParams(
                service.dp(UiTokens.NAV_ICON_DP),
                service.dp(UiTokens.NAV_ICON_DP),
                Gravity.CENTER,
            ),
        )
        return root
    }

    private fun buildTitleBlock(
        title: String,
        subtitle: String?,
        centered: Boolean,
        inlineSubtitle: Boolean = false,
        subtitleSizeSp: Float = UiTokens.BODY_SP,
    ): LinearLayout {
        val block =
            LinearLayout(service).apply {
                orientation = LinearLayout.VERTICAL
                if (centered) gravity = Gravity.CENTER_HORIZONTAL
            }
        val titleView =
            service.textView(title, UiTokens.PAGE_TITLE_SP, Palette.FG, bold = true).apply {
                if (centered) gravity = Gravity.CENTER
            }
        if (inlineSubtitle && subtitle != null) {
            val subtitleView =
                service.textView(subtitle, subtitleSizeSp, Palette.MUTED).apply {
                    gravity = Gravity.END
                }
            val row =
                LinearLayout(service).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                }
            row.addView(
                titleView,
                LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
            )
            row.addView(
                subtitleView,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { marginStart = service.dp(UiTokens.COMPACT_GAP_DP) },
            )
            block.addView(
                row,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ),
            )
        } else {
            block.addView(
                titleView,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ),
            )
            if (subtitle != null) {
                block.addView(
                    service.textView(subtitle, subtitleSizeSp, Palette.MUTED).apply {
                        if (centered) gravity = Gravity.CENTER
                        setLineSpacing(0f, 1.15f)
                    },
                    LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.MATCH_PARENT,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                    ).apply { topMargin = service.dp(4) },
                )
            }
        }
        return block
    }

    private fun titleFitsInline(title: String, subtitle: String, availableWidth: Int): Boolean {
        val titlePaint =
            Paint().apply {
                typeface = HostFonts.bold(service)
                textSize = service.sp(UiTokens.PAGE_TITLE_SP)
            }
        val subtitlePaint =
            Paint().apply {
                typeface = HostFonts.regular(service)
                textSize = service.sp(UiTokens.META_SP)
            }
        val gap = service.dp(UiTokens.COMPACT_GAP_DP)
        return titlePaint.measureText(title) + subtitlePaint.measureText(subtitle) + gap <=
            availableWidth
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
                    iconSizeDp = 20,
                    paddingHorizontalDp = 8,
                    paddingVerticalDp = 6,
                    onClick = button.onClick,
                )
            view.minimumHeight = service.dp(UiTokens.BOTTOM_ACTION_HEIGHT_DP)
            bar.addView(
                view,
                LinearLayout.LayoutParams(
                    0,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    1f,
                ).apply {
                    setMargins(service.dp(4), service.dp(4), service.dp(4), service.dp(4))
                },
            )
        }
        return bar
    }

    private fun addMetrics(
        container: LinearLayout,
        metrics: List<RenderMetric>,
        contentWidth: Int,
    ) {
        if (metrics.isEmpty()) return
        val density = service.resources.displayMetrics.density
        val cellWidthDp = ((contentWidth - service.dp(16)) / density) / 3f
        val fontScale = service.resources.configuration.fontScale
        val perRow =
            when {
                metrics.size <= 2 -> metrics.size
                metrics.size == 3 && fontScale <= 1.2f && cellWidthDp >= 100f -> 3
                else -> 2
            }
        var index = 0
        var firstRow = true
        while (index < metrics.size) {
            val end = minOf(index + perRow, metrics.size)
            val strip =
                LinearLayout(service).apply {
                    orientation = LinearLayout.HORIZONTAL
                    setPadding(
                        service.dp(8),
                        service.dp(10),
                        service.dp(8),
                        service.dp(10),
                    )
                    background =
                        service.roundedDrawable(
                            Palette.CARD,
                            UiTokens.CARD_RADIUS_DP,
                            Palette.BORDER,
                            1,
                        )
                }
            for (position in index until end) {
                strip.addView(
                    buildMetricCell(metrics[position]),
                    LinearLayout.LayoutParams(
                        0,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                        1f,
                    ),
                )
            }
            container.addView(
                strip,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply {
                    topMargin = service.dp(if (firstRow) 12 else UiTokens.COMPACT_GAP_DP)
                },
            )
            firstRow = false
            index = end
        }
    }

    private fun buildMetricCell(metric: RenderMetric): LinearLayout {
        val cell =
            LinearLayout(service).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                isFocusable = true
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
                contentDescription =
                    listOf(metric.label, metric.value, metric.unit)
                        .filter { it.isNotEmpty() }
                        .joinToString(" ")
            }
        val label =
            service.textView(metric.label, UiTokens.METRIC_LABEL_SP, Palette.MUTED).apply {
                gravity = Gravity.CENTER
                maxLines = 2
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
        cell.addView(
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
                setTextSize(TypedValue.COMPLEX_UNIT_SP, UiTokens.METRIC_VALUE_SP)
                setTextColor(Palette.FG)
                typeface = HostFonts.regular(service)
                this.text = spanned
                gravity = Gravity.CENTER
                includeFontPadding = false
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
        cell.addView(
            value,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = service.dp(2) },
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
            cell.addView(
                bar,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    service.dp(6),
                ).apply { topMargin = service.dp(6) },
            )
        }
        return cell
    }

    private fun fitGridLabelSize(label: String, maxWidthPx: Int, maxSizeSp: Float): Float {
        val paint =
            Paint().apply {
                typeface = HostFonts.bold(service)
                textSize = service.sp(maxSizeSp)
            }
        val measured = paint.measureText(label)
        if (measured <= maxWidthPx) return maxSizeSp
        val minSizeSp = 12f
        return (maxSizeSp * (maxWidthPx.toFloat() / measured))
            .coerceIn(minSizeSp, maxSizeSp)
    }

    private fun addActions(
        container: LinearLayout,
        actions: List<OverlayAction>,
        layout: Layout,
        contentWidth: Int,
    ) {
        if (actions.isEmpty()) return
        if (layout == Layout.Pager) {
            addActionPager(container, actions, contentWidth)
        } else if (layout == Layout.Grid) {
            val labelWidth =
                ((contentWidth - service.dp(24)) / 3 - service.dp(8))
                    .coerceAtLeast(service.dp(40))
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
                                // Grid actions are homogeneous choices; repeated icons add noise.
                                icon = null,
                                style = action.style,
                                hue = action.hue,
                                horizontal = false,
                                textSizeSp =
                                    fitGridLabelSize(
                                        action.label,
                                        (labelWidth - service.dp(2)).coerceAtLeast(1),
                                        UiTokens.BODY_SP,
                                    ),
                                iconSizeDp = 18,
                                paddingHorizontalDp = 4,
                                paddingVerticalDp = 6,
                                fitLabel = true,
                                onClick = action.onClick,
                            )
                        view.minimumHeight = service.dp(UiTokens.TOUCH_DP)
                        row.addView(
                            view,
                            LinearLayout.LayoutParams(
                                0,
                                LinearLayout.LayoutParams.WRAP_CONTENT,
                                1f,
                            ).apply {
                                setMargins(service.dp(4), 0, service.dp(4), 0)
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
                    ).apply { topMargin = service.dp(UiTokens.COMPACT_GAP_DP) },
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
                        hue = action.hue,
                        horizontal = true,
                        textSizeSp = UiTokens.ACTION_LABEL_SP,
                        iconSizeDp = 22,
                        paddingHorizontalDp = 14,
                        paddingVerticalDp = 8,
                        onClick = action.onClick,
                    )
                view.minimumHeight =
                    service.dp(
                        if (action.detail != null) {
                            UiTokens.DETAIL_ACTION_HEIGHT_DP
                        } else {
                            UiTokens.ACTION_HEIGHT_DP
                        },
                    )
                container.addView(
                    view,
                    LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.MATCH_PARENT,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                    ).apply { topMargin = service.dp(UiTokens.COMPACT_GAP_DP) },
                )
            }
        }
    }

    private fun addActionPager(
        container: LinearLayout,
        actions: List<OverlayAction>,
        contentWidth: Int,
    ) {
        val scroller =
            HorizontalScrollView(service).apply {
                isHorizontalScrollBarEnabled = false
                overScrollMode = View.OVER_SCROLL_NEVER
                isFillViewport = true
            }
        val pages =
            LinearLayout(service).apply {
                orientation = LinearLayout.HORIZONTAL
            }
        for (action in actions) {
            val page =
                buildButton(
                    label = action.label,
                    detail = action.detail,
                    // Pager pages are homogeneous functions; the page label carries the choice.
                    icon = null,
                    style = action.style,
                    hue = action.hue,
                    horizontal = false,
                    textSizeSp = UiTokens.PAGER_LABEL_SP,
                    iconSizeDp = 0,
                    paddingHorizontalDp = 16,
                    paddingVerticalDp = 16,
                    onClick = action.onClick,
                )
            page.minimumHeight = service.dp(UiTokens.PAGER_PAGE_MIN_HEIGHT_DP)
            pages.addView(
                page,
                LinearLayout.LayoutParams(
                    contentWidth,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ),
            )
        }
        scroller.addView(
            pages,
            FrameLayout.LayoutParams(
                contentWidth * actions.size,
                FrameLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        container.addView(
            scroller,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = service.dp(UiTokens.COMPACT_GAP_DP) },
        )
        if (actions.size <= 1) return
        val dotSize = service.dp(8)
        val dotGap = service.dp(4)
        val dots = mutableListOf<View>()
        val dotsRow =
            LinearLayout(service).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
        for (index in actions.indices) {
            val dot =
                View(service).apply {
                    background =
                        service.roundedDrawable(
                            if (index == 0) Palette.PRIMARY else Palette.PAGER_DOT_INACTIVE,
                            4,
                        )
                }
            dots += dot
            dotsRow.addView(
                dot,
                LinearLayout.LayoutParams(dotSize, dotSize).apply {
                    setMargins(dotGap, 0, dotGap, 0)
                },
            )
        }
        container.addView(
            dotsRow,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = service.dp(8) },
        )
        var activePage = 0
        fun setActive(page: Int) {
            if (page == activePage) return
            activePage = page
            dots.forEachIndexed { index, dot ->
                dot.background =
                    service.roundedDrawable(
                        if (index == page) Palette.PRIMARY else Palette.PAGER_DOT_INACTIVE,
                        4,
                    )
            }
        }
        val snap =
            Runnable {
                val page =
                    ((scroller.scrollX + contentWidth / 2) / contentWidth)
                        .coerceIn(0, actions.lastIndex)
                setActive(page)
                val targetX = page * contentWidth
                if (scroller.scrollX != targetX) scroller.smoothScrollTo(targetX, 0)
            }
        scroller.setOnScrollChangeListener { _, scrollX, _, _, _ ->
            val page =
                ((scrollX + contentWidth / 2) / contentWidth)
                    .coerceIn(0, actions.lastIndex)
            setActive(page)
            scroller.removeCallbacks(snap)
            scroller.postDelayed(snap, 120L)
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
                    iconSizeDp = 22,
                    paddingHorizontalDp = 14,
                    paddingVerticalDp = 8,
                    onClick = button.onClick,
                )
            view.minimumHeight = service.dp(UiTokens.ACTION_HEIGHT_DP)
            container.addView(
                view,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = service.dp(12) },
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
                    iconSizeDp = 22,
                    paddingHorizontalDp = 8,
                    paddingVerticalDp = 8,
                    onClick = button.onClick,
                )
            view.minimumHeight = service.dp(UiTokens.ACTION_HEIGHT_DP)
            row.addView(
                view,
                LinearLayout.LayoutParams(
                    0,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    1f,
                ).apply {
                    setMargins(service.dp(4), 0, service.dp(4), 0)
                },
            )
        }
        container.addView(
            row,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = service.dp(UiTokens.COMPACT_GAP_DP) },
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
        fitLabel: Boolean = false,
        hue: Int? = null,
        onClick: () -> Unit,
    ): LinearLayout {
        val colors = buttonColors(style, hue)
        val textColor = colors.textColor
        val detailColor =
            if (textColor == Palette.WHITE) 0xE6FFFFFF.toInt() else Palette.MUTED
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
                        colors.normalStart,
                        colors.normalEnd,
                        colors.pressedStart,
                        colors.pressedEnd,
                        UiTokens.BUTTON_RADIUS_DP,
                        colors.strokeColor,
                        if (colors.strokeColor != null) 1 else 0,
                    )
                foreground =
                    service.rippleForeground(
                        UiTokens.BUTTON_RADIUS_DP,
                        colors.rippleColor,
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
                        marginEnd = service.dp(UiTokens.COMPACT_GAP_DP)
                    } else {
                        bottomMargin = service.dp(UiTokens.COMPACT_GAP_DP)
                    }
                },
            )
        }
        val labelView =
            service.textView(label, textSizeSp, textColor, bold = true).apply {
                gravity = Gravity.CENTER
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
                if (fitLabel) {
                    isSingleLine = true
                }
            }
        if (detail == null) {
            root.addView(
                labelView,
                LinearLayout.LayoutParams(
                    if (fitLabel) {
                        LinearLayout.LayoutParams.MATCH_PARENT
                    } else {
                        LinearLayout.LayoutParams.WRAP_CONTENT
                    },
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
                service.textView(detail, UiTokens.META_SP, detailColor).apply {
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
                        updateHintPosition()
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
                        updateHintPosition()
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
