package com.example.slop

import android.app.Activity
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.text.InputType
import android.text.method.PasswordTransformationMethod
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import java.util.ArrayDeque

private const val SAMPLE_BG = 0xFFF3F3F3.toInt()
private const val SAMPLE_CARD = 0xFFFFFFFF.toInt()
private const val SAMPLE_TEXT = 0xFF222222.toInt()
private const val SAMPLE_MUTED = 0xFF777777.toInt()
private const val SAMPLE_LIGHT = 0xFFE8E8E8.toInt()
private const val SAMPLE_WHITE = 0xFFFFFFFF.toInt()
private const val SAMPLE_ORANGE = 0xFFF6A623.toInt()
private const val SAMPLE_RED = 0xFFE53935.toInt()
private const val SAMPLE_BLUE = 0xFF2F7DE1.toInt()
private const val SAMPLE_GREEN = 0xFF2E9E5B.toInt()
private const val SAMPLE_PURPLE = 0xFF7A4FD0.toInt()
private const val SAMPLE_PINK = 0xFFE91E63.toInt()
private const val SAMPLE_TEAL = 0xFF00897B.toInt()

class MainActivity : Activity() {
    private enum class Page {
        HOME,
        LIFE,
        ELECTRICITY,
        BILL,
        PAY,
        PAY_DONE,
        DASHBOARD,
        TOPUP,
        TOPUP_DONE,
        FAMILY,
        BANK,
    }

    private data class Screen(
        val page: Page,
        val amount: Int = 0,
        val afterPay: Page? = null,
    )

    private data class GridEntry(val label: String, val color: Int, val onClick: () -> Unit)

