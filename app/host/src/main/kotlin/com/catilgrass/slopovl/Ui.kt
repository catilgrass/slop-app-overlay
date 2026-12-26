package com.catilgrass.slopovl

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.graphics.drawable.StateListDrawable
import android.util.TypedValue
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.Button
import android.widget.ImageView
import android.widget.TextView
import com.catilgrass.slopovl.engine.ActionStyle

internal object Palette {
    const val BG = 0xFFF6F2E8.toInt()
    const val CARD = 0xFFFFFFFF.toInt()
    const val FG = 0xFF1D1B18.toInt()
    const val MUTED = 0xFF645F55.toInt()
    const val PRIMARY = 0xFF1565C0.toInt()
    const val PRIMARY_GRADIENT_START = 0xFF1E6BC6.toInt()
    const val PRIMARY_GRADIENT_END = 0xFF0D47A1.toInt()
    const val PRIMARY_PRESSED_START = 0xFF0D47A1.toInt()
    const val PRIMARY_PRESSED_END = 0xFF082F6B.toInt()
    const val DANGER = 0xFFC62828.toInt()
    const val DANGER_GRADIENT_START = 0xFFCC2B2B.toInt()
    const val DANGER_GRADIENT_END = 0xFF9A1616.toInt()
    const val DANGER_PRESSED_START = 0xFF9A1616.toInt()
    const val DANGER_PRESSED_END = 0xFF6F0D0D.toInt()
    const val NORMAL_GRADIENT_START = 0xFFFFFFFF.toInt()
    const val NORMAL_GRADIENT_END = 0xFFF2ECE0.toInt()
    const val NORMAL_PRESSED_START = 0xFFE7DFD2.toInt()
    const val NORMAL_PRESSED_END = 0xFFD8CFC0.toInt()
    const val BORDER = 0xFF8A8375.toInt()
    const val SUCCESS = 0xFF176B3F.toInt()
    const val WARN = 0xFF8A5200.toInt()
    const val WHITE = 0xFFFFFFFF.toInt()
    const val RIPPLE_LIGHT = 0x66FFFFFF.toInt()
    const val RIPPLE_DARK = 0x331565C0.toInt()
    const val PAGER_DOT_INACTIVE = 0x338A8375
}

internal object UiTokens {
    const val BODY_SP = 22f
    const val SECTION_SP = 24f
    const val PAGE_TITLE_SP = 28f
    const val ACTION_LABEL_SP = 22f
    const val META_SP = 18f
    const val METRIC_LABEL_SP = 15f
    const val METRIC_VALUE_SP = 18f
    const val HINT_SP = 16f
    const val TOUCH_DP = 64
    const val NAV_TOUCH_DP = 56
    const val NAV_ICON_DP = 24
    const val ACTION_HEIGHT_DP = 68
    const val DETAIL_ACTION_HEIGHT_DP = 80
    const val BOTTOM_ACTION_HEIGHT_DP = 64
    const val PAGER_PAGE_MIN_HEIGHT_DP = 128
    const val PAGER_LABEL_SP = 26f
    const val COMPACT_GAP_DP = 8
    const val PRIMARY_TOUCH_DP = 72
    const val GAP_DP = 12
    const val PAGE_PADDING_DP = 16
    const val CARD_PADDING_DP = 16
    const val BUTTON_RADIUS_DP = 20
    const val CARD_RADIUS_DP = 16
    const val PANEL_RADIUS_DP = 24
    const val PANEL_SIDE_MARGIN_DP = 16
    const val PANEL_BOTTOM_MARGIN_DP = 16
    const val PANEL_SHADOW_DP = 8
    const val PANEL_MAX_HEIGHT_FRACTION = 0.76f
    const val BALL_DP = 64
    const val HINT_GAP_DP = 6
    const val HINT_MAX_WIDTH_DP = 140
}

