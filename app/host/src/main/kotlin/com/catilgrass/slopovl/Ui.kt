package com.catilgrass.slopovl

import android.content.Context
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
import android.util.TypedValue
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.Button
import android.widget.ImageView
import android.widget.TextView

internal object Palette {
    const val BG = 0xFFF6F2E8.toInt()
    const val CARD = 0xFFFFFFFF.toInt()
    const val FG = 0xFF1D1B18.toInt()
    const val MUTED = 0xFF645F55.toInt()
    const val PRIMARY = 0xFF1565C0.toInt()
    const val PRIMARY_PRESSED = 0xFF0D47A1.toInt()
    const val DANGER = 0xFFC62828.toInt()
    const val DANGER_PRESSED = 0xFF9B1F1F.toInt()
    const val NORMAL_PRESSED = 0xFFE7E1D5.toInt()
    const val BORDER = 0xFF8A8375.toInt()
    const val SUCCESS = 0xFF176B3F.toInt()
    const val WARN = 0xFF8A5200.toInt()
    const val WHITE = 0xFFFFFFFF.toInt()
}

internal object UiTokens {
    const val BODY_SP = 22f
    const val SECTION_SP = 24f
    const val PAGE_TITLE_SP = 30f
    const val ACTION_LABEL_SP = 24f
    const val TOUCH_DP = 64
    const val PRIMARY_TOUCH_DP = 72
    const val GAP_DP = 12
    const val PAGE_PADDING_DP = 16
    const val CARD_PADDING_DP = 16
    const val BUTTON_RADIUS_DP = 16
    const val CARD_RADIUS_DP = 16
}

internal fun Context.dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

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
        typeface =
            if (bold) {
                Typeface.create("sans-serif", Typeface.BOLD)
            } else {
                Typeface.create("sans-serif", Typeface.NORMAL)
            }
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

internal fun Context.buttonDrawable(
    fill: Int,
    pressed: Int,
    radiusDp: Int,
    strokeColor: Int? = null,
    strokeWidthDp: Int = 0,
): StateListDrawable =
    StateListDrawable().apply {
        addState(
            intArrayOf(android.R.attr.state_pressed),
            roundedDrawable(pressed, radiusDp, strokeColor, strokeWidthDp),
        )
        addState(intArrayOf(), roundedDrawable(fill, radiusDp, strokeColor, strokeWidthDp))
    }

internal fun iconDrawable(name: String): Int =
    when (name) {
        "phone" -> R.drawable.ic_phone
        "chat" -> R.drawable.ic_chat
        "bolt" -> R.drawable.ic_bolt
        "home" -> R.drawable.ic_home
        "back" -> R.drawable.ic_back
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
