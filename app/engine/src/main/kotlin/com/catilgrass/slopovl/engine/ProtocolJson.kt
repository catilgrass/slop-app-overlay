package com.catilgrass.slopovl.engine

import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

/** Serializes flow state as a JSON object with sorted keys. */
fun stateToJson(state: State): JSONObject {
    val json = JSONObject()
    for ((key, value) in state.toSortedMap()) {
        json.put(key, scalarToJson(value))
    }
    return json
}

/** Parses a flat state object from JSON. */
fun stateFromJson(json: JSONObject): State {
    val result = LinkedHashMap<String, Any>()
    val keys = json.keys()
    while (keys.hasNext()) {
        val key = keys.next()
        val value = json.get(key)
        result[key] =
            when (value) {
                is String, is Boolean -> value
                is Int, is Long, is Double -> value
                is Number -> value.toDouble()
                else -> throw ProtocolException("state values must be strings, numbers or booleans")
            }
    }
    return result
}

/** Returns the UTF-8 byte length of the serialized state. */
fun stateBytes(state: State): Int = stateToJson(state).toString().toByteArray(Charsets.UTF_8).size

/** Serializes a screen snapshot. */
fun screenModelToJson(model: ScreenModel): JSONObject {
    val json = JSONObject()
    json.put("api", model.api)
    json.put("package", model.packageName)
    json.put("activity", model.activity)
    json.put("windowTitle", model.windowTitle)
    json.put("secure", model.secure)
    json.put("width", model.width)
    json.put("height", model.height)
    val nodes = JSONArray()
    for (node in model.nodes) nodes.put(screenNodeToJson(node))
    json.put("nodes", nodes)
    return json
}

/** Serializes a screen snapshot as pretty JSON for inspection. */
fun screenModelToJsonString(model: ScreenModel, indent: Int = 2): String =
    if (indent > 0) {
        screenModelToJson(model).toString(indent)
    } else {
        screenModelToJson(model).toString()
    }

/** Serializes one node of a screen snapshot. */
fun screenNodeToJson(node: ScreenNode): JSONObject {
    val json = JSONObject()
    json.put("id", node.id)
    json.put("parentId", node.parentId ?: JSONObject.NULL)
    json.put("text", node.text ?: JSONObject.NULL)
    json.put("desc", node.desc ?: JSONObject.NULL)
    json.put("hint", node.hint ?: JSONObject.NULL)
    json.put("cls", node.cls)
    json.put("viewId", node.viewId ?: JSONObject.NULL)
    val bounds = JSONArray()
    for (value in node.bounds) bounds.put(value)
    json.put("bounds", bounds)
    json.put("clickable", node.clickable)
    json.put("enabled", node.enabled)
    json.put("editable", node.editable)
    json.put("password", node.password)
    return json
}

/** Parses a screen snapshot from JSON and checks its structural invariants. */
fun parseScreenModel(text: String): ScreenModel {
    val json =
        try {
            JSONObject(text)
        } catch (error: JSONException) {
            throw ProtocolException("screen snapshot is not valid JSON: ${error.message}")
        }
    val api = json.requiredInt("api", "screen")
    if (api != PROTOCOL_API) throw ProtocolException("unsupported screen api $api")
    val packageName = json.requiredString("package", "screen")
    val activity = json.requiredString("activity", "screen")
    val windowTitle = json.requiredString("windowTitle", "screen")
    val secure = json.requiredBoolean("secure", "screen")
    val width = json.requiredInt("width", "screen")
    val height = json.requiredInt("height", "screen")
    if (width <= 0 || height <= 0) {
        throw ProtocolException("screen width and height must be positive")
    }
    val nodeArray = json.requiredArray("nodes", "screen")
    val nodes = ArrayList<ScreenNode>(nodeArray.length())
    for (index in 0 until nodeArray.length()) {
        val value = nodeArray.get(index)
        if (value !is JSONObject) {
            throw ProtocolException("screen.nodes[$index] must be an object")
        }
        nodes += parseScreenNode(value, "screen.nodes[$index]")
    }
    validateScreenNodes(nodes, secure)
    return ScreenModel(api, packageName, activity, windowTitle, secure, width, height, nodes)
}

/** Serializes a render result. */
fun renderResultToJson(result: RenderResult): JSONObject {
    val json = JSONObject()
    json.put("matched", result.matched)
    json.put("view", result.view?.let { renderViewToJson(it) } ?: JSONObject.NULL)
    return json
}

