package com.catilgrass.slopovl.engine

import java.math.BigDecimal
import java.util.Locale

private val NUMBER_PATTERN = Regex("-?\\d+(?:\\.\\d+)?")

/** Renders and acts for one parsed module. */
class ModuleRunner(val module: ModuleDefinition) {
    /** Returns the first screen whose state and match rules accept this snapshot. */
    fun match(screen: ScreenModel, state: State): ScreenDefinition? {
        if (screen.isSensitive) return null
        return module.screens.firstOrNull { definition ->
            definition.whenState.all { (key, expected) ->
                val actual = state[key]
                actual != null && stateValuesEqual(actual, expected)
            } && definition.match.matches(screen)
        }
    }

    /** Renders the current screen, or null when no screen matches. */
    fun render(screen: ScreenModel, state: State): RenderResult? {
        val definition = match(screen, state) ?: return null
        val view = definition.view ?: return RenderResult(definition.id, null)
        val index = NodeIndex(screen)
        val metrics = view.metrics.mapNotNull { metric -> renderMetric(metric, index) }
        val subtitle = view.subtitle?.let { source -> resolveSubtitle(source, index) }
        val actions =
            view.actions.map { action ->
                RenderAction(action.id, action.label, action.icon, action.style, action.hue)
            }
        return RenderResult(
            definition.id,
            RenderView(view.title, subtitle, metrics, actions, view.layout),
        )
    }

    /** Returns the confirmation, steps and next state for an action, or null when it is not current. */
    fun act(screen: ScreenModel, actionId: String, state: State): ActResult? {
        val definition = match(screen, state) ?: return null
        val action = definition.view?.actions?.firstOrNull { it.id == actionId } ?: return null
        val nextState = LinkedHashMap(state).apply { putAll(action.state) }
        if (stateBytes(nextState) > MAX_STATE_BYTES) {
            throw ProtocolException("state is larger than $MAX_STATE_BYTES bytes")
        }
        return ActResult(action.confirm, action.steps, nextState)
    }
}

private val ScreenModel.isSensitive: Boolean
    get() = secure || nodes.any { it.password }

private fun stateValuesEqual(actual: Any, expected: Any): Boolean =
    if (actual is Number && expected is Number) {
        actual.toDouble() == expected.toDouble()
    } else {
        actual == expected
    }

private sealed interface ResolvedValue {
    data class Text(val text: String) : ResolvedValue

    data class Number(val number: Double) : ResolvedValue
}

private fun renderMetric(metric: MetricDefinition, index: NodeIndex): RenderMetric? {
    val resolved = resolveValue(metric.value, index) ?: return null
    val value =
        when (resolved) {
            is ResolvedValue.Text -> resolved.text
            is ResolvedValue.Number -> formatNumber(resolved.number, metric.precision)
        }
    val progress =
        metric.progress?.let { definition ->
            val current = (resolveValue(definition.current, index) as? ResolvedValue.Number)?.number
            val total = (resolveValue(definition.total, index) as? ResolvedValue.Number)?.number
            if (current != null && total != null && total > 0.0) {
                RenderProgress(current, total)
            } else {
                null
            }
        }
    return RenderMetric(
        id = metric.id,
        label = metric.label,
        value = value,
        unit = metric.unit,
        precision = metric.precision,
        tone = metric.tone,
        progress = progress,
    )
}

private fun resolveSubtitle(source: ValueSource, index: NodeIndex): String? =
    when (val resolved = resolveValue(source, index)) {
        null -> null
        is ResolvedValue.Text -> resolved.text
        is ResolvedValue.Number -> formatDefaultNumber(resolved.number)
    }

private fun resolveValue(source: ValueSource, index: NodeIndex): ResolvedValue? =
    when (source) {
        is ValueSource.Literal -> {
            when (val value = source.value) {
                is String -> if (value.isBlank()) null else ResolvedValue.Text(value)
                is Number ->
                    value
                        .toDouble()
                        .takeIf { it.isFinite() }
                        ?.let { ResolvedValue.Number(it) }
                else -> null
            }
        }
        is ValueSource.Extract -> {
            val text = source.selector.find(index)?.text ?: return null
            when (source.parse) {
                ParseMode.Text ->
                    text.trim().takeIf { it.isNotEmpty() }?.let { ResolvedValue.Text(it) }
                ParseMode.Number ->
                    NUMBER_PATTERN
                        .find(text)
                        ?.value
                        ?.toDoubleOrNull()
                        ?.takeIf { it.isFinite() }
                        ?.let { ResolvedValue.Number(it) }
            }
        }
    }

private fun formatNumber(value: Double, precision: Int): String =
    String.format(Locale.US, "%.${precision}f", value)

private fun formatDefaultNumber(value: Double): String {
    if (value == value.toLong().toDouble() && kotlin.math.abs(value) <= 9_007_199_254_740_992.0) {
        return value.toLong().toString()
    }
    return BigDecimal.valueOf(value).stripTrailingZeros().toPlainString()
}
