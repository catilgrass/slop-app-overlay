package com.catilgrass.slopovl

import android.app.Activity
import android.content.Intent
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast

/** Receives a downloaded module file and installs it only after an explicit confirmation. */
class ModuleImportActivity : Activity() {
    private lateinit var scroll: ScrollView
    private lateinit var content: LinearLayout
    private lateinit var store: ModuleStore
    private var generation = 0
    private var installing = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        store = ModuleStore(filesDir)
        scroll =
            ScrollView(this).apply {
                isFillViewport = true
                setBackgroundColor(Palette.BG)
            }
        content =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setBackgroundColor(Palette.BG)
                setPadding(
                    dp(UiTokens.PAGE_PADDING_DP),
                    dp(UiTokens.PAGE_PADDING_DP),
                    dp(UiTokens.PAGE_PADDING_DP),
                    dp(UiTokens.PAGE_PADDING_DP),
                )
            }
        scroll.addView(
            content,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        setContentView(scroll)
        applyEdgeToEdgeInsets()
        load(intent)
    }

    override fun onResume() {
        super.onResume()
        HostForeground.enter()
        SlopAccessibilityService.instance?.suspendForOwnApp()
    }

    override fun onPause() {
        HostForeground.leave()
        super.onPause()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (!installing) load(intent)
    }

    // API 35 enforces edge-to-edge; API 30 to 34 still need the window to opt in.
    @Suppress("DEPRECATION")
    private fun applyEdgeToEdgeInsets() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.setDecorFitsSystemWindows(false)
            scroll.setOnApplyWindowInsetsListener { _, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars())
                scroll.setPadding(0, bars.top, 0, bars.bottom)
                insets
            }
        }
    }

    private fun load(intent: Intent) {
        installing = false
        val current = ++generation
        val uri =
            try {
                importUri(intent)
            } catch (error: ModuleFileException) {
                renderError("不能安装", error.message ?: "这个模块文件不能用。", true)
                return
            }
        renderLoading()
        Thread {
            try {
                val modulePackage = ModuleImportReader.read(contentResolver, uri)
                val review = ModuleImportReview.review(store, modulePackage)
                runOnUiThread {
                    if (current == generation && !isDestroyed) renderReview(review)
                }
            } catch (error: ModuleFileException) {
                val message = error.message ?: "这个模块文件不能用。"
                runOnUiThread {
                    if (current == generation && !isDestroyed) {
                        renderError("不能安装", message, true)
                    }
                }
            } catch (error: RuntimeException) {
                runOnUiThread {
                    if (current == generation && !isDestroyed) {
                        renderError("不能安装", "这个模块文件不能用。", true)
                    }
                }
            }
        }.start()
    }

    private fun importUri(intent: Intent): Uri {
        val candidates = linkedSetOf<Uri>()
        when (intent.action) {
            Intent.ACTION_VIEW -> intent.data?.let { candidates += it }
            Intent.ACTION_SEND -> {
                sendStream(intent)?.let { candidates += it }
                val clip = intent.clipData
                if (clip != null) {
                    if (clip.itemCount > 1) throw ModuleFileException("一次只能安装一个模块。")
                    if (clip.itemCount == 1) clip.getItemAt(0).uri?.let { candidates += it }
                }
                intent.data?.let { candidates += it }
            }
            else -> throw ModuleFileException("只能打开本机提供的模块文件。")
        }
        if (candidates.size > 1) throw ModuleFileException("一次只能安装一个模块。")
        val uri = candidates.singleOrNull() ?: throw ModuleFileException("没有收到模块文件。")
        if (uri.scheme?.equals("content", ignoreCase = true) != true) {
            throw ModuleFileException("只能打开本机提供的模块文件。")
        }
        return uri
    }

    @Suppress("DEPRECATION")
    private fun sendStream(intent: Intent): Uri? =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
        } else {
            intent.getParcelableExtra(Intent.EXTRA_STREAM) as? Uri
        }

    private fun renderLoading() {
        content.removeAllViews()
        scroll.scrollTo(0, 0)
        addPageTitle("安装模块")
        val card = addCard()
        card.addView(textView("正在读取文件。", UiTokens.BODY_SP, Palette.MUTED))
    }

    private fun renderError(title: String, message: String, pickerFallback: Boolean) {
        content.removeAllViews()
        scroll.scrollTo(0, 0)
        addPageTitle(title)
        val card = addCard()
        card.addView(textView(message, UiTokens.BODY_SP, Palette.FG))
        if (pickerFallback) {
            addButton(
                actionButton("选文件", primary = true, icon = "module") {
                    startActivity(
                        Intent(this, MainActivity::class.java)
                            .putExtra(MainActivity.EXTRA_OPEN_IMPORT, true),
                    )
                    finish()
                },
            )
            addButton(actionButton("关闭", primary = false, icon = "close") { finish() })
        } else {
            addButton(actionButton("关闭", primary = false, icon = "close") { finish() })
        }
    }

    private fun renderReview(review: ImportReview) {
        content.removeAllViews()
        scroll.scrollTo(0, 0)
        addPageTitle("安装模块")
        addIconRow(
            parent = content,
            icon = "family",
            text = "只安装家人发来的模块。",
            textColor = Palette.MUTED,
            iconColor = Palette.PRIMARY,
            topMarginDp = 8,
        )
        val blockedReason = review.blockedReason
        if (blockedReason != null) {
            addIconRow(
                parent = content,
                icon = "close",
                text = blockedReason,
                textColor = Palette.DANGER,
                iconColor = Palette.DANGER,
                topMarginDp = 12,
            )
        }
        review.existing?.let { old ->
            val version = old.definition?.version
            val label =
                buildString {
                    append("替换 ${old.displayName()}")
                    if (!version.isNullOrBlank()) append(" $version")
                    append("。")
                }
            addIconRow(
                parent = content,
                icon = "swap",
                text = label,
                textColor = Palette.WARN,
                iconColor = Palette.WARN,
                topMarginDp = 12,
            )
            if (!review.enabledAfterInstall) {
                addIconRow(
                    parent = content,
                    icon = "pause",
                    text = "安装后保持停用。",
                    textColor = Palette.WARN,
                    iconColor = Palette.WARN,
                    topMarginDp = 8,
                )
            }
        }

        val definition = review.modulePackage.definition
        val facts = review.modulePackage.importFacts()
        val card = addCard()
        val header =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
        val icon = moduleIcon(review)
        if (icon != null) {
            header.addView(
                icon,
                LinearLayout.LayoutParams(dp(64), dp(64)).apply { marginEnd = dp(12) },
            )
        }
        val titles =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
            }
        titles.addView(
            textView(definition.name, UiTokens.SECTION_SP, Palette.FG, bold = true),
        )
        val metadata =
            buildList {
                add("版本 ${definition.version}")
                if (definition.author.isNotBlank()) add("作者 ${definition.author}")
            }.joinToString("，")
        titles.addView(
            textView(metadata, UiTokens.BODY_SP, Palette.MUTED).apply {
                setPadding(0, dp(4), 0, 0)
            },
        )
        header.addView(
            titles,
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
        )
        card.addView(header)
        card.addView(
            textView(
                "屏幕 ${facts.screenCount}，动作 ${facts.actionCount}",
                UiTokens.BODY_SP,
                Palette.MUTED,
            ).apply {
                setPadding(0, dp(12), 0, 0)
            },
        )
        card.addView(
            textView("目标应用", UiTokens.BODY_SP, Palette.MUTED).apply {
                setPadding(0, dp(12), 0, 0)
            },
        )
        card.addView(
            textView(definition.packages.joinToString("，"), UiTokens.BODY_SP, Palette.FG).apply {
                setPadding(0, dp(4), 0, 0)
            },
        )
        if (facts.confirmCount > 0 || facts.callCount > 0 || facts.uriCount > 0) {
            card.addView(
                View(this).apply {
                    setBackgroundColor(Palette.BORDER)
                    layoutParams =
                        LinearLayout.LayoutParams(
                            LinearLayout.LayoutParams.MATCH_PARENT,
                            dp(1),
                        ).apply { topMargin = dp(12) }
                },
            )
            if (facts.confirmCount > 0) {
                addIconRow(
                    parent = card,
                    icon = "confirm",
                    text = "会先确认 ${facts.confirmCount} 个动作",
                    textColor = Palette.FG,
                    iconColor = Palette.PRIMARY,
                    topMarginDp = 12,
                )
            }
            if (facts.callCount > 0) {
                addIconRow(
                    parent = card,
                    icon = "phone",
                    text = "会打开拨号 ${facts.callCount} 个",
                    textColor = Palette.FG,
                    iconColor = Palette.PRIMARY,
                    topMarginDp = 8,
                )
            }
            if (facts.uriCount > 0) {
                addIconRow(
                    parent = card,
                    icon = "link",
                    text = "会打开链接 ${facts.uriCount} 个",
                    textColor = Palette.FG,
                    iconColor = Palette.PRIMARY,
                    topMarginDp = 8,
                )
            }
        }
        if (review.modulePackage.warnings.isNotEmpty()) {
            card.addView(
                textView(
                    "校验提醒：${review.modulePackage.warnings.joinToString("；") { it.toString() }}",
                    UiTokens.BODY_SP,
                    Palette.MUTED,
                ).apply {
                    setPadding(0, dp(12), 0, 0)
                },
            )
        }

        if (review.canInstall) {
            val primaryLabel = if (review.existing != null) "替换" else "安装"
            val cancel = actionButton("取消", primary = false, icon = "close") { finish() }
            lateinit var installButton: TextView
            installButton =
                actionButton(primaryLabel, primary = true, icon = "confirm") {
                    if (installing) return@actionButton
                    installing = true
                    installButton.isEnabled = false
                    installButton.alpha = 0.7f
                    install(review)
                }
            val row =
                LinearLayout(this).apply {
                    orientation = LinearLayout.HORIZONTAL
                }
            row.addView(
                cancel,
                LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
                    marginEnd = dp(UiTokens.GAP_DP)
                },
            )
            row.addView(
                installButton,
                LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
            )
            content.addView(
                row,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = dp(16) },
            )
        } else {
            addButton(actionButton("关闭", primary = false, icon = "close") { finish() })
        }
    }

    private fun install(review: ImportReview) {
        try {
            val applied = store.install(review.modulePackage, review.enabledAfterInstall)
            SlopAccessibilityService.instance?.onModulesChanged()
            val base =
                when {
                    review.existing != null && applied -> "已替换。"
                    review.existing != null -> "已替换，保持停用。"
                    applied -> "已安装。"
                    else -> "已安装，保持停用。"
                }
            val message =
                if (SlopAccessibilityService.instance == null) {
                    "$base 无障碍服务未开启。"
                } else {
                    base
                }
            Toast.makeText(this, message, Toast.LENGTH_LONG).show()
            finish()
        } catch (error: ModuleFileException) {
            installing = false
            renderError("安装失败", error.message ?: "没能保存，原来的模块还在。", false)
        }
    }

    private fun addPageTitle(title: String) {
        content.addView(
            textView(title, UiTokens.PAGE_TITLE_SP, Palette.FG, bold = true),
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
    }

    private fun addCard(): LinearLayout {
        val card =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(16), dp(16), dp(16), dp(16))
                background =
                    roundedDrawable(Palette.CARD, UiTokens.CARD_RADIUS_DP, Palette.BORDER, 1)
            }
        content.addView(
            card,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(16) },
        )
        return card
    }

    private fun addButton(button: TextView) {
        content.addView(
            button,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(16) },
        )
    }

    private fun addIconRow(
        parent: LinearLayout,
        icon: String,
        text: String,
        textColor: Int,
        iconColor: Int,
        topMarginDp: Int,
    ) {
        val row =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
        row.addView(
            iconView(icon, iconColor, 22),
            LinearLayout.LayoutParams(dp(22), dp(22)).apply { marginEnd = dp(8) },
        )
        row.addView(
            textView(text, UiTokens.BODY_SP, textColor),
            LinearLayout.LayoutParams(
                0,
                LinearLayout.LayoutParams.WRAP_CONTENT,
                1f,
            ),
        )
        parent.addView(
            row,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(topMarginDp) },
        )
    }

    private fun moduleIcon(review: ImportReview): View? {
        val data = review.modulePackage.iconPng ?: return iconView("module", Palette.PRIMARY, 64)
        val bitmap =
            BitmapFactory.decodeByteArray(data, 0, data.size)
                ?: return iconView("module", Palette.PRIMARY, 64)
        return ImageView(this).apply {
            setImageBitmap(bitmap)
            scaleType = ImageView.ScaleType.FIT_CENTER
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
    }

    private fun actionButton(
        label: String,
        primary: Boolean,
        icon: String,
        onClick: () -> Unit,
    ): TextView {
        val textColor: Int
        val rippleColor: Int
        val strokeColor: Int?
        val normalStart: Int
        val normalEnd: Int
        val pressedStart: Int
        val pressedEnd: Int
        if (primary) {
            normalStart = Palette.PRIMARY_GRADIENT_START
            normalEnd = Palette.PRIMARY_GRADIENT_END
            pressedStart = Palette.PRIMARY_PRESSED_START
            pressedEnd = Palette.PRIMARY_PRESSED_END
            textColor = Palette.WHITE
            rippleColor = Palette.RIPPLE_LIGHT
            strokeColor = null
        } else {
            normalStart = Palette.NORMAL_GRADIENT_START
            normalEnd = Palette.NORMAL_GRADIENT_END
            pressedStart = Palette.NORMAL_PRESSED_START
            pressedEnd = Palette.NORMAL_PRESSED_END
            textColor = Palette.FG
            rippleColor = Palette.RIPPLE_DARK
            strokeColor = Palette.BORDER
        }
        return TextView(this).apply {
            text = label
            setTextSize(TypedValue.COMPLEX_UNIT_SP, UiTokens.BODY_SP)
            setTextColor(textColor)
            typeface = HostFonts.bold(this@ModuleImportActivity)
            gravity = Gravity.CENTER
            setPadding(dp(14), 0, dp(14), 0)
            minimumHeight = dp(UiTokens.PRIMARY_TOUCH_DP)
            background =
                buttonGradient(
                    normalStart,
                    normalEnd,
                    pressedStart,
                    pressedEnd,
                    UiTokens.BUTTON_RADIUS_DP,
                    strokeColor,
                    if (strokeColor != null) 1 else 0,
                )
            foreground =
                rippleForeground(
                    UiTokens.BUTTON_RADIUS_DP,
                    rippleColor,
                )
            val drawable =
                resources.getDrawable(iconDrawable(icon), theme).mutate().apply {
                    setTint(textColor)
                }
            setCompoundDrawablesWithIntrinsicBounds(drawable, null, null, null)
            compoundDrawablePadding = dp(10)
            isClickable = true
            isFocusable = true
            applyButtonRole()
            installPressFeedback()
            setOnClickListener { onClick() }
        }
    }
}