/** Serializes a rendered view. */
fun renderViewToJson(view: RenderView): JSONObject {
    val json = JSONObject()
    json.put("title", view.title)
    view.subtitle?.let { json.put("subtitle", it) }
    json.put("layout", layoutName(view.layout))
    val metrics = JSONArray()
    for (metric in view.metrics) metrics.put(renderMetricToJson(metric))
    json.put("metrics", metrics)
    val actions = JSONArray()
    for (action in view.actions) actions.put(renderActionToJson(action))
    json.put("actions", actions)
    return json
}

/** Serializes a resolved metric card. */
fun renderMetricToJson(metric: RenderMetric): JSONObject {
    val json = JSONObject()
    json.put("id", metric.id)
    json.put("label", metric.label)
    json.put("value", metric.value)
    json.put("unit", metric.unit)
    json.put("precision", metric.precision)
    json.put("tone", toneName(metric.tone))
    metric.progress?.let { progress ->
        val value = JSONObject()
        value.put("current", progress.current)
        value.put("total", progress.total)
        json.put("progress", value)
    }
    return json
}

/** Serializes a resolved action button. */
fun renderActionToJson(action: RenderAction): JSONObject {
    val json = JSONObject()
    json.put("id", action.id)
    json.put("label", action.label)
    json.put("icon", action.icon)
    json.put("style", styleName(action.style))
    action.hue?.let { json.put("hue", it) }
    return json
}

/** Serializes an action result. */
fun actResultToJson(result: ActResult): JSONObject {
    val json = JSONObject()
    result.confirm?.let { json.put("confirm", confirmToJson(it)) }
    val steps = JSONArray()
    for (step in result.steps) steps.put(stepToJson(step))
    json.put("steps", steps)
    json.put("state", stateToJson(result.state))
    return json
}

/** Serializes a confirmation block. */
fun confirmToJson(confirm: ConfirmDefinition): JSONObject {
    val json = JSONObject()
    json.put("title", confirm.title)
    json.put("body", confirm.body)
    json.put("ok", confirm.ok)
    json.put("cancel", confirm.cancel)
    return json
}

/** Serializes a step in the host wire format. */
fun stepToJson(step: Step): JSONObject =
    when (step) {
        is Step.Click -> {
            val json = JSONObject()
            json.put("op", "click")
            json.put("select", selectorToJson(step.selector))
            json
        }
        is Step.Tap -> {
            val json = JSONObject()
            json.put("op", "tap")
            when {
                step.selector != null -> json.put("select", selectorToJson(step.selector))
                step.point != null -> json.put("point", JSONArray().put(step.point.x).put(step.point.y))
                else -> throw ProtocolException("tap needs a selector or a point")
            }
            json
        }
        Step.Back -> JSONObject().put("op", "back")
        is Step.Wait -> {
            val json = JSONObject()
            json.put("op", "wait")
            json.put("ms", step.ms)
            json
        }
        is Step.WaitFor -> {
            val json = JSONObject()
            json.put("op", "waitFor")
            json.put("select", selectorToJson(step.selector))
            json.put("timeout", step.timeout)
            json
        }
        is Step.Scroll -> {
            val json = JSONObject()
            json.put("op", "scroll")
            json.put("select", selectorToJson(step.selector))
            json.put("direction", if (step.direction == ScrollDirection.Up) "up" else "down")
            json
        }
        is Step.Call -> {
            val json = JSONObject()
            json.put("op", "call")
            json.put("number", step.number)
            json
        }
        is Step.OpenUri -> {
            val json = JSONObject()
            json.put("op", "openUri")
            json.put("uri", step.uri)
            json
        }
    }

/** Serializes a selector; only set fields appear. */
fun selectorToJson(selector: Selector): JSONObject {
    val json = JSONObject()
    selector.text?.let { json.put("text", it) }
    selector.textContains?.let { json.put("textContains", it) }
    selector.notTextContains?.let { json.put("notTextContains", it) }
    selector.desc?.let { json.put("desc", it) }
    selector.descContains?.let { json.put("descContains", it) }
    selector.viewId?.let { json.put("viewId", it) }
    selector.cls?.let { json.put("cls", it) }
    selector.clickable?.let { json.put("clickable", it) }
    selector.enabled?.let { json.put("enabled", it) }
    selector.parent?.let { json.put("parent", selectorToJson(it)) }
    selector.within?.let { json.put("within", selectorToJson(it)) }
    selector.cardWith?.let { json.put("cardWith", selectorToJson(it)) }
    if (selector.index != 0) json.put("index", selector.index)
    return json
}

/** Returns the JSON name of a layout. */
fun layoutName(layout: Layout): String =
    when (layout) {
        Layout.List -> "list"
        Layout.Grid -> "grid"
        Layout.Pager -> "pager"
    }

