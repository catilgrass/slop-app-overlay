package com.catilgrass.slopovl.engine

import org.yaml.snakeyaml.LoaderOptions
import org.yaml.snakeyaml.Yaml
import org.yaml.snakeyaml.constructor.SafeConstructor
import org.yaml.snakeyaml.error.YAMLException

private const val MAX_MODULE_CODE_POINTS = 262_144
private const val MAX_SELECTOR_DEPTH = 6
private val MODULE_ID_PATTERN = Regex("^[A-Za-z0-9][A-Za-z0-9_-]*(\\.[A-Za-z0-9_-]+)*$")
private val CALL_NUMBER_PATTERN = Regex("^[0-9+*#\\- ]{3,32}$")

private val MODULE_KEYS =
    setOf("id", "name", "version", "api", "packages", "author", "license", "description", "screens")
private val SCREEN_KEYS = setOf("id", "match", "whenState", "view")
private val MATCH_KEYS =
    setOf(
        "text",
        "textContains",
        "desc",
        "descContains",
        "viewId",
        "cls",
        "clickable",
        "notTextContains",
        "allTextContains",
        "anyTextContains",
    )
private val SELECTOR_KEYS =
    setOf(
        "text",
        "textContains",
        "notTextContains",
        "desc",
        "descContains",
        "viewId",
        "cls",
        "clickable",
        "enabled",
        "parent",
        "within",
        "cardWith",
        "index",
    )
private val VIEW_KEYS = setOf("title", "subtitle", "metrics", "actions", "layout")
private val METRIC_KEYS = setOf("id", "label", "value", "unit", "precision", "tone", "progress")
private val PROGRESS_KEYS = setOf("current", "total")
private val EXTRACT_KEYS = setOf("select", "parse")
private val ACTION_KEYS = setOf("id", "label", "icon", "style", "confirm", "steps", "state")
private val CONFIRM_KEYS = setOf("title", "body", "ok", "cancel")

/** Parses and validates a module YAML document without running any code. */
object ModuleParser {
    /** Parses `yaml` and returns the module plus every error and warning found. */
    fun parse(yaml: String): ModuleParseResult {
        val diagnostics = Diagnostics()
        val root = loadDocument(yaml, diagnostics)
        val module =
            if (root == null) {
                null
            } else {
                ModuleBuilder(diagnostics).build(root)
            }
        return ModuleParseResult(
            module = module?.takeIf { diagnostics.errors.isEmpty() },
            errors = diagnostics.errors.toList(),
            warnings = diagnostics.warnings.toList(),
        )
    }

    private fun loadDocument(yaml: String, diagnostics: Diagnostics): Map<*, *>? {
        if (yaml.isBlank()) {
            diagnostics.error("", "module file is empty")
            return null
        }
        if (yaml.codePointCount(0, yaml.length) > MAX_MODULE_CODE_POINTS) {
            diagnostics.error("", "module file is larger than $MAX_MODULE_CODE_POINTS characters")
            return null
        }
        val options =
            LoaderOptions().apply {
                isAllowDuplicateKeys = false
                isWarnOnDuplicateKeys = false
                maxAliasesForCollections = 10
                nestingDepthLimit = 32
                codePointLimit = MAX_MODULE_CODE_POINTS
            }
        val document =
            try {
                Yaml(SafeConstructor(options)).load<Any?>(yaml)
            } catch (error: YAMLException) {
                diagnostics.error("", "invalid YAML: ${error.message}")
                return null
            }
        if (document !is Map<*, *>) {
            diagnostics.error("", "module must be a mapping")
            return null
        }
        return document
    }
}

private class Diagnostics {
    val errors = mutableListOf<Diagnostic>()
    val warnings = mutableListOf<Diagnostic>()

    fun error(path: String, message: String) {
        errors += Diagnostic(path, message)
    }

    fun warning(path: String, message: String) {
        warnings += Diagnostic(path, message)
    }
}

