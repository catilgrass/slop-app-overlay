package com.catilgrass.slopovl

import android.app.Activity
import android.app.AlertDialog
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Intent
import android.graphics.BitmapFactory
import android.graphics.Typeface
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.text.InputType
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import com.catilgrass.slopovl.engine.ActionStyle
import com.catilgrass.slopovl.engine.ModuleDefinition
import com.catilgrass.slopovl.engine.Step
import java.io.ByteArrayOutputStream
import java.io.IOException

class MainActivity : Activity() {
    companion object {
        internal var resumed = false
        private const val REQUEST_OPEN_MODULE = 1001
        private const val REQUEST_EXPORT_FIXTURE = 1002
        private const val MAX_DOCUMENT_BYTES = 1_048_576
        private val PHONE_PATTERN = Regex("^[0-9+\\- ]{3,32}$")
    }

    private lateinit var scroll: ScrollView
    private lateinit var content: LinearLayout
    private lateinit var store: ModuleStore
    private lateinit var contactStore: ContactStore
    private val handler = Handler(Looper.getMainLooper())
    private var pendingExportJson: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        store = ModuleStore(filesDir)
        contactStore = ContactStore(Prefs.shared(this))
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

    override fun onResume() {
        super.onResume()
        resumed = true
        SlopAccessibilityService.instance?.suspendForOwnApp()
        render()
    }

