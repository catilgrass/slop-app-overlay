package com.catilgrass.slopovl.engine

import java.io.IOException
import java.io.StringReader
import javax.xml.parsers.DocumentBuilderFactory
import javax.xml.parsers.ParserConfigurationException
import org.w3c.dom.Document
import org.w3c.dom.Element
import org.w3c.dom.Node
import org.xml.sax.ErrorHandler
import org.xml.sax.InputSource
import org.xml.sax.SAXException
import org.xml.sax.SAXParseException

internal sealed interface UiSubtitle {
    data class Literal(val text: String) : UiSubtitle

    data class Reference(val dataId: String) : UiSubtitle
}

internal data class UiMetric(
    val id: String,
    val label: String,
    val valueRef: String,
    val unit: String,
    val precision: Int,
    val tone: Tone,
    val progress: UiProgress?,
)

internal data class UiProgress(val currentRef: String, val totalRef: String)

internal data class UiAction(
    val id: String,
    val label: String,
    val icon: String,
    val style: ActionStyle,
    val hue: Int?,
    val confirm: ConfirmDefinition?,
)

internal data class UiScreen(
    val id: String,
    val title: String,
    val subtitle: UiSubtitle?,
    val metrics: List<UiMetric>,
    val actions: List<UiAction>,
    val layout: Layout,
)

private data class UiHeader(val title: String, val subtitle: UiSubtitle?)

internal fun uiScreenPath(id: String): String = "ui.xml screen[$id]"

/** Reads and validates the XML interface file without executing any code. */
internal class UiParser(private val diagnostics: Diagnostics) {
    fun parse(source: String): Map<String, UiScreen>? {
        if (source.isBlank()) {
            error("ui.xml", "ui file is empty")
            return null
        }
        if (source.codePointCount(0, source.length) > MAX_MODULE_CODE_POINTS) {
            error("ui.xml", "ui file is larger than $MAX_MODULE_CODE_POINTS characters")
            return null
        }
        if (source.contains("<!DOCTYPE") || source.contains("<!ENTITY")) {
            error("ui.xml", "DOCTYPE and entity declarations are not allowed")
            return null
        }
        val document = loadDocument(source) ?: return null
        val root = document.documentElement
        if (root == null || root.tagName != "ui") {
            error("ui.xml", "root element must be <ui>")
            return null
        }
        checkAttributes(root, emptySet(), "ui.xml")
        val screens = LinkedHashMap<String, UiScreen>()
        childElements(root, "ui.xml").forEachIndexed { index, element ->
            if (element.tagName != "screen") {
                error("ui.xml.${element.tagName}", "unknown element; expected <screen>")
            } else {
                val screen = parseScreen(element, index)
                if (screen != null && screen.id.isNotEmpty()) {
                    if (screens.containsKey(screen.id)) {
                        error(uiScreenPath(screen.id), "duplicate screen id")
                    } else {
                        screens[screen.id] = screen
                    }
                }
            }
        }
        return screens
    }

    private fun loadDocument(source: String): Document? {
        val factory = DocumentBuilderFactory.newInstance()
        try {
            factory.isNamespaceAware = false
            factory.isExpandEntityReferences = false
        } catch (error: ParserConfigurationException) {
            error("ui.xml", "cannot configure the XML parser")
            return null
        }
        setFeature(factory, javax.xml.XMLConstants.FEATURE_SECURE_PROCESSING, true)
        setFeature(factory, "http://apache.org/xml/features/disallow-doctype-decl", true)
        setFeature(factory, "http://xml.org/sax/features/external-general-entities", false)
        setFeature(factory, "http://xml.org/sax/features/external-parameter-entities", false)
        val builder =
            try {
                factory.newDocumentBuilder()
            } catch (error: ParserConfigurationException) {
                error("ui.xml", "cannot create the XML parser")
                return null
            }
        builder.setEntityResolver { _, _ -> throw SAXException("external entities are not allowed") }
        builder.setErrorHandler(
            object : ErrorHandler {
                override fun warning(exception: SAXParseException) {
                    // XML warnings do not affect module validity.
                }

                override fun error(exception: SAXParseException) {
                    throw exception
                }

                override fun fatalError(exception: SAXParseException) {
                    throw exception
                }
            },
        )
        return try {
            builder.parse(InputSource(StringReader(source)))
        } catch (error: SAXException) {
            error("ui.xml", "invalid XML: ${error.message}")
            null
        } catch (error: IOException) {
            error("ui.xml", "cannot read ui file: ${error.message}")
            null
        }
    }