internal data class ButtonColors(
    val normalStart: Int,
    val normalEnd: Int,
    val pressedStart: Int,
    val pressedEnd: Int,
    val textColor: Int,
    val rippleColor: Int,
    val strokeColor: Int?,
)

/** Derives a complete button palette from a hue; the module never picks saturation or lightness. */
internal fun buttonColors(style: ActionStyle, hue: Int?): ButtonColors {
    if (hue == null) {
        return when (style) {
            ActionStyle.Primary ->
                ButtonColors(
                    Palette.PRIMARY_GRADIENT_START,
                    Palette.PRIMARY_GRADIENT_END,
                    Palette.PRIMARY_PRESSED_START,
                    Palette.PRIMARY_PRESSED_END,
                    Palette.WHITE,
                    Palette.RIPPLE_LIGHT,
                    null,
                )
            ActionStyle.Danger ->
                ButtonColors(
                    Palette.DANGER_GRADIENT_START,
                    Palette.DANGER_GRADIENT_END,
                    Palette.DANGER_PRESSED_START,
                    Palette.DANGER_PRESSED_END,
                    Palette.WHITE,
                    Palette.RIPPLE_LIGHT,
                    null,
                )
            ActionStyle.Normal ->
                ButtonColors(
                    Palette.NORMAL_GRADIENT_START,
                    Palette.NORMAL_GRADIENT_END,
                    Palette.NORMAL_PRESSED_START,
                    Palette.NORMAL_PRESSED_END,
                    Palette.FG,
                    Palette.RIPPLE_DARK,
                    Palette.BORDER,
                )
        }
    }
    val hueValue = hue.coerceIn(0, 359).toFloat()
    fun hsv(saturation: Float, value: Float): Int =
        Color.HSVToColor(floatArrayOf(hueValue, saturation, value))
    if (style == ActionStyle.Normal) {
        return ButtonColors(
            normalStart = hsv(0.16f, 1.0f),
            normalEnd = hsv(0.22f, 0.94f),
            pressedStart = hsv(0.28f, 0.88f),
            pressedEnd = hsv(0.34f, 0.80f),
            textColor = Palette.FG,
            rippleColor = Palette.RIPPLE_DARK,
            strokeColor = hsv(0.30f, 0.55f),
        )
    }
    val background = hsv(0.74f, 0.66f)
    val backgroundEnd = hsv(0.88f, 0.46f)
    val brightness =
        (Color.red(background) * 299 + Color.green(background) * 587 + Color.blue(background) * 114) /
            1000
    val ink = if (brightness >= 160) Palette.FG else Palette.WHITE
    return ButtonColors(
        normalStart = background,
        normalEnd = backgroundEnd,
        pressedStart = backgroundEnd,
        pressedEnd = hsv(0.94f, 0.32f),
        textColor = ink,
        rippleColor = if (ink == Palette.WHITE) Palette.RIPPLE_LIGHT else Palette.RIPPLE_DARK,
        strokeColor = null,
    )
}

internal fun Context.dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

internal fun Context.sp(value: Float): Float =
    TypedValue.applyDimension(
        TypedValue.COMPLEX_UNIT_SP,
        value,
        resources.displayMetrics,
    )

internal fun Context.textView(
    text: String,
    sizeSp: Float,
    color: Int,
    bold: Boolean = false,
): TextView =
    TextView(this).apply {
        this.text = text
        setTextSize(TypedValue.COMPLEX_UNIT_SP, sizeSp)
        setTextColor(color)
        typeface = HostFonts.typeface(this@textView, bold)
        includeFontPadding = false
    }

internal fun Context.roundedDrawable(
    fill: Int,
    radiusDp: Int,
    strokeColor: Int? = null,
    strokeWidthDp: Int = 0,
): GradientDrawable =
    GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dp(radiusDp).toFloat()
        setColor(fill)
        if (strokeColor != null && strokeWidthDp > 0) {
            setStroke(dp(strokeWidthDp), strokeColor)
        }
    }