private class ModuleBuilder(private val diagnostics: Diagnostics) {
    fun build(root: Map<*, *>): ModuleDefinition {
        checkKeys(root, MODULE_KEYS, "")
        val id = requiredString(root, "id", "") ?: ""
        if (id.isNotEmpty() && !MODULE_ID_PATTERN.matches(id)) {
            error("id", "must use letters, digits, underscores, hyphens and single dots")
        }
        val name = requiredString(root, "name", "") ?: ""
        val version = requiredString(root, "version", "") ?: ""
        val apiValue = intField(root, "api", "", required = true)
        val api = apiValue ?: PROTOCOL_API
        if (apiValue != null && apiValue != PROTOCOL_API) {
            error("api", "unsupported api $apiValue; this host supports $PROTOCOL_API")
        }
        val packages = stringList(root, "packages", "", required = true) ?: emptyList()
        val author = requiredString(root, "author", "") ?: ""
        val license = requiredString(root, "license", "") ?: ""
        val description = requiredString(root, "description", "") ?: ""
        val screens = screensField(root)

        val seen = mutableSetOf<String>()
        screens.forEachIndexed { index, screen ->
            if (screen.id.isNotEmpty() && !seen.add(screen.id)) {
                error("screens[$index].id", "duplicate screen id `${screen.id}`")
            }
        }
        val stateKeys =
            screens
                .flatMap { screen -> screen.view?.actions?.flatMap { it.state.keys } ?: emptyList() }
                .toSet()
        screens.forEachIndexed { index, screen ->
            for (key in screen.whenState.keys) {
                if (key !in stateKeys) {
                    warning(
                        "screens[$index].whenState.$key",
                        "state key `$key` is never set by an action",
                    )
                }
            }
        }

        return ModuleDefinition(
            id = id,
            name = name,
            version = version,
            api = api,
            packages = packages,
            author = author,
            license = license,
            description = description,
            screens = screens,
        )
    }

    private fun screensField(root: Map<*, *>): List<ScreenDefinition> {
        if (!root.containsKey("screens") || root["screens"] == null) {
            error("screens", "is required")
            return emptyList()
        }
        val raw = root["screens"]
        if (raw !is List<*>) {
            error("screens", "must be a list")
            return emptyList()
        }
        if (raw.isEmpty()) {
            error("screens", "must contain at least one screen")
            return emptyList()
        }
        return raw.mapIndexedNotNull { index, item -> screen(item, "screens[$index]") }
    }

    private fun screen(value: Any?, path: String): ScreenDefinition? {
        if (value !is Map<*, *>) {
            error(path, "screen must be a mapping")
            return null
        }
        checkKeys(value, SCREEN_KEYS, path)
        val id = requiredString(value, "id", path) ?: ""
        val match =
            if (!value.containsKey("match") || value["match"] == null) {
                error("$path.match", "is required")
                ScreenMatch()
            } else {
                screenMatch(value["match"], "$path.match")
            }
        val whenState = stateMap(value, "whenState", path)
        val view =
            if (value.containsKey("view") && value["view"] != null) {
                viewDefinition(value["view"], "$path.view")
            } else {
                null
            }
        return ScreenDefinition(id, match, whenState, view)
    }

    private fun screenMatch(value: Any?, path: String): ScreenMatch {
        if (value !is Map<*, *>) {
            error(path, "match must be a mapping")
            return ScreenMatch()
        }
        if (value.isEmpty()) error(path, "match must contain at least one field")
        checkKeys(value, MATCH_KEYS, path)
        val match =
            ScreenMatch(
                text = optionalString(value, "text", path),
                textContains = optionalString(value, "textContains", path),
                desc = optionalString(value, "desc", path),
                descContains = optionalString(value, "descContains", path),
                viewId = optionalString(value, "viewId", path),
                cls = optionalString(value, "cls", path),
                clickable = optionalBoolean(value, "clickable", path),
                notTextContains = optionalString(value, "notTextContains", path),
                allTextContains = stringList(value, "allTextContains", path, required = false),
                anyTextContains = stringList(value, "anyTextContains", path, required = false),
            )
        val positive =
            match.text != null ||
                match.textContains != null ||
                match.desc != null ||
                match.descContains != null ||
                match.viewId != null ||
                match.cls != null ||
                match.clickable != null ||
                match.allTextContains != null ||
                match.anyTextContains != null
        if (!positive && value.isNotEmpty()) {
            warning(path, "has no positive field; it matches pages that merely lack the forbidden text")
        }
        return match
    }