    private lateinit var root: FrameLayout
    private lateinit var scroll: ScrollView
    private lateinit var content: LinearLayout
    private var sheet: View? = null
    private var sheetDismissed = false
    private val stack = ArrayDeque<Screen>()
    private var current = Screen(Page.HOME)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        root = FrameLayout(this).apply { setBackgroundColor(SAMPLE_BG) }
        scroll = ScrollView(this).apply { isFillViewport = true }
        content = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        scroll.addView(
            content,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ),
        )
        root.addView(
            scroll,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )
        setContentView(root)
        applyInsets()
        render()
    }

    // API 35 enforces edge-to-edge; API 30 to 34 still need the window to opt in.
    @Suppress("DEPRECATION")
    private fun applyInsets() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.setDecorFitsSystemWindows(false)
            root.setOnApplyWindowInsetsListener { _, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars())
                root.setPadding(0, bars.top, 0, bars.bottom)
                insets
            }
        }
    }

    // AndroidX is not a dependency, so the platform back callback is the only option.
    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onBackPressed() {
        if (stack.isEmpty() && current.page == Page.HOME) {
            finish()
        } else {
            goBack()
        }
    }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    private fun makeText(
        value: String,
        sizeSp: Float,
        color: Int = SAMPLE_TEXT,
        bold: Boolean = false,
    ): TextView =
        TextView(this).apply {
            text = value
            setTextSize(TypedValue.COMPLEX_UNIT_SP, sizeSp)
            setTextColor(color)
            typeface =
                Typeface.create(
                    "sans-serif",
                    if (bold) Typeface.BOLD else Typeface.NORMAL,
                )
        }

    private fun background(color: Int, radiusDp: Int): GradientDrawable =
        GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            cornerRadius = dp(radiusDp).toFloat()
            setColor(color)
        }

    private fun toast(message: String) {
        Toast.makeText(this, message, Toast.LENGTH_SHORT).show()
    }

    private fun navigate(screen: Screen) {
        stack.addLast(current)
        current = screen
        render()
    }

    private fun goBack() {
        if (stack.isEmpty()) {
            current = Screen(Page.HOME)
        } else {
            current = stack.removeLast()
        }
        render()
    }

    private fun goHome() {
        stack.clear()
        current = Screen(Page.HOME)
        render()
    }

    private fun render() {
        sheet?.let { view -> root.removeView(view) }
        sheet = null
        content.removeAllViews()
        when (current.page) {
            Page.HOME -> buildHome()
            Page.LIFE -> buildLife()
            Page.ELECTRICITY -> buildElectricity()
            Page.BILL -> buildBill()
            Page.PAY -> buildPay()
            Page.PAY_DONE -> buildPayDone()
            Page.DASHBOARD -> buildDashboard()
            Page.TOPUP -> buildTopup()
            Page.TOPUP_DONE -> buildTopupDone()
            Page.FAMILY -> buildFamily()
            Page.BANK -> buildBank()
        }
        if (current.page == Page.HOME && !sheetDismissed) {
            showNotificationSheet()
        }
        scroll.scrollTo(0, 0)
    }

    private fun addContent(
        view: View,
        width: Int = ViewGroup.LayoutParams.MATCH_PARENT,
        height: Int = ViewGroup.LayoutParams.WRAP_CONTENT,
        leftMarginDp: Int = 0,
        topMarginDp: Int = 0,
        rightMarginDp: Int = 0,
        bottomMarginDp: Int = 0,
    ) {
        content.addView(
            view,
            LinearLayout.LayoutParams(width, height).apply {
                setMargins(dp(leftMarginDp), dp(topMarginDp), dp(rightMarginDp), dp(bottomMarginDp))
            },
        )
    }

    private fun topBar(title: String) {
        val row =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(dp(16), dp(10), dp(16), dp(10))
                setBackgroundColor(SAMPLE_CARD)
            }
        val back =
            makeText("返回", 15f, SAMPLE_ORANGE, bold = true).apply {
                setPadding(dp(8), dp(6), dp(8), dp(6))
                isClickable = true
                isFocusable = true
                setOnClickListener { goBack() }
            }
        row.addView(back)
        row.addView(
            makeText(title, 20f, SAMPLE_TEXT, bold = true),
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginStart = dp(12)
            },
        )
        addContent(row, bottomMarginDp = 1)
    }

    private fun addBanner(title: String, subtitle: String, color: Int) {
        val box =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(14), dp(12), dp(14), dp(12))
                background = background(color, 12)
            }
        box.addView(makeText(title, 17f, SAMPLE_WHITE, bold = true))
        box.addView(
            makeText(subtitle, 12f, SAMPLE_WHITE),
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(4) },
        )
        addContent(box, leftMarginDp = 12, topMarginDp = 10, rightMarginDp = 12)
    }

    private fun listRow(label: String, onClick: () -> Unit) {
        val row =
            makeText(label, 17f, SAMPLE_TEXT).apply {
                setPadding(dp(16), dp(16), dp(16), dp(16))
                background = background(SAMPLE_CARD, 10)
                isClickable = true
                isFocusable = true
                setOnClickListener { onClick() }
            }
        addContent(row, leftMarginDp = 12, topMarginDp = 8, rightMarginDp = 12)
    }

    private fun bigButton(label: String, color: Int, onClick: () -> Unit) {
        val button =
            makeText(label, 20f, SAMPLE_WHITE, bold = true).apply {
                gravity = Gravity.CENTER
                background = background(color, 12)
                isClickable = true
                isFocusable = true
                setOnClickListener { onClick() }
            }
        addContent(
            button,
            height = dp(64),
            leftMarginDp = 16,
            topMarginDp = 18,
            rightMarginDp = 16,
        )
    }

    private fun buildHome() {
        val tabs =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(dp(16), dp(14), dp(16), dp(8))
            }
        for ((index, label) in listOf("推荐", "爱家", "网龄", "附近厅", "AI尝鲜").withIndex()) {
            val tab =
                makeText(
                    label,
                    15f,
                    if (index == 0) SAMPLE_ORANGE else SAMPLE_TEXT,
                    bold = index == 0,
                )
            tabs.addView(
                tab,
                LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
            )
        }
        addContent(tabs)

        val search =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(dp(12), dp(10), dp(12), dp(10))
                background = background(SAMPLE_CARD, 18)
            }
        search.addView(
            makeText("搜索 铂金会员年包优惠版", 14f, SAMPLE_MUTED),
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
        )
        search.addView(makeText("搜索", 14f, SAMPLE_ORANGE, bold = true))
        addContent(search, leftMarginDp = 12, topMarginDp = 4, rightMarginDp = 12)

        val promo =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
        val blind =
            makeText("抽盲盒 好礼", 16f, SAMPLE_WHITE, bold = true).apply {
                gravity = Gravity.CENTER
                setPadding(dp(10), dp(18), dp(10), dp(18))
                background = background(SAMPLE_PURPLE, 12)
            }
        promo.addView(
            blind,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginEnd = dp(6)
            },
        )
        val benefits =
            makeText("领福利", 16f, SAMPLE_WHITE, bold = true).apply {
                gravity = Gravity.CENTER
                setPadding(dp(10), dp(18), dp(10), dp(18))
                background = background(SAMPLE_ORANGE, 12)
            }
        promo.addView(
            benefits,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginStart = dp(6)
            },
        )
        addContent(promo, leftMarginDp = 12, topMarginDp = 10, rightMarginDp = 12)

        val grid =
            listOf(
                GridEntry("生活缴费", SAMPLE_ORANGE) { navigate(Screen(Page.LIFE)) },
                GridEntry("话费查询", SAMPLE_BLUE) { navigate(Screen(Page.DASHBOARD)) },
                GridEntry("家庭群", SAMPLE_GREEN) { navigate(Screen(Page.FAMILY)) },
                GridEntry("银行卡", SAMPLE_PURPLE) { navigate(Screen(Page.BANK)) },
                GridEntry("办宽带", SAMPLE_PINK) { toast("这是广告。") },
                GridEntry("套餐升级", SAMPLE_TEAL) { toast("这是广告。") },
                GridEntry("买手机", SAMPLE_BLUE) { toast("这是广告。") },
                GridEntry("出国漫游", SAMPLE_ORANGE) { toast("这是广告。") },
                GridEntry("服务大厅", SAMPLE_PURPLE) { toast("这是广告。") },
            )
        addGrid(grid)
        addBanner("每日签到", "每天点一下，领一点小福利。", SAMPLE_RED)
        addBanner("话费充值 95 折", "充 100 元到手 95 元，限时优惠。", SAMPLE_BLUE)

        val nav =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(dp(8), dp(12), dp(8), dp(12))
                setBackgroundColor(SAMPLE_CARD)
            }
        for (label in listOf("首页", "通信", "爱购", "娱乐", "我的")) {
            val item = makeText(label, 13f, SAMPLE_TEXT)
            item.gravity = Gravity.CENTER
            nav.addView(
                item,
                LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
            )
        }
        addContent(
            nav,
            height = ViewGroup.LayoutParams.WRAP_CONTENT,
            topMarginDp = 14,
        )
    }

    private fun addGrid(entries: List<GridEntry>) {
        val grid =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
            }
        for (chunk in entries.chunked(3)) {
            val row =
                LinearLayout(this).apply {
                    orientation = LinearLayout.HORIZONTAL
                }
            for (entry in chunk) {
                val card = gridEntry(entry)
                row.addView(
                    card,
                    LinearLayout.LayoutParams(0, dp(96), 1f).apply {
                        setMargins(dp(4), dp(4), dp(4), dp(4))
                    },
                )
            }
            repeat(3 - chunk.size) {
                row.addView(
                    View(this),
                    LinearLayout.LayoutParams(0, dp(96), 1f).apply {
                        setMargins(dp(4), dp(4), dp(4), dp(4))
                    },
                )
            }
            grid.addView(
                row,
                LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                ),
            )
        }
        addContent(grid, leftMarginDp = 8, topMarginDp = 6, rightMarginDp = 8)
    }

    private fun gridEntry(entry: GridEntry): LinearLayout {
        val card =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                setPadding(dp(4), dp(8), dp(4), dp(8))
                background = background(SAMPLE_CARD, 12)
                isClickable = true
                isFocusable = true
                setOnClickListener { entry.onClick() }
            }
        val icon =
            makeText(entry.label.substring(0, 1), 18f, SAMPLE_WHITE, bold = true).apply {
                gravity = Gravity.CENTER
                background = background(entry.color, 18)
            }
        card.addView(
            icon,
            LinearLayout.LayoutParams(dp(36), dp(36)),
        )
        card.addView(
            makeText(entry.label, 13f, SAMPLE_TEXT),
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(6) },
        )
        return card
    }

    private fun showNotificationSheet() {
        val box =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(16), dp(14), dp(16), dp(16))
                background = background(SAMPLE_CARD, 16)
                elevation = dp(8).toFloat()
            }
        box.addView(makeText("打开通知", 18f, SAMPLE_TEXT, bold = true))
        box.addView(
            makeText("打开通知，第一时间看到优惠和消息。", 13f, SAMPLE_MUTED),
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(6) },
        )
        val row =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
            }
        val open =
            makeText("打开通知", 16f, SAMPLE_WHITE, bold = true).apply {
                gravity = Gravity.CENTER
                setPadding(dp(8), dp(12), dp(8), dp(12))
                background = background(SAMPLE_ORANGE, 10)
                isClickable = true
                isFocusable = true
                setOnClickListener { toast("这就是示例，不会真的打开通知。") }
            }
        val later =
            makeText("以后再说", 16f, SAMPLE_TEXT, bold = true).apply {
                gravity = Gravity.CENTER
                setPadding(dp(8), dp(12), dp(8), dp(12))
                background = background(SAMPLE_LIGHT, 10)
                isClickable = true
                isFocusable = true
                setOnClickListener {
                    sheetDismissed = true
                    sheet?.let { view -> root.removeView(view) }
                    sheet = null
                }
            }
        row.addView(
            later,
            LinearLayout.LayoutParams(0, dp(48), 1f).apply { marginEnd = dp(6) },
        )
        row.addView(
            open,
            LinearLayout.LayoutParams(0, dp(48), 1f).apply { marginStart = dp(6) },
        )
        box.addView(
            row,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(14) },
        )
        val sheetView =
            FrameLayout(this).apply {
                setPadding(dp(12), 0, dp(12), dp(12))
                addView(
                    box,
                    FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT,
                    ),
                )
            }
        root.addView(
            sheetView,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.BOTTOM,
            ),
        )
        sheet = sheetView
    }

    private fun buildLife() {
        topBar("生活缴费")
        addBanner("宽带优惠", "每月 39 元，还送路由器。", SAMPLE_PINK)
        listRow("水费") { toast("这是示例页面。") }
        listRow("电费") { navigate(Screen(Page.ELECTRICITY)) }
        listRow("燃气费") { toast("这是示例页面。") }
        listRow("宽带费") { toast("这是示例页面。") }
        listRow("有线电视") { toast("这是示例页面。") }
        addBanner("家庭账单", "水电燃气一起看，不用到处找。", SAMPLE_TEAL)
    }

    private fun buildElectricity() {
        topBar("电费")
        addBanner("签到领 5 元电费券", "本月缴费满 30 元可用。", SAMPLE_RED)
        listRow("本月电费") { navigate(Screen(Page.BILL)) }
        listRow("历史账单") { toast("这是示例页面。") }
        listRow("自动缴费") { toast("这是示例页面。") }
        addBanner("阶梯电价", "用得多电价会变，账单里有明细。", SAMPLE_BLUE)
    }

    private fun buildBill() {
        topBar("本月电费")
        val amountBox =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(16), dp(16), dp(16), dp(16))
                background = background(SAMPLE_CARD, 12)
            }
        amountBox.addView(makeText("应缴金额", 14f, SAMPLE_MUTED))
        amountBox.addView(
            makeText("50.00 元", 28f, SAMPLE_TEXT, bold = true),
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(6) },
        )
        addContent(amountBox, leftMarginDp = 16, topMarginDp = 14, rightMarginDp = 16)
        addBanner("安全缴费", "不收取手续费，也不保存支付信息。", SAMPLE_GREEN)
        bigButton("确认缴费", SAMPLE_ORANGE) {
            navigate(Screen(Page.PAY, 50, Page.PAY_DONE))
        }
    }

    private fun buildPay() {
        topBar("支付")
        val box =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                setPadding(dp(16), dp(24), dp(16), dp(24))
                background = background(SAMPLE_CARD, 16)
            }
        box.addView(makeText("应付金额", 14f, SAMPLE_MUTED))
        box.addView(
            makeText("${current.amount} 元", 28f, SAMPLE_TEXT, bold = true),
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(8) },
        )
        addContent(box, leftMarginDp = 16, topMarginDp = 18, rightMarginDp = 16)
        bigButton("确认支付", SAMPLE_GREEN) {
            navigate(Screen(current.afterPay ?: Page.PAY_DONE, current.amount))
        }
    }

    private fun buildPayDone() {
        val box =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                setPadding(dp(16), dp(30), dp(16), dp(30))
                background = background(SAMPLE_CARD, 16)
            }
        box.addView(
            makeText("缴费成功", 24f, SAMPLE_GREEN, bold = true),
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ),
        )
        box.addView(
            makeText("50 元电费已交好", 16f, SAMPLE_MUTED),
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(10) },
        )
        addContent(box, leftMarginDp = 16, topMarginDp = 24, rightMarginDp = 16)
        bigButton("返回首页", SAMPLE_BLUE) { goHome() }
    }

    private fun buildDashboard() {
        topBar("中国移动")
        addContent(
            makeText("135****7261", 14f, SAMPLE_MUTED),
            leftMarginDp = 16,
            topMarginDp = 8,
            rightMarginDp = 16,
        )
        val cards =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
            }
        cards.addView(
            metricCard("话费余额", "56.90 元"),
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                setMargins(dp(4), dp(4), dp(4), dp(4))
            },
        )
        cards.addView(
            metricCard("通用流量剩余", "59.06 GB"),
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                setMargins(dp(4), dp(4), dp(4), dp(4))
            },
        )
        cards.addView(
            metricCard("通用通话剩余", "272 分钟"),
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                setMargins(dp(4), dp(4), dp(4), dp(4))
            },
        )
        addContent(cards, leftMarginDp = 12, topMarginDp = 6, rightMarginDp = 12)
        addContent(
            makeText("充话费", 16f, SAMPLE_TEXT, bold = true),
            leftMarginDp = 16,
            topMarginDp = 12,
            rightMarginDp = 16,
        )
        addAmountRow(listOf(30, 50, 100))
        addAmountRow(listOf(200, 300, 500))
        addBanner("AI豆", "这个月已经攒了 0 豆。", SAMPLE_PURPLE)
        addContent(
            makeText("本月流量和通话还够用，不用再办套餐。", 12f, SAMPLE_MUTED),
            leftMarginDp = 16,
            topMarginDp = 4,
            rightMarginDp = 16,
        )
    }

    private fun metricCard(label: String, value: String): LinearLayout {
        val card =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(10), dp(10), dp(10), dp(10))
                background = background(SAMPLE_CARD, 12)
            }
        card.addView(makeText(label, 13f, SAMPLE_MUTED))
        card.addView(
            makeText(value, 16f, SAMPLE_TEXT, bold = true),
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(6) },
        )
        return card
    }

    private fun addAmountRow(amounts: List<Int>) {
        val row =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
            }
        for (amount in amounts) {
            val button =
                makeText("$amount 元", 16f, SAMPLE_TEXT, bold = true).apply {
                    gravity = Gravity.CENTER
                    setPadding(dp(8), dp(12), dp(8), dp(12))
                    background = background(SAMPLE_CARD, 10)
                    isClickable = true
                    isFocusable = true
                    setOnClickListener { navigate(Screen(Page.TOPUP, amount)) }
                }
            row.addView(
                button,
                LinearLayout.LayoutParams(0, dp(52), 1f).apply {
                    setMargins(dp(4), dp(4), dp(4), dp(4))
                },
            )
        }
        addContent(row, leftMarginDp = 12, topMarginDp = 4, rightMarginDp = 12)
    }

    private fun buildTopup() {
        topBar("充值确认")
        val box =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                setPadding(dp(16), dp(24), dp(16), dp(24))
                background = background(SAMPLE_CARD, 16)
            }
        box.addView(makeText("充值金额", 14f, SAMPLE_MUTED))
        box.addView(
            makeText("${current.amount} 元", 28f, SAMPLE_TEXT, bold = true),
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(8) },
        )
        addContent(box, leftMarginDp = 16, topMarginDp = 18, rightMarginDp = 16)
        bigButton("确认充值", SAMPLE_ORANGE) {
            navigate(Screen(Page.PAY, current.amount, Page.TOPUP_DONE))
        }
        val cancel =
            makeText("先不充", 18f, SAMPLE_TEXT, bold = true).apply {
                gravity = Gravity.CENTER
                setPadding(dp(16), dp(12), dp(16), dp(12))
                background = background(SAMPLE_LIGHT, 12)
                isClickable = true
                isFocusable = true
                setOnClickListener { goBack() }
            }
        addContent(
            cancel,
            height = dp(56),
            leftMarginDp = 16,
            topMarginDp = 12,
            rightMarginDp = 16,
        )
    }

    private fun buildTopupDone() {
        val box =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                setPadding(dp(16), dp(30), dp(16), dp(30))
                background = background(SAMPLE_CARD, 16)
            }
        box.addView(makeText("充值成功", 24f, SAMPLE_GREEN, bold = true))
        box.addView(
            makeText("${current.amount} 元已充好", 16f, SAMPLE_MUTED),
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(10) },
        )
        addContent(box, leftMarginDp = 16, topMarginDp = 24, rightMarginDp = 16)
        bigButton("返回首页", SAMPLE_BLUE) { goHome() }
    }

    private fun buildFamily() {
        topBar("家庭群")
        chatRow("老大", "老大：今晚回家吃饭吗")
        chatRow("老二", "老二：我晚点到")
        chatRow("家庭群", "家庭群：周末一起去看外婆")
        addBanner("家庭相册", "把最近的合照放进来。", SAMPLE_GREEN)
    }

    private fun chatRow(name: String, preview: String) {
        val row =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(dp(12), dp(12), dp(12), dp(12))
                background = background(SAMPLE_CARD, 10)
                isClickable = true
                isFocusable = true
                setOnClickListener { toast("这是示例聊天。") }
            }
        val avatar =
            makeText(name.substring(0, 1), 18f, SAMPLE_WHITE, bold = true).apply {
                gravity = Gravity.CENTER
                background = background(SAMPLE_BLUE, 20)
            }
        row.addView(
            avatar,
            LinearLayout.LayoutParams(dp(40), dp(40)).apply { marginEnd = dp(12) },
        )
        val texts =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
            }
        texts.addView(makeText(name, 16f, SAMPLE_TEXT, bold = true))
        texts.addView(
            makeText(preview, 13f, SAMPLE_MUTED),
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(4) },
        )
        row.addView(
            texts,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
        )
        addContent(row, leftMarginDp = 12, topMarginDp = 8, rightMarginDp = 12)
    }

    private fun buildBank() {
        topBar("我的银行卡")
        addContent(
            makeText("输入取款密码", 17f, SAMPLE_TEXT, bold = true),
            leftMarginDp = 16,
            topMarginDp = 20,
            rightMarginDp = 16,
        )
        val password =
            EditText(this).apply {
                hint = "请输入银行卡密码"
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
                transformationMethod = PasswordTransformationMethod.getInstance()
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 18f)
                setTextColor(SAMPLE_TEXT)
                setHintTextColor(SAMPLE_MUTED)
                setPadding(dp(12), dp(12), dp(12), dp(12))
                background = background(SAMPLE_CARD, 10)
                importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO
            }
        addContent(
            password,
            height = dp(56),
            leftMarginDp = 16,
            topMarginDp = 10,
            rightMarginDp = 16,
        )
        bigButton("确定", SAMPLE_BLUE) { toast("这是示例，不会提交。") }
        addBanner("安全提示", "银行页面不联网，也不保存密码。", SAMPLE_GREEN)
    }
}