/** Returns the JSON name of a tone. */
fun toneName(tone: Tone): String =
    when (tone) {
        Tone.Normal -> "normal"
        Tone.Ok -> "ok"
        Tone.Warn -> "warn"
        Tone.Danger -> "danger"
    }

/** Returns the JSON name of an action style. */
fun styleName(style: ActionStyle): String =
    when (style) {
        ActionStyle.Normal -> "normal"
        ActionStyle.Primary -> "primary"
        ActionStyle.Danger -> "danger"
    }

private fun scalarToJson(value: Any): Any =
    when (value) {
        is String, is Boolean -> value
        is Int, is Long, is Double -> value
        else -> throw ProtocolException("state values must be strings, numbers or booleans")
    }

private fun parseScreenNode(json: JSONObject, path: String): ScreenNode {
    val id = json.requiredString("id", path)
    val parentId = json.nullableString("parentId", path)
    val text = json.nullableString("text", path)
    val desc = json.nullableString("desc", path)
    val hint = json.nullableString("hint", path)
    val cls = json.requiredString("cls", path)
    val viewId = json.nullableString("viewId", path)
    val boundsArray = json.requiredArray("bounds", path)
    if (boundsArray.length() != 4) throw ProtocolException("$path.bounds must have four numbers")
    val bounds =
        (0 until 4).map { index ->
            intValue(boundsArray.get(index), "$path.bounds[$index]")
        }
    return ScreenNode(
        id = id,
        parentId = parentId,
        text = text,
        desc = desc,
        hint = hint,
        cls = cls,
        viewId = viewId,
        bounds = bounds,
        clickable = json.requiredBoolean("clickable", path),
        enabled = json.requiredBoolean("enabled", path),
        editable = json.requiredBoolean("editable", path),
        password = json.requiredBoolean("password", path),
    )
}

private fun validateScreenNodes(nodes: List<ScreenNode>, secure: Boolean) {
    val indexById = HashMap<String, Int>()
    nodes.forEachIndexed { index, node ->
        val previous = indexById.put(node.id, index)
        if (previous != null) throw ProtocolException("nodes[$index].id duplicates `${node.id}`")
    }
    nodes.forEachIndexed { index, node ->
        val parentId = node.parentId ?: return@forEachIndexed
        val parentIndex =
            indexById[parentId]
                ?: throw ProtocolException("nodes[$index].parentId references unknown node `$parentId`")
        if (parentIndex >= index) {
            throw ProtocolException("nodes[$index].parentId must point to an earlier node")
        }
    }
    val hasPassword = nodes.any { it.password }
    if (hasPassword && !secure) {
        throw ProtocolException("secure must be true when a password node is present")
    }
    nodes.forEachIndexed { index, node ->
        if (node.password && (!node.text.isNullOrEmpty() || !node.desc.isNullOrEmpty())) {
            throw ProtocolException("nodes[$index] must clear text and desc for password nodes")
        }
    }
}

private fun JSONObject.requiredString(key: String, path: String): String {
    if (!has(key) || isNull(key)) throw ProtocolException("$path.$key is required")
    val value = get(key)
    if (value !is String) throw ProtocolException("$path.$key must be a string")
    return value
}

private fun JSONObject.nullableString(key: String, path: String): String? {
    if (!has(key) || isNull(key)) return null
    val value = get(key)
    if (value !is String) throw ProtocolException("$path.$key must be a string or null")
    return value
}

private fun JSONObject.requiredBoolean(key: String, path: String): Boolean {
    if (!has(key) || isNull(key)) throw ProtocolException("$path.$key is required")
    val value = get(key)
    if (value !is Boolean) throw ProtocolException("$path.$key must be a boolean")
    return value
}

private fun JSONObject.requiredInt(key: String, path: String): Int {
    if (!has(key) || isNull(key)) throw ProtocolException("$path.$key is required")
    return intValue(get(key), "$path.$key")
}

private fun JSONObject.requiredArray(key: String, path: String): JSONArray {
    if (!has(key) || isNull(key)) throw ProtocolException("$path.$key is required")
    val value = get(key)
    if (value !is JSONArray) throw ProtocolException("$path.$key must be an array")
    return value
}

private fun intValue(value: Any?, path: String): Int =
    when (value) {
        is Int -> value
        is Long ->
            if (value in Int.MIN_VALUE..Int.MAX_VALUE) {
                value.toInt()
            } else {
                throw ProtocolException("$path is out of range")
            }
        else -> throw ProtocolException("$path must be an integer")
    }