    private fun viewDefinition(value: Any?, path: String): ViewDefinition? {
        if (value == null) return null
        if (value !is Map<*, *>) {
            error(path, "view must be a mapping or null")
            return null
        }
        checkKeys(value, VIEW_KEYS, path)
        val title = requiredString(value, "title", path) ?: ""
        checkLength(title, MAX_TITLE_CHARS, "$path.title", "title")
        val subtitle = subtitleSource(value, path)
        val layout = layoutField(value, path)
        val metrics = metricsField(value, path)
        val actions = actionsField(value, path, layout)
        return ViewDefinition(title, subtitle, metrics, actions, layout)
    }

    private fun subtitleSource(value: Map<*, *>, path: String): ValueSource? {
        if (!value.containsKey("subtitle") || value["subtitle"] == null) return null
        val raw = value["subtitle"]
        if (raw is String) {
            if (raw.isBlank()) {
                error("$path.subtitle", "must not be empty")
                return null
            }
            checkLength(raw, MAX_SUBTITLE_CHARS, "$path.subtitle", "subtitle")
            return ValueSource.Literal(raw)
        }
        if (raw is Map<*, *>) return extractSource(raw, "$path.subtitle")
        error("$path.subtitle", "must be a string or an extract mapping")
        return null
    }

    private fun layoutField(value: Map<*, *>, path: String): Layout =
        when (val raw = value["layout"]) {
            null, "list" -> Layout.List
            "grid" -> Layout.Grid
            else -> {
                error("$path.layout", "must be `list` or `grid`")
                Layout.List
            }
        }

    private fun metricsField(view: Map<*, *>, path: String): List<MetricDefinition> {
        if (!view.containsKey("metrics") || view["metrics"] == null) return emptyList()
        val raw = view["metrics"]
        if (raw !is List<*>) {
            error("$path.metrics", "must be a list")
            return emptyList()
        }
        if (raw.size > MAX_METRICS) error("$path.metrics", "at most $MAX_METRICS metrics")
        val metrics = mutableListOf<MetricDefinition>()
        val ids = mutableSetOf<String>()
        raw.forEachIndexed { index, item ->
            val metric = metricDefinition(item, "$path.metrics[$index]") ?: return@forEachIndexed
            if (metric.id.isNotEmpty() && !ids.add(metric.id)) {
                error("$path.metrics[$index].id", "duplicate metric id `${metric.id}`")
            }
            metrics += metric
        }
        return metrics
    }

    private fun metricDefinition(value: Any?, path: String): MetricDefinition? {
        if (value !is Map<*, *>) {
            error(path, "metric must be a mapping")
            return null
        }
        checkKeys(value, METRIC_KEYS, path)
        val id = requiredString(value, "id", path) ?: ""
        val label = requiredString(value, "label", path) ?: ""
        val valueSource = requiredValueSource(value, "value", path)
        val unit = requiredString(value, "unit", path) ?: ""
        val precision = intField(value, "precision", path, required = true, min = 0, max = 2) ?: 0
        val tone = toneField(value, path)
        val progress = progressField(value, path)
        return MetricDefinition(id, label, valueSource, unit, precision, tone, progress)
    }

    private fun toneField(value: Map<*, *>, path: String): Tone =
        when (val raw = value["tone"]) {
            null, "normal" -> Tone.Normal
            "ok" -> Tone.Ok
            "warn" -> Tone.Warn
            "danger" -> Tone.Danger
            else -> {
                error("$path.tone", "must be normal, ok, warn or danger")
                Tone.Normal
            }
        }