    override fun onPause() {
        resumed = false
        super.onPause()
    }

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        super.onDestroy()
    }

    private fun render() {
        content.removeAllViews()
        content.addView(
            textView("帮我", UiTokens.PAGE_TITLE_SP, Palette.FG, bold = true),
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        addAccessibilitySection()
        addContactsSection()
        addModulesSection()
        addInspectorSection()
        addAboutSection()
    }

    private fun addSection(title: String, icon: String): LinearLayout {
        val box =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(16), dp(16), dp(16), dp(16))
                background = roundedDrawable(Palette.CARD, 16, Palette.BORDER, 1)
            }
        content.addView(
            box,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(16) },
        )
        val header =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
        header.addView(
            iconView(icon, Palette.PRIMARY, 24),
            LinearLayout.LayoutParams(
                dp(24),
                dp(24),
            ).apply { marginEnd = dp(8) },
        )
        header.addView(
            textView(title, UiTokens.SECTION_SP, Palette.FG, bold = true),
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
        )
        box.addView(
            header,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { bottomMargin = dp(12) },
        )
        return box
    }

    private fun paragraph(box: LinearLayout, text: String, color: Int = Palette.MUTED) {
        box.addView(
            textView(text, UiTokens.BODY_SP, color),
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(12) },
        )
    }

    private fun addFullButton(
        box: LinearLayout,
        label: String,
        primary: Boolean,
        danger: Boolean = false,
        icon: String? = null,
        onClick: () -> Unit,
    ) {
        box.addView(
            settingsButton(label, primary, danger, icon, onClick),
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(12) },
        )
    }

    private fun settingsButton(
        label: String,
        primary: Boolean,
        danger: Boolean,
        icon: String? = null,
        onClick: () -> Unit,
    ): TextView {
        val normalStart: Int
        val normalEnd: Int
        val pressedStart: Int
        val pressedEnd: Int
        val textColor: Int
        val rippleColor: Int
        val strokeColor: Int?
        when {
            danger -> {
                normalStart = Palette.DANGER_GRADIENT_START
                normalEnd = Palette.DANGER_GRADIENT_END
                pressedStart = Palette.DANGER_PRESSED_START
                pressedEnd = Palette.DANGER_PRESSED_END
                textColor = Palette.WHITE
                rippleColor = Palette.RIPPLE_LIGHT
                strokeColor = null
            }
            primary -> {
                normalStart = Palette.PRIMARY_GRADIENT_START
                normalEnd = Palette.PRIMARY_GRADIENT_END
                pressedStart = Palette.PRIMARY_PRESSED_START
                pressedEnd = Palette.PRIMARY_PRESSED_END
                textColor = Palette.WHITE
                rippleColor = Palette.RIPPLE_LIGHT
                strokeColor = null
            }
            else -> {
                normalStart = Palette.NORMAL_GRADIENT_START
                normalEnd = Palette.NORMAL_GRADIENT_END
                pressedStart = Palette.NORMAL_PRESSED_START
                pressedEnd = Palette.NORMAL_PRESSED_END
                textColor = Palette.FG
                rippleColor = Palette.RIPPLE_DARK
                strokeColor = Palette.BORDER
            }
        }
        return TextView(this).apply {
            text = label
            setTextSize(TypedValue.COMPLEX_UNIT_SP, UiTokens.BODY_SP)
            setTextColor(textColor)
            typeface = HostFonts.bold(this@MainActivity)
            gravity = Gravity.CENTER
            setPadding(dp(14), 0, dp(14), 0)
            minimumHeight =
                dp(if (primary) UiTokens.PRIMARY_TOUCH_DP else UiTokens.TOUCH_DP)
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
            if (icon != null) {
                val drawable =
                    resources.getDrawable(iconDrawable(icon), theme).mutate().apply {
                        setTint(textColor)
                    }
                setCompoundDrawablesWithIntrinsicBounds(drawable, null, null, null)
                compoundDrawablePadding = dp(10)
            }
            isClickable = true
            isFocusable = true
            applyButtonRole()
            installPressFeedback()
            setOnClickListener { onClick() }
        }
    }

    private fun isAccessibilityEnabled(): Boolean {
        val expected = ComponentName(this, SlopAccessibilityService::class.java)
        val enabled =
            Settings.Secure.getString(
                contentResolver,
                Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES,
            ) ?: return false
        return enabled.split(':').any { value ->
            ComponentName.unflattenFromString(value) == expected
        }
    }

    private fun addAccessibilitySection() {
        val box = addSection("无障碍服务", "accessibility")
        val running = SlopAccessibilityService.instance != null
        val enabled = isAccessibilityEnabled()
        val status =
            when {
                running -> "已开启"
                enabled -> "正在连接"
                else -> "未开启"
            }
        val statusColor =
            when {
                running -> Palette.SUCCESS
                enabled -> Palette.WARN
                else -> Palette.DANGER
            }
        val statusIcon =
            when {
                running -> "confirm"
                enabled -> "accessibility"
                else -> "close"
            }
        val statusRow =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
        statusRow.addView(
            iconView(statusIcon, statusColor, 24),
            LinearLayout.LayoutParams(
                dp(24),
                dp(24),
            ).apply { marginEnd = dp(8) },
        )
        statusRow.addView(
            textView(status, UiTokens.BODY_SP, statusColor, bold = true),
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
        )
        box.addView(
            statusRow,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ),
        )
        paragraph(box, "只看屏幕、替你点按钮，不上网，也不保存屏幕内容。")
        paragraph(box, "到系统设置的“无障碍”里打开“帮我”。")
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            paragraph(box, "提示受限时，到应用设置里允许受限设置。")
        }
        addFullButton(
            box,
            "无障碍设置",
            primary = true,
            icon = "accessibility",
        ) { openAccessibilitySettings() }
        if (running) {
            addFullButton(
                box,
                "关闭服务",
                primary = false,
                danger = true,
                icon = "close",
            ) { closeAccessibilityService() }
        }
    }

    private fun openAccessibilitySettings() {
        try {
            startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
        } catch (error: RuntimeException) {
            Toast.makeText(
                this,
                "不能打开无障碍设置，请到系统设置里找“无障碍”。",
                Toast.LENGTH_LONG,
            ).show()
        }
    }

    private fun closeAccessibilityService() {
        val service = SlopAccessibilityService.instance
        if (service == null) {
            Toast.makeText(this, "无障碍服务现在没有运行。", Toast.LENGTH_SHORT).show()
            return
        }
        service.disableSelf()
        Toast.makeText(this, "已关闭。回到这里可以重新开启。", Toast.LENGTH_SHORT).show()
        handler.postDelayed({ if (!isFinishing) render() }, 600)
    }

    private fun editText(hint: String, inputType: Int, value: String): EditText =
        EditText(this).apply {
            this.hint = hint
            this.inputType = inputType
            setTextSize(TypedValue.COMPLEX_UNIT_SP, UiTokens.BODY_SP)
            setTextColor(Palette.FG)
            setHintTextColor(Palette.MUTED)
            minimumHeight = dp(UiTokens.TOUCH_DP)
            setBackground(
                roundedDrawable(Palette.CARD, UiTokens.BUTTON_RADIUS_DP, Palette.BORDER, 1),
            )
            setPadding(dp(12), 0, dp(12), 0)
            gravity = Gravity.CENTER_VERTICAL
            isSingleLine = true
            importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO
            if (value.isNotEmpty()) setText(value)
        }

    private fun addContactsSection() {
        val box = addSection("家人", "family")
        paragraph(box, "最多三个。只打开拨号，不读通讯录。")
        val contacts = contactStore.load()
        val nameFields = mutableListOf<EditText>()
        val numberFields = mutableListOf<EditText>()
        for (index in 0 until ContactStore.MAX_CONTACTS) {
            val contact = contacts.getOrNull(index)
            val row =
                LinearLayout(this).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                }
            val name =
                editText(
                    "称呼",
                    InputType.TYPE_CLASS_TEXT,
                    contact?.name.orEmpty(),
                )
            val number =
                editText(
                    "号码",
                    InputType.TYPE_CLASS_PHONE,
                    contact?.number.orEmpty(),
                )
            row.addView(
                name,
                LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
                    marginEnd = dp(UiTokens.GAP_DP)
                },
            )
            row.addView(
                number,
                LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1.25f),
            )
            nameFields += name
            numberFields += number
            box.addView(
                row,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = dp(UiTokens.GAP_DP) },
            )
        }
        addFullButton(box, "保存", primary = true, icon = "confirm") {
            saveContacts(nameFields, numberFields)
        }
    }

    private fun saveContacts(nameFields: List<EditText>, numberFields: List<EditText>) {
        val contacts = mutableListOf<Contact>()
        for (index in 0 until ContactStore.MAX_CONTACTS) {
            val name = nameFields[index].text.toString().trim()
            val number = numberFields[index].text.toString().trim()
            if (name.isEmpty() && number.isEmpty()) continue
            if (name.isEmpty() || number.isEmpty()) {
                Toast.makeText(this, "称呼和号码都要填。", Toast.LENGTH_SHORT).show()
                return
            }
            if (!PHONE_PATTERN.matches(number)) {
                Toast.makeText(this, "号码只能有数字、加号、减号和空格。", Toast.LENGTH_SHORT).show()
                return
            }
            contacts += Contact(name, number)
        }
        contactStore.save(contacts)
        Toast.makeText(this, "已保存。", Toast.LENGTH_SHORT).show()
        render()
    }

    private fun addModulesSection() {
        val box = addSection("模块", "module")
        addFullButton(box, "导入文件", primary = true, icon = "module") { openModulePicker() }
        val installed = store.installed()
        if (installed.isEmpty()) {
            paragraph(box, "还没有模块。")
            return
        }
        for (module in installed) {
            box.addView(
                moduleRow(module),
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { topMargin = dp(UiTokens.GAP_DP) },
            )
        }
    }

    private fun moduleRow(module: InstalledModule): LinearLayout {
        val definition = module.definition
        val box =
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(12), dp(12), dp(12), dp(12))
                background = roundedDrawable(Palette.BG, 12, Palette.BORDER, 1)
            }
        val titleRow =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                minimumHeight = dp(UiTokens.TOUCH_DP)
            }
        val bitmap = module.iconFile?.let { file -> BitmapFactory.decodeFile(file.path) }
        if (bitmap != null) {
            val icon =
                ImageView(this).apply {
                    setImageBitmap(bitmap)
                    scaleType = ImageView.ScaleType.FIT_CENTER
                    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
                }
            titleRow.addView(
                icon,
                LinearLayout.LayoutParams(dp(40), dp(40)).apply { marginEnd = dp(10) },
            )
        }
        val name = definition?.name ?: module.directoryName
        titleRow.addView(
            textView(name, UiTokens.BODY_SP, Palette.FG, bold = true),
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
        )
        val toggle =
            Switch(this).apply {
                text = "启用"
                setTextSize(TypedValue.COMPLEX_UNIT_SP, UiTokens.BODY_SP)
                setTextColor(Palette.FG)
                minimumHeight = dp(UiTokens.TOUCH_DP)
                gravity = Gravity.CENTER_VERTICAL
                isChecked = module.effectiveEnabled
                isEnabled = definition != null
                contentDescription = "启用 $name"
            }
        var suppress = false
        toggle.setOnCheckedChangeListener { button, checked ->
            if (suppress) return@setOnCheckedChangeListener
            if (definition == null) {
                suppress = true
                button.isChecked = false
                suppress = false
                return@setOnCheckedChangeListener
            }
            try {
                store.setEnabled(module, checked)
                SlopAccessibilityService.instance?.onModulesChanged()
                Toast.makeText(
                    this,
                    if (checked) "已启用。" else "已停用。",
                    Toast.LENGTH_SHORT,
                ).show()
            } catch (error: ModuleFileException) {
                suppress = true
                button.isChecked = !checked
                suppress = false
                Toast.makeText(
                    this,
                    error.message ?: "不能修改这个模块。",
                    Toast.LENGTH_LONG,
                ).show()
            }
        }
        titleRow.addView(
            toggle,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { marginStart = dp(8) },
        )
        box.addView(titleRow)
        if (definition != null) {
            paragraph(box, "屏幕 ${definition.screens.size}，动作 ${actionCount(definition)}")
        } else {
            paragraph(box, "这个模块不能用，需要更新。", Palette.DANGER)
            module.errors.firstOrNull()?.let { error ->
                paragraph(box, error.toString())
            }
        }
        val buttonRow =
            LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
            }
        if (definition != null) {
            val viewButton =
                settingsButton("查看", primary = false, danger = false, icon = "eye") {
                    showModuleDetails(definition)
                }
            buttonRow.addView(
                viewButton,
                LinearLayout.LayoutParams(
                    0,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    1f,
                ).apply { marginEnd = dp(UiTokens.GAP_DP) },
            )
        }
        val deleteButton =
            settingsButton("删除", primary = false, danger = true, icon = "close") {
                confirmDeleteModule(module)
            }
        buttonRow.addView(
            deleteButton,
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
        )
        box.addView(
            buttonRow,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(UiTokens.GAP_DP) },
        )
        return box
    }

    private fun actionCount(definition: ModuleDefinition): Int =
        definition.screens.sumOf { screen -> screen.view?.actions?.size ?: 0 }

    private fun showModuleDetails(definition: ModuleDefinition) {
        val text =
            buildString {
                appendLine("名称：${definition.name}")
                appendLine("模块 ID：${definition.id}")
                appendLine("版本：${definition.version}")
                appendLine("作者：${definition.author}")
                appendLine("许可证：${definition.license}")
                appendLine("描述：${definition.description}")
                appendLine("目标应用：${definition.packages.joinToString("，")}")
                appendLine()
                appendLine("屏幕：")
                for (screen in definition.screens) {
                    appendLine("屏幕 ${screen.id}")
                    val view = screen.view
                    if (view == null) {
                        appendLine("  这个屏幕不显示覆盖层")
                        continue
                    }
                    if (view.actions.isEmpty()) {
                        appendLine("  没有动作")
                        continue
                    }
                    for (action in view.actions) {
                        val flags = mutableListOf<String>()
                        if (action.confirm != null) flags += "需要确认"
                        if (action.steps.any { it is Step.Call }) flags += "会打开拨号"
                        if (action.steps.any { it is Step.OpenUri }) flags += "会打开链接"
                        if (action.style == ActionStyle.Danger) flags += "危险动作"
                        val suffix = if (flags.isEmpty()) "" else "：${flags.joinToString("，")}"
                        appendLine("  ${action.label}$suffix")
                    }
                }
            }
        AlertDialog.Builder(this)
            .setTitle("模块内容")
            .setMessage(text)
            .setPositiveButton("关闭", null)
            .show()
    }

    private fun confirmDeleteModule(module: InstalledModule) {
        val name = module.definition?.name ?: module.directoryName
        AlertDialog.Builder(this)
            .setTitle("删除模块")
            .setMessage("删除“$name”吗？")
            .setPositiveButton("删除") { _, _ ->
                try {
                    store.delete(module)
                    SlopAccessibilityService.instance?.onModulesChanged()
                    Toast.makeText(this, "已删除。", Toast.LENGTH_SHORT).show()
                    render()
                } catch (error: ModuleFileException) {
                    showError("删除失败", error.message ?: "不能删除这个模块。")
                }
            }
            .setNegativeButton("取消", null)
            .show()
    }

    // AndroidX is not a dependency, so the platform result API is the only option.
    @Suppress("DEPRECATION")
    private fun openModulePicker() {
        val intent =
            Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "*/*"
            }
        startActivityForResult(intent, REQUEST_OPEN_MODULE)
    }

    // AndroidX is not a dependency, so the platform result API is the only option.
    @Suppress("DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        when (requestCode) {
            REQUEST_OPEN_MODULE -> {
                if (resultCode == RESULT_OK) {
                    val uri = data?.data ?: return
                    importModule(uri)
                }
            }
            REQUEST_EXPORT_FIXTURE -> {
                if (resultCode == RESULT_OK) {
                    val uri = data?.data ?: return
                    writeExport(uri)
                } else {
                    pendingExportJson = null
                }
            }
        }
    }

    private fun importModule(uri: Uri) {
        val bytes =
            try {
                readDocument(uri)
            } catch (error: ModuleFileException) {
                showError("不能导入", error.message ?: "不能打开这个文件。")
                return
            }
        val modulePackage =
            try {
                SlopArchive.read(bytes)
            } catch (error: ModuleFileException) {
                showError("不能导入", error.message ?: "这个模块文件不能用。")
                return
            }
        val installed = store.installed()
        val existing = installed.firstOrNull { it.definition?.id == modulePackage.definition.id }
        val overlapping =
            installed.filter { installedModule ->
                installedModule.effectiveEnabled &&
                    installedModule.definition?.id != modulePackage.definition.id &&
                    installedModule.definition?.packages?.any { name ->
                        name in modulePackage.definition.packages
                    } == true
            }
        val summary = buildImportSummary(modulePackage, existing, overlapping)
        AlertDialog.Builder(this)
            .setTitle("导入模块")
            .setMessage(summary)
            .setPositiveButton("导入并启用") { _, _ -> installModule(modulePackage) }
            .setNegativeButton("取消", null)
            .show()
    }

    private fun readDocument(uri: Uri): ByteArray {
        val input =
            contentResolver.openInputStream(uri)
                ?: throw ModuleFileException("不能打开这个文件。")
        try {
            return input.use { stream ->
                val output = ByteArrayOutputStream()
                val buffer = ByteArray(8192)
                var total = 0
                while (true) {
                    val read = stream.read(buffer)
                    if (read < 0) break
                    total += read
                    if (total > MAX_DOCUMENT_BYTES) throw ModuleFileException("文件太大了。")
                    output.write(buffer, 0, read)
                }
                output.toByteArray()
            }
        } catch (error: IOException) {
            throw ModuleFileException("不能读取这个文件。")
        }
    }

    private fun buildImportSummary(
        modulePackage: ParsedModulePackage,
        existing: InstalledModule?,
        overlapping: List<InstalledModule>,
    ): String {
        val definition = modulePackage.definition
        val actions = definition.screens.flatMap { screen -> screen.view?.actions ?: emptyList() }
        val confirmCount = actions.count { action -> action.confirm != null }
        val callCount = actions.count { action -> action.steps.any { it is Step.Call } }
        val uriCount = actions.count { action -> action.steps.any { it is Step.OpenUri } }
        return buildString {
            if (existing != null) {
                appendLine("将替换已安装的同一个模块。")
                appendLine()
            }
            if (overlapping.isNotEmpty()) {
                appendLine("注意：另一个已启用的模块也声明了这些包。")
                appendLine()
            }
            appendLine("名称：${definition.name}")
            appendLine("模块 ID：${definition.id}")
            appendLine("版本：${definition.version}")
            appendLine("作者：${definition.author}")
            appendLine("许可证：${definition.license}")
            appendLine("描述：${definition.description}")
            appendLine("目标应用：${definition.packages.joinToString("，")}")
            appendLine("屏幕 ${definition.screens.size} 个，动作 ${actions.size} 个")
            appendLine(
                "会用到的动作：需要确认 $confirmCount 个，打开拨号 $callCount 个，打开链接 $uriCount 个",
            )
            if (modulePackage.warnings.isNotEmpty()) {
                appendLine()
                appendLine(
                    "校验提醒：${modulePackage.warnings.joinToString("；") { it.toString() }}",
                )
            }
        }.trimEnd()
    }

    private fun installModule(modulePackage: ParsedModulePackage) {
        try {
            store.install(modulePackage)
            SlopAccessibilityService.instance?.onModulesChanged()
            Toast.makeText(this, "已导入并启用。", Toast.LENGTH_SHORT).show()
            render()
        } catch (error: ModuleFileException) {
            showError("导入失败", error.message ?: "不能保存这个模块。")
        }
    }

    private fun addInspectorSection() {
        val box = addSection("开发", "code")
        val devMode = Prefs.devMode(this)
        val toggle =
            Switch(this).apply {
                text = "开发模式"
                setTextSize(TypedValue.COMPLEX_UNIT_SP, UiTokens.BODY_SP)
                setTextColor(Palette.FG)
                minimumHeight = dp(UiTokens.TOUCH_DP)
                gravity = Gravity.CENTER_VERTICAL
                isChecked = devMode
                contentDescription = "开发模式"
            }
        toggle.setOnCheckedChangeListener { _, checked ->
            Prefs.shared(this)
                .edit()
                .putBoolean(Prefs.KEY_DEV_MODE, checked)
                .apply()
            if (!checked) SlopAccessibilityService.instance?.clearInspectorSnapshot()
            Toast.makeText(
                this,
                if (checked) {
                    "开发模式已开启。打开目标 App，再回到这里查看。"
                } else {
                    "开发模式已关闭。"
                },
                Toast.LENGTH_LONG,
            ).show()
            render()
        }
        box.addView(toggle)
        paragraph(
            box,
            "只把最近一次抓到的屏幕结构留在内存。",
        )
        if (!devMode) return
        paragraph(box, "导出前检查内容，不要把账号信息发给别人。")
        val service = SlopAccessibilityService.instance
        if (service == null) {
            paragraph(box, "无障碍服务未开启。")
            return
        }
        val snapshot = service.inspectorSnapshot()
        if (snapshot == null) {
            paragraph(box, "还没有快照。先到目标 App，再回来。")
            return
        }
        paragraph(box, "快照：${snapshot.packageName}，${snapshot.nodeCount} 个节点")
        addFullButton(box, "查看 JSON", primary = false) { showJsonDialog(snapshot.json) }
        addFullButton(box, "复制 JSON", primary = false) { copyJson(snapshot.json) }
        addFullButton(box, "导出 JSON", primary = false) { exportJson(snapshot.json) }
    }

    private fun showJsonDialog(json: String) {
        val text =
            TextView(this).apply {
                typeface = Typeface.MONOSPACE
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
                setTextColor(Palette.FG)
                this.text = json
                setTextIsSelectable(true)
                setPadding(dp(16), dp(12), dp(16), dp(12))
            }
        val inner =
            ScrollView(this).apply {
                addView(
                    text,
                    FrameLayout.LayoutParams(
                        FrameLayout.LayoutParams.MATCH_PARENT,
                        FrameLayout.LayoutParams.WRAP_CONTENT,
                    ),
                )
            }
        val container = FrameLayout(this)
        val height = (resources.displayMetrics.heightPixels * 0.55).toInt()
        container.addView(
            inner,
            FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, height),
        )
        AlertDialog.Builder(this)
            .setTitle("屏幕结构")
            .setView(container)
            .setPositiveButton("关闭", null)
            .show()
    }

    private fun copyJson(json: String) {
        val clipboard = getSystemService(ClipboardManager::class.java)
        if (clipboard == null) {
            Toast.makeText(this, "不能使用剪贴板。", Toast.LENGTH_SHORT).show()
            return
        }
        clipboard.setPrimaryClip(ClipData.newPlainText("屏幕结构", json))
        Toast.makeText(this, "已复制。", Toast.LENGTH_SHORT).show()
    }

    // AndroidX is not a dependency, so the platform result API is the only option.
    @Suppress("DEPRECATION")
    private fun exportJson(json: String) {
        pendingExportJson = json
        val name = "screen-structure-${System.currentTimeMillis()}.json"
        val intent =
            Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "application/json"
                putExtra(Intent.EXTRA_TITLE, name)
            }
        startActivityForResult(intent, REQUEST_EXPORT_FIXTURE)
    }

    private fun writeExport(uri: Uri) {
        val json = pendingExportJson
        pendingExportJson = null
        if (json == null) return
        try {
            val output =
                contentResolver.openOutputStream(uri)
                    ?: throw IOException("cannot open the document")
            output.use { stream -> stream.write(json.toByteArray(Charsets.UTF_8)) }
            Toast.makeText(this, "已导出。", Toast.LENGTH_SHORT).show()
        } catch (error: IOException) {
            Toast.makeText(this, "导出失败。", Toast.LENGTH_LONG).show()
        }
    }

    private fun addAboutSection() {
        val box = addSection("关于", "info")
        paragraph(
            box,
            "没有网络权限。不保存截图，不写操作日志。",
            Palette.FG,
        )
        paragraph(
            box,
            "只在声明过的页面出现。密码页、银行、支付和应用商店自动收起，只留“家人”。",
        )
        paragraph(box, "部分图标来自 Google Material Icons，许可证为 Apache 2.0。")
        paragraph(box, "版本：${BuildConfig.VERSION_NAME}")
    }

    private fun showError(title: String, message: String) {
        AlertDialog.Builder(this)
            .setTitle(title)
            .setMessage(message)
            .setPositiveButton("知道了", null)
            .show()
    }
}