    private fun setFeature(factory: DocumentBuilderFactory, name: String, value: Boolean) {
        try {
            factory.setFeature(name, value)
        } catch (error: ParserConfigurationException) {
            // Android XML parsers can omit optional JAXP features; DOCTYPE is rejected above.
        }
    }

    private fun parseScreen(element: Element, index: Int): UiScreen? {
        val preliminaryPath = "ui.xml screen[$index]"
        val id = requiredAttribute(element, "id", preliminaryPath)
        val path = if (id == null) preliminaryPath else uiScreenPath(id)
        checkAttributes(element, setOf("id"), path)
        var header: UiHeader? = null
        var metrics: List<UiMetric>? = null
        var actions: List<UiAction>? = null
        var layout = Layout.List
        for (child in childElements(element, path)) {
            when (child.tagName) {
                "header" -> {
                    if (header != null || metrics != null || actions != null) {
                        error("$path.header", "header must be the first and only header")
                    } else {
                        header = parseHeader(child, "$path.header")
                    }
                }
                "metrics" -> {
                    if (header == null) {
                        error("$path.metrics", "metrics must appear after the header")
                    }
                    if (metrics != null || actions != null) {
                        error("$path.metrics", "metrics must appear before actions and only once")
                    } else {
                        metrics = parseMetrics(child, "$path.metrics")
                    }
                }
                "actions" -> {
                    if (header == null) {
                        error("$path.actions", "actions must appear after the header")
                    }
                    if (actions != null) {
                        error("$path.actions", "actions must appear only once")
                    } else {
                        val parsed = parseActions(child, "$path.actions")
                        actions = parsed.first
                        layout = parsed.second
                    }
                }
                else -> error("$path.${child.tagName}", "unknown element")
            }
        }
        if (header == null) error("$path.header", "is required")
        return UiScreen(
            id = id.orEmpty(),
            title = header?.title.orEmpty(),
            subtitle = header?.subtitle,
            metrics = metrics.orEmpty(),
            actions = actions.orEmpty(),
            layout = layout,
        )
    }

    private fun parseHeader(element: Element, path: String): UiHeader {
        checkAttributes(element, setOf("title", "subtitle", "subtitleRef"), path)
        for (child in childElements(element, path)) {
            error("$path.${child.tagName}", "header must not contain elements")
        }
        val title = requiredAttribute(element, "title", path).orEmpty()
        checkLength(title, MAX_TITLE_CHARS, "$path.title", "title")
        val subtitle = optionalAttribute(element, "subtitle", path)
        val subtitleRef = optionalAttribute(element, "subtitleRef", path)
        if (subtitle != null && subtitleRef != null) {
            error("$path.subtitle", "subtitle and subtitleRef cannot be combined")
        }
        if (subtitle != null) {
            checkLength(subtitle, MAX_SUBTITLE_CHARS, "$path.subtitle", "subtitle")
        }
        val source =
            when {
                subtitleRef != null -> UiSubtitle.Reference(subtitleRef)
                subtitle != null -> UiSubtitle.Literal(subtitle)
                else -> null
            }
        return UiHeader(title, source)
    }

    private fun parseMetrics(element: Element, path: String): List<UiMetric> {
        checkAttributes(element, emptySet(), path)
        val children = childElements(element, path)
        if (children.isEmpty()) error(path, "metrics must contain at least one metric")
        if (children.size > MAX_METRICS) {
            error(path, "at most $MAX_METRICS metrics")
        }
        val metrics = mutableListOf<UiMetric>()
        val ids = mutableSetOf<String>()
        children.forEachIndexed { index, child ->
            val metricPath = "$path[$index]"
            if (child.tagName != "metric") {
                error("$metricPath", "unknown element; expected <metric>")
            } else {
                val metric = parseMetric(child, metricPath)
                if (metric.id.isNotEmpty() && !ids.add(metric.id)) {
                    error("$metricPath.id", "duplicate metric id `${metric.id}`")
                }
                metrics += metric
            }
        }
        return metrics
    }