    private fun progressField(metric: Map<*, *>, path: String): ProgressDefinition? {
        if (!metric.containsKey("progress") || metric["progress"] == null) return null
        val raw = metric["progress"]
        if (raw !is Map<*, *>) {
            error("$path.progress", "must be a mapping")
            return null
        }
        checkKeys(raw, PROGRESS_KEYS, "$path.progress")
        val current = requiredValueSource(raw, "current", "$path.progress")
        val total = requiredValueSource(raw, "total", "$path.progress")
        if (!isNumericSource(current)) {
            error("$path.progress.current", "must be a number or a number extract")
        }
        if (!isNumericSource(total)) {
            error("$path.progress.total", "must be a number or a number extract")
        }
        return ProgressDefinition(current, total)
    }

    private fun isNumericSource(source: ValueSource): Boolean =
        when (source) {
            is ValueSource.Literal -> source.value is Number
            is ValueSource.Extract -> source.parse == ParseMode.Number
        }

    private fun requiredValueSource(value: Map<*, *>, key: String, path: String): ValueSource {
        val source = valueSource(value, key, path)
        if (source == null && (!value.containsKey(key) || value[key] == null)) {
            error("$path.$key", "is required")
        }
        return source ?: ValueSource.Literal("")
    }

    private fun valueSource(value: Map<*, *>, key: String, path: String): ValueSource? {
        if (!value.containsKey(key) || value[key] == null) return null
        val raw = value[key]
        return when (raw) {
            is String -> {
                if (raw.isBlank()) {
                    error("$path.$key", "must not be empty")
                    null
                } else {
                    ValueSource.Literal(raw)
                }
            }
            is Number -> {
                val number = numberLiteral(raw, "$path.$key")
                if (number == null) null else ValueSource.Literal(number)
            }
            is Map<*, *> -> extractSource(raw, "$path.$key")
            else -> {
                error("$path.$key", "must be a string, a number or an extract mapping")
                null
            }
        }
    }

    private fun extractSource(value: Map<*, *>, path: String): ValueSource? {
        checkKeys(value, setOf("extract"), path)
        val inner = value["extract"]
        if (inner == null) {
            error("$path.extract", "is required")
            return null
        }
        if (inner !is Map<*, *>) {
            error("$path.extract", "must be a mapping")
            return null
        }
        val innerPath = "$path.extract"
        checkKeys(inner, EXTRACT_KEYS, innerPath)
        val selectValue = inner["select"]
        val selector =
            if (selectValue == null) {
                error("$innerPath.select", "is required")
                null
            } else {
                selector(selectValue, "$innerPath.select", 0)
            }
        val parse =
            when (val raw = inner["parse"]) {
                "number" -> ParseMode.Number
                "text" -> ParseMode.Text
                null -> {
                    error("$innerPath.parse", "is required")
                    null
                }
                else -> {
                    error("$innerPath.parse", "must be `number` or `text`")
                    null
                }
            }
        if (selector == null || parse == null) return null
        return ValueSource.Extract(selector, parse)
    }

    private fun actionsField(view: Map<*, *>, path: String, layout: Layout): List<ActionDefinition> {
        if (!view.containsKey("actions") || view["actions"] == null) return emptyList()
        val raw = view["actions"]
        if (raw !is List<*>) {
            error("$path.actions", "must be a list")
            return emptyList()
        }
        val limit = if (layout == Layout.Grid) MAX_GRID_ACTIONS else MAX_LIST_ACTIONS
        if (raw.size > limit) {
            error("$path.actions", "at most $limit actions in ${layout.name.lowercase()} layout")
        }
        val actions = mutableListOf<ActionDefinition>()
        val ids = mutableSetOf<String>()
        raw.forEachIndexed { index, item ->
            val action = actionDefinition(item, "$path.actions[$index]") ?: return@forEachIndexed
            if (action.id.isNotEmpty() && !ids.add(action.id)) {
                error("$path.actions[$index].id", "duplicate action id `${action.id}`")
            }
            actions += action
        }
        return actions
    }