internal fun Context.gradientDrawable(
    start: Int,
    end: Int,
    radiusDp: Int,
    strokeColor: Int? = null,
    strokeWidthDp: Int = 0,
): GradientDrawable =
    GradientDrawable(GradientDrawable.Orientation.TL_BR, intArrayOf(start, end)).apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dp(radiusDp).toFloat()
        if (strokeColor != null && strokeWidthDp > 0) {
            setStroke(dp(strokeWidthDp), strokeColor)
        }
    }

internal fun Context.buttonGradient(
    normalStart: Int,
    normalEnd: Int,
    pressedStart: Int,
    pressedEnd: Int,
    radiusDp: Int,
    strokeColor: Int? = null,
    strokeWidthDp: Int = 0,
): StateListDrawable =
    StateListDrawable().apply {
        addState(
            intArrayOf(android.R.attr.state_pressed),
            gradientDrawable(pressedStart, pressedEnd, radiusDp, strokeColor, strokeWidthDp),
        )
        addState(
            intArrayOf(),
            gradientDrawable(normalStart, normalEnd, radiusDp, strokeColor, strokeWidthDp),
        )
    }

internal fun Context.rippleForeground(radiusDp: Int, color: Int): RippleDrawable =
    RippleDrawable(
        ColorStateList.valueOf(color),
        null,
        roundedDrawable(Palette.WHITE, radiusDp),
    )

internal fun View.installPressFeedback() {
    setOnTouchListener { view, event ->
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                view.animate().cancel()
                view.animate()
                    .scaleX(0.93f)
                    .scaleY(0.93f)
                    .alpha(0.97f)
                    .setDuration(90L)
                    .start()
                view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                view.animate().cancel()
                view.animate()
                    .scaleX(1f)
                    .scaleY(1f)
                    .alpha(1f)
                    .setDuration(240L)
                    .start()
            }
        }
        false
    }
}

internal fun iconDrawable(name: String): Int =
    when (name) {
        "phone" -> R.drawable.ic_phone
        "chat" -> R.drawable.ic_chat
        "bolt" -> R.drawable.ic_bolt
        "home" -> R.drawable.ic_home
        "back" -> R.drawable.ic_back
        "eye" -> R.drawable.ic_visibility
        "accessibility" -> R.drawable.ic_accessibility
        "module" -> R.drawable.ic_extension
        "code" -> R.drawable.ic_code
        "info" -> R.drawable.ic_info
        "link" -> R.drawable.ic_link
        "swap" -> R.drawable.ic_swap
        "pause" -> R.drawable.ic_pause
        "close" -> R.drawable.ic_close
        "family" -> R.drawable.ic_family
        "confirm" -> R.drawable.ic_confirm
        else -> R.drawable.ic_help
    }

internal fun Context.iconView(name: String, color: Int, sizeDp: Int): ImageView =
    ImageView(this).apply {
        setImageResource(iconDrawable(name))
        colorFilter = PorterDuffColorFilter(color, PorterDuff.Mode.SRC_IN)
        scaleType = ImageView.ScaleType.FIT_CENTER
        layoutParams = android.widget.LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp))
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
    }

internal fun statusBarHeight(context: Context): Int {
    val id = context.resources.getIdentifier("status_bar_height", "dimen", "android")
    return if (id > 0) context.resources.getDimensionPixelSize(id) else 0
}

internal fun navigationBarHeight(context: Context): Int {
    val id = context.resources.getIdentifier("navigation_bar_height", "dimen", "android")
    return if (id > 0) context.resources.getDimensionPixelSize(id) else 0
}

internal fun View.applyButtonRole() {
    accessibilityDelegate =
        object : View.AccessibilityDelegate() {
            override fun onInitializeAccessibilityNodeInfo(
                host: View,
                info: AccessibilityNodeInfo,
            ) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.className = Button::class.java.name
                info.isClickable = true
            }
        }
}