    private fun parseMetric(element: Element, path: String): UiMetric {
        checkAttributes(
            element,
            setOf("id", "label", "valueRef", "unit", "precision", "tone"),
            path,
        )
        var progress: UiProgress? = null
        for (child in childElements(element, path)) {
            if (child.tagName != "progress") {
                error("$path.${child.tagName}", "unknown element; expected <progress>")
            } else if (progress != null) {
                error("$path.progress", "at most one progress element")
            } else {
                progress = parseProgress(child, "$path.progress")
            }
        }
        val id = requiredAttribute(element, "id", path).orEmpty()
        val label = requiredAttribute(element, "label", path).orEmpty()
        val valueRef = requiredAttribute(element, "valueRef", path).orEmpty()
        val unit = requiredAttribute(element, "unit", path).orEmpty()
        val precision =
            intAttribute(element, "precision", path, required = true, min = 0, max = 2) ?: 0
        val tone = parseTone(element, path)
        return UiMetric(id, label, valueRef, unit, precision, tone, progress)
    }

    private fun parseProgress(element: Element, path: String): UiProgress {
        checkAttributes(element, setOf("currentRef", "totalRef"), path)
        for (child in childElements(element, path)) {
            error("$path.${child.tagName}", "progress must not contain elements")
        }
        val currentRef = requiredAttribute(element, "currentRef", path).orEmpty()
        val totalRef = requiredAttribute(element, "totalRef", path).orEmpty()
        return UiProgress(currentRef, totalRef)
    }

    private fun parseActions(element: Element, path: String): Pair<List<UiAction>, Layout> {
        checkAttributes(element, setOf("layout"), path)
        val layout = parseLayout(element, path)
        val children = childElements(element, path)
        if (children.isEmpty()) error(path, "actions must contain at least one action")
        val limit =
            when (layout) {
                Layout.List -> MAX_LIST_ACTIONS
                Layout.Grid -> MAX_GRID_ACTIONS
                Layout.Pager -> MAX_PAGER_ACTIONS
            }
        if (children.size > limit) {
            error(path, "at most $limit actions in ${layout.name.lowercase()} layout")
        }
        val actions = mutableListOf<UiAction>()
        val ids = mutableSetOf<String>()
        children.forEachIndexed { index, child ->
            val actionPath = "$path[$index]"
            if (child.tagName != "action") {
                error("$actionPath", "unknown element; expected <action>")
            } else {
                val action = parseAction(child, actionPath)
                if (action.id.isNotEmpty() && !ids.add(action.id)) {
                    error("$actionPath.id", "duplicate action id `${action.id}`")
                }
                actions += action
            }
        }
        return actions to layout
    }

    private fun parseAction(element: Element, path: String): UiAction {
        checkAttributes(element, setOf("id", "label", "icon", "style", "hue"), path)
        var confirm: ConfirmDefinition? = null
        for (child in childElements(element, path)) {
            if (child.tagName != "confirm") {
                error("$path.${child.tagName}", "unknown element; expected <confirm>")
            } else if (confirm != null) {
                error("$path.confirm", "at most one confirm block")
            } else {
                confirm = parseConfirm(child, "$path.confirm")
            }
        }
        val id = requiredAttribute(element, "id", path).orEmpty()
        val label = requiredAttribute(element, "label", path).orEmpty()
        checkLength(label, MAX_ACTION_LABEL_CHARS, "$path.label", "label")
        val icon = requiredAttribute(element, "icon", path).orEmpty()
        if (icon.isNotEmpty() && icon !in SUPPORTED_ICONS) {
            error("$path.icon", "unknown icon `$icon`")
        }
        val style = parseStyle(element, path)
        val hue = intAttribute(element, "hue", path, required = false, min = 0, max = 359)
        if (style == ActionStyle.Danger && confirm == null) {
            error("$path.confirm", "a danger action needs a confirm block")
        }
        return UiAction(id, label, icon, style, hue, confirm)
    }