    private fun actionDefinition(value: Any?, path: String): ActionDefinition? {
        if (value !is Map<*, *>) {
            error(path, "action must be a mapping")
            return null
        }
        checkKeys(value, ACTION_KEYS, path)
        val id = requiredString(value, "id", path) ?: ""
        val label = requiredString(value, "label", path) ?: ""
        checkLength(label, MAX_ACTION_LABEL_CHARS, "$path.label", "label")
        val icon = requiredString(value, "icon", path) ?: ""
        if (icon.isNotEmpty() && icon !in SUPPORTED_ICONS) {
            error("$path.icon", "unknown icon `$icon`")
        }
        val style = actionStyle(value, path)
        val confirm = confirmField(value, path)
        val steps = stepsField(value, path)
        val state = stateMap(value, "state", path)
        if (state.isNotEmpty() && stateBytes(state) > MAX_STATE_BYTES) {
            error("$path.state", "state is larger than $MAX_STATE_BYTES bytes")
        }
        if (style == ActionStyle.Danger && confirm == null) {
            error("$path.confirm", "a danger action needs a confirm block")
        }
        if (confirm == null && steps.any { it is Step.OpenUri }) {
            error("$path.steps", "openUri needs a confirm block")
        }
        return ActionDefinition(id, label, icon, style, confirm, steps, state)
    }

    private fun actionStyle(value: Map<*, *>, path: String): ActionStyle =
        when (val raw = value["style"]) {
            null, "normal" -> ActionStyle.Normal
            "primary" -> ActionStyle.Primary
            "danger" -> ActionStyle.Danger
            else -> {
                error("$path.style", "must be normal, primary or danger")
                ActionStyle.Normal
            }
        }

    private fun confirmField(value: Map<*, *>, path: String): ConfirmDefinition? {
        if (!value.containsKey("confirm") || value["confirm"] == null) return null
        val raw = value["confirm"]
        if (raw !is Map<*, *>) {
            error("$path.confirm", "must be a mapping")
            return null
        }
        checkKeys(raw, CONFIRM_KEYS, "$path.confirm")
        val title = requiredString(raw, "title", "$path.confirm") ?: ""
        val body = requiredString(raw, "body", "$path.confirm") ?: ""
        val ok = requiredString(raw, "ok", "$path.confirm") ?: ""
        val cancel = requiredString(raw, "cancel", "$path.confirm") ?: ""
        return ConfirmDefinition(title, body, ok, cancel)
    }

    private fun stepsField(value: Map<*, *>, path: String): List<Step> {
        if (!value.containsKey("steps") || value["steps"] == null) return emptyList()
        val raw = value["steps"]
        if (raw !is List<*>) {
            error("$path.steps", "must be a list")
            return emptyList()
        }
        if (raw.size > MAX_STEPS) {
            error("$path.steps", "at most $MAX_STEPS steps")
        }
        val steps = mutableListOf<Step>()
        raw.forEachIndexed { index, item ->
            val stepPath = "$path.steps[$index]"
            val step = step(item, stepPath) ?: return@forEachIndexed
            if ((step is Step.Call || step is Step.OpenUri) && index != raw.lastIndex) {
                error(stepPath, "call and openUri are terminal and must be the last step")
            }
            steps += step
        }
        return steps
    }

    private fun step(value: Any?, path: String): Step? {
        if (value is String) {
            if (value == "back") return Step.Back
            error(path, "unknown step `$value`; write operations as mappings except `back`")
            return null
        }
        if (value !is Map<*, *>) {
            error(path, "step must be a mapping with one operation")
            return null
        }
        if (value.size != 1) {
            error(path, "step must contain exactly one operation")
            return null
        }
        val entry = value.entries.first()
        val operation = entry.key
        if (operation !is String) {
            error(path, "operation name must be a string")
            return null
        }
        val argument = entry.value
        return when (operation) {
            "click" -> {
                val selector = selector(argument, "$path.click", 0) ?: return null
                Step.Click(selector)
            }
            "tap" -> tapStep(argument, path)
            "back" -> {
                if (argument != null) {
                    error("$path.back", "back takes no value")
                    null
                } else {
                    Step.Back
                }
            }
            "wait" -> {
                val ms = intLiteral(argument, "$path.wait") ?: return null
                if (ms !in 0..MAX_WAIT_MS) {
                    error("$path.wait", "must be between 0 and $MAX_WAIT_MS ms")
                    return null
                }
                Step.Wait(ms)
            }
            "waitFor" -> waitForStep(argument, path)
            "scroll" -> scrollStep(argument, path)
            "call" -> callStep(argument, path)
            "openUri" -> openUriStep(argument, path)
            else -> {
                error(path, "unknown step operation `$operation`")
                null
            }
        }
    }

    private fun tapStep(argument: Any?, path: String): Step? {
        if (argument !is Map<*, *>) {
            error("$path.tap", "tap needs a selector mapping or a point")
            return null
        }
        if (argument.containsKey("point")) {
            if (argument.size != 1) {
                error("$path.tap", "point cannot be combined with selector fields")
                return null
            }
            val point = argument["point"]
            if (point !is List<*> || point.size != 2) {
                error("$path.tap.point", "must be [x, y]")
                return null
            }
            val x = coordinate(point[0], "$path.tap.point[0]") ?: return null
            val y = coordinate(point[1], "$path.tap.point[1]") ?: return null
            warning("$path.tap.point", "point taps depend on screen size; prefer a selector")
            return Step.Tap(selector = null, point = TapPoint(x, y))
        }
        val selector = selector(argument, "$path.tap", 0) ?: return null
        return Step.Tap(selector, null)
    }

    private fun waitForStep(argument: Any?, path: String): Step? {
        if (argument !is Map<*, *>) {
            error("$path.waitFor", "waitFor needs a selector mapping")
            return null
        }
        val timeout = timeoutField(argument, "$path.waitFor")
        val selectMap = argument.filterKeys { it != "timeout" }
        val selector = selector(selectMap, "$path.waitFor", 0) ?: return null
        return Step.WaitFor(selector, timeout)
    }

    private fun scrollStep(argument: Any?, path: String): Step? {
        if (argument !is Map<*, *>) {
            error("$path.scroll", "scroll needs a selector mapping and a direction")
            return null
        }
        val direction =
            when (val raw = argument["direction"]) {
                "up" -> ScrollDirection.Up
                "down" -> ScrollDirection.Down
                null -> {
                    error("$path.scroll.direction", "is required")
                    null
                }
                else -> {
                    error("$path.scroll.direction", "must be `up` or `down`")
                    null
                }
            }
        val selectMap = argument.filterKeys { it != "direction" }
        val selector = selector(selectMap, "$path.scroll", 0)
        if (selector == null || direction == null) return null
        return Step.Scroll(selector, direction)
    }

    private fun callStep(argument: Any?, path: String): Step? {
        if (argument !is String) {
            error("$path.call", "call needs a string number")
            return null
        }
        if (!CALL_NUMBER_PATTERN.matches(argument)) {
            error("$path.call", "number must contain 3 to 32 digits, spaces or + * # -")
            return null
        }
        return Step.Call(argument)
    }

    private fun openUriStep(argument: Any?, path: String): Step? {
        if (argument !is String) {
            error("$path.openUri", "openUri needs a string URI")
            return null
        }
        val scheme = argument.substringBefore(':', missingDelimiterValue = "").lowercase()
        if (scheme !in setOf("https", "tel", "sms")) {
            error("$path.openUri", "only https, tel and sms URIs are allowed")
            return null
        }
        if (argument.length <= scheme.length + 1) {
            error("$path.openUri", "URI is empty after its scheme")
            return null
        }
        if (argument.any { it.isWhitespace() || Character.isISOControl(it) }) {
            error("$path.openUri", "URI must not contain whitespace or control characters")
            return null
        }
        return Step.OpenUri(argument)
    }