    private fun parseConfirm(element: Element, path: String): ConfirmDefinition {
        checkAttributes(element, setOf("title", "body", "ok", "cancel"), path)
        for (child in childElements(element, path)) {
            error("$path.${child.tagName}", "confirm must not contain elements")
        }
        val title = requiredAttribute(element, "title", path).orEmpty()
        val body = requiredAttribute(element, "body", path).orEmpty()
        val ok = requiredAttribute(element, "ok", path).orEmpty()
        val cancel = requiredAttribute(element, "cancel", path).orEmpty()
        return ConfirmDefinition(title, body, ok, cancel)
    }

    private fun parseLayout(element: Element, path: String): Layout {
        if (!element.hasAttribute("layout")) return Layout.List
        return when (element.getAttribute("layout")) {
            "list" -> Layout.List
            "grid" -> Layout.Grid
            "pager" -> Layout.Pager
            else -> {
                error("$path.layout", "must be `list`, `grid` or `pager`")
                Layout.List
            }
        }
    }

    private fun parseTone(element: Element, path: String): Tone {
        if (!element.hasAttribute("tone")) return Tone.Normal
        return when (element.getAttribute("tone")) {
            "normal" -> Tone.Normal
            "ok" -> Tone.Ok
            "warn" -> Tone.Warn
            "danger" -> Tone.Danger
            else -> {
                error("$path.tone", "must be normal, ok, warn or danger")
                Tone.Normal
            }
        }
    }

    private fun parseStyle(element: Element, path: String): ActionStyle {
        if (!element.hasAttribute("style")) return ActionStyle.Normal
        return when (element.getAttribute("style")) {
            "normal" -> ActionStyle.Normal
            "primary" -> ActionStyle.Primary
            "danger" -> ActionStyle.Danger
            else -> {
                error("$path.style", "must be normal, primary or danger")
                ActionStyle.Normal
            }
        }
    }

    private fun checkAttributes(element: Element, allowed: Set<String>, path: String) {
        val attributes = element.attributes
        for (index in 0 until attributes.length) {
            val name = attributes.item(index).nodeName
            if (name !in allowed) {
                error("$path.$name", "unknown attribute")
            }
        }
    }

    private fun childElements(element: Element, path: String): List<Element> {
        val result = mutableListOf<Element>()
        val children = element.childNodes
        for (index in 0 until children.length) {
            val child = children.item(index)
            when (child.nodeType) {
                Node.ELEMENT_NODE -> result += child as Element
                Node.TEXT_NODE, Node.CDATA_SECTION_NODE -> {
                    if (!child.nodeValue.isNullOrBlank()) {
                        error(path, "must not contain text")
                    }
                }
                Node.COMMENT_NODE, Node.PROCESSING_INSTRUCTION_NODE -> {}
            }
        }
        return result
    }

    private fun requiredAttribute(element: Element, name: String, path: String): String? {
        if (!element.hasAttribute(name)) {
            error("$path.$name", "is required")
            return null
        }
        val value = element.getAttribute(name)
        if (value.isBlank()) {
            error("$path.$name", "must not be empty")
            return null
        }
        return value
    }

    private fun optionalAttribute(element: Element, name: String, path: String): String? {
        if (!element.hasAttribute(name)) return null
        val value = element.getAttribute(name)
        if (value.isBlank()) {
            error("$path.$name", "must not be empty")
            return null
        }
        return value
    }

    private fun intAttribute(
        element: Element,
        name: String,
        path: String,
        required: Boolean,
        min: Int?,
        max: Int?,
    ): Int? {
        if (!element.hasAttribute(name)) {
            if (required) error("$path.$name", "is required")
            return null
        }
        val raw = element.getAttribute(name).trim()
        val value = raw.toIntOrNull()
        if (value == null) {
            error("$path.$name", "must be an integer")
            return null
        }
        if (min != null && value < min) {
            error("$path.$name", "must be at least $min")
            return null
        }
        if (max != null && value > max) {
            error("$path.$name", "must be at most $max")
            return null
        }
        return value
    }

    private fun checkLength(text: String, max: Int, path: String, label: String) {
        if (text.codePointCount(0, text.length) > max) {
            error(path, "$label must be at most $max characters")
        }
    }

    private fun error(path: String, message: String) {
        diagnostics.error(path, message)
    }
}