    private fun timeoutField(map: Map<*, *>, path: String): Int {
        if (!map.containsKey("timeout")) return DEFAULT_WAIT_FOR_MS
        val raw = map["timeout"]
        if (raw == null) {
            error("$path.timeout", "must be an integer")
            return DEFAULT_WAIT_FOR_MS
        }
        val value = intLiteral(raw, "$path.timeout") ?: return DEFAULT_WAIT_FOR_MS
        if (value !in 1..MAX_WAIT_FOR_MS) {
            error("$path.timeout", "must be between 1 and $MAX_WAIT_FOR_MS ms")
            return DEFAULT_WAIT_FOR_MS
        }
        return value
    }

    private fun selector(value: Any?, path: String, depth: Int): Selector? {
        if (depth > MAX_SELECTOR_DEPTH) {
            error(path, "selector nesting is deeper than $MAX_SELECTOR_DEPTH")
            return null
        }
        if (value !is Map<*, *>) {
            error(path, "selector must be a mapping")
            return null
        }
        if (value.isEmpty()) {
            error(path, "selector must not be empty")
            return null
        }
        checkKeys(value, SELECTOR_KEYS, path)
        val text = optionalString(value, "text", path)
        val textContains = optionalString(value, "textContains", path)
        val notTextContains = optionalString(value, "notTextContains", path)
        val desc = optionalString(value, "desc", path)
        val descContains = optionalString(value, "descContains", path)
        val viewId = optionalString(value, "viewId", path)
        val cls = optionalString(value, "cls", path)
        val clickable = optionalBoolean(value, "clickable", path)
        val enabled = optionalBoolean(value, "enabled", path)
        if (enabled == false) {
            warning("$path.enabled", "selectors only match enabled nodes; enabled: false never matches")
        }
        val parent = nestedSelector(value, "parent", path, depth)
        val within = nestedSelector(value, "within", path, depth)
        val cardWith = nestedSelector(value, "cardWith", path, depth)
        val indexValue = intField(value, "index", path, required = false, min = 0)
        if (depth > 0 && indexValue != null) {
            warning("$path.index", "index is ignored in nested selectors")
        }
        if (
            value.keys.none {
                it is String && it in SELECTOR_KEYS && it != "index" && it != "notTextContains"
            }
        ) {
            error(path, "selector needs at least one matching field")
        }
        return Selector(
            text = text,
            textContains = textContains,
            notTextContains = notTextContains,
            desc = desc,
            descContains = descContains,
            viewId = viewId,
            cls = cls,
            clickable = clickable,
            enabled = enabled,
            parent = parent,
            within = within,
            cardWith = cardWith,
            index = indexValue ?: 0,
        )
    }

    private fun nestedSelector(map: Map<*, *>, key: String, path: String, depth: Int): Selector? {
        if (!map.containsKey(key)) return null
        val raw = map[key]
        if (raw == null) {
            error("$path.$key", "must be a selector mapping")
            return null
        }
        return selector(raw, "$path.$key", depth + 1)
    }

    private fun stateMap(map: Map<*, *>, key: String, path: String): State {
        if (!map.containsKey(key) || map[key] == null) return emptyMap()
        val raw = map[key]
        if (raw !is Map<*, *>) {
            error("$path.$key", "must be a mapping")
            return emptyMap()
        }
        val result = LinkedHashMap<String, Any>()
        for ((stateKey, stateValue) in raw) {
            if (stateKey !is String || stateKey.isBlank()) {
                error("$path.$key", "state keys must be non-empty strings")
                continue
            }
            when (stateValue) {
                null -> error("$path.$key.$stateKey", "state values must be strings, numbers or booleans")
                is String, is Boolean -> result[stateKey] = stateValue
                is Int, is Long -> result[stateKey] = stateValue
                is Double ->
                    if (stateValue.isFinite()) {
                        result[stateKey] = stateValue
                    } else {
                        error("$path.$key.$stateKey", "state numbers must be finite")
                    }
                else -> error("$path.$key.$stateKey", "state values must be strings, numbers or booleans")
            }
        }
        return result
    }

    private fun checkKeys(map: Map<*, *>, allowed: Set<String>, path: String) {
        for (key in map.keys) {
            if (key !is String) {
                error(path, "keys must be strings")
            } else if (key !in allowed) {
                error(join(path, key), "unknown field")
            }
        }
    }

    private fun requiredString(map: Map<*, *>, key: String, path: String): String? {
        if (!map.containsKey(key) || map[key] == null) {
            error(join(path, key), "is required")
            return null
        }
        return optionalString(map, key, path)
    }

    private fun optionalString(map: Map<*, *>, key: String, path: String): String? {
        if (!map.containsKey(key)) return null
        val raw = map[key]
        if (raw !is String) {
            error(join(path, key), "must be a string")
            return null
        }
        if (raw.isBlank()) {
            error(join(path, key), "must not be empty")
            return null
        }
        return raw
    }

    private fun optionalBoolean(map: Map<*, *>, key: String, path: String): Boolean? {
        if (!map.containsKey(key)) return null
        val raw = map[key]
        if (raw !is Boolean) {
            error(join(path, key), "must be a boolean")
            return null
        }
        return raw
    }

    private fun stringList(map: Map<*, *>, key: String, path: String, required: Boolean): List<String>? {
        if (!map.containsKey(key) || map[key] == null) {
            if (required) error(join(path, key), "is required")
            return null
        }
        val raw = map[key]
        if (raw !is List<*>) {
            error(join(path, key), "must be a list of strings")
            return null
        }
        if (raw.isEmpty()) {
            error(join(path, key), "must not be empty")
            return null
        }
        val result = mutableListOf<String>()
        raw.forEachIndexed { index, item ->
            if (item !is String || item.isBlank()) {
                error("${join(path, key)}[$index]", "must be a non-empty string")
            } else {
                result += item
            }
        }
        return result
    }

    private fun intField(
        map: Map<*, *>,
        key: String,
        path: String,
        required: Boolean,
        min: Int? = null,
        max: Int? = null,
    ): Int? {
        if (!map.containsKey(key) || map[key] == null) {
            if (required) error(join(path, key), "is required")
            return null
        }
        val value = intLiteral(map[key], join(path, key)) ?: return null
        if (min != null && value < min) {
            error(join(path, key), "must be at least $min")
            return null
        }
        if (max != null && value > max) {
            error(join(path, key), "must be at most $max")
            return null
        }
        return value
    }

    private fun intLiteral(raw: Any?, path: String): Int? {
        val value =
            when (raw) {
                is Int -> raw
                is Long -> if (raw in Int.MIN_VALUE..Int.MAX_VALUE) raw.toInt() else null
                else -> null
            }
        if (value == null) error(path, "must be an integer")
        return value
    }

    private fun coordinate(raw: Any?, path: String): Int? {
        val value = intLiteral(raw, path) ?: return null
        if (value < 0) {
            error(path, "must not be negative")
            return null
        }
        return value
    }

    private fun numberLiteral(raw: Number, path: String): Number? {
        val number =
            when (raw) {
                is Int -> raw
                is Long -> raw
                is Double -> if (raw.isFinite()) raw else null
                else -> null
            }
        if (number == null) {
            error(path, "must be a finite number")
            return null
        }
        return number
    }

    private fun checkLength(text: String, max: Int, path: String, label: String) {
        if (text.codePointCount(0, text.length) > max) {
            error(path, "$label must be at most $max characters")
        }
    }

    private fun error(path: String, message: String) {
        diagnostics.error(path, message)
    }

    private fun warning(path: String, message: String) {
        diagnostics.warning(path, message)
    }
}

private fun join(path: String, key: String): String = if (path.isEmpty()) key else "$path.$key"
