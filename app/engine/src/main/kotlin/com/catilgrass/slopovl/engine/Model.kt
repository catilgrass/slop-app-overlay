package com.catilgrass.slopovl.engine

/** Protocol version accepted by this engine. */
const val PROTOCOL_API: Int = 1

/** Maximum serialized flow state size in UTF-8 bytes. */
const val MAX_STATE_BYTES: Int = 2048

/** Maximum number of steps one action may declare. */
const val MAX_STEPS: Int = 12

/** Maximum title length in Unicode code points. */
const val MAX_TITLE_CHARS: Int = 16

/** Maximum subtitle length in Unicode code points. */
const val MAX_SUBTITLE_CHARS: Int = 24

/** Maximum action label length in Unicode code points. */
const val MAX_ACTION_LABEL_CHARS: Int = 12

/** Maximum number of metric cards one view may show. */
const val MAX_METRICS: Int = 4

/** Maximum number of actions in the default list layout. */
const val MAX_LIST_ACTIONS: Int = 3

/** Maximum number of actions in the grid layout. */
const val MAX_GRID_ACTIONS: Int = 6

/** Maximum number of actions in the pager layout. */
const val MAX_PAGER_ACTIONS: Int = 3

/** Longest allowed wait step in milliseconds. */
const val MAX_WAIT_MS: Int = 5000

/** Default waitFor timeout in milliseconds. */
const val DEFAULT_WAIT_FOR_MS: Int = 3000

/** Longest allowed waitFor timeout in milliseconds. */
const val MAX_WAIT_FOR_MS: Int = 10000

/** Icon names the host can render. */
val SUPPORTED_ICONS: Set<String> =
    setOf("phone", "chat", "bolt", "home", "back", "close", "family", "confirm", "help")

/** Flow state is a flat map of scalar values kept only in memory. */
typealias State = Map<String, Any>

/** Raised when a screen snapshot, module or result breaks the protocol. */
open class ProtocolException(message: String) : RuntimeException(message)

/** One validation message for a module source file. */
data class Diagnostic(val path: String, val message: String) {
    override fun toString(): String = if (path.isEmpty()) message else "$path: $message"
}

/** Outcome of parsing and validating a module document. */
data class ModuleParseResult(
    val module: ModuleDefinition?,
    val errors: List<Diagnostic>,
    val warnings: List<Diagnostic>,
) {
    /** True when the module parsed with no errors. */
    val isValid: Boolean
        get() = module != null && errors.isEmpty()
}

/** A parsed module declaration. */
data class ModuleDefinition(
    val id: String,
    val name: String,
    val version: String,
    val api: Int,
    val packages: List<String>,
    val author: String,
    val license: String,
    val description: String,
    val home: String,
    val screens: List<ScreenDefinition>,
)

/** One screen declaration with its match rule, state precondition and view. */
data class ScreenDefinition(
    val id: String,
    val match: ScreenMatch,
    val whenState: State,
    val view: ViewDefinition?,
)

/** A selector over the current screen snapshot. */
data class Selector(
    val text: String? = null,
    val textContains: String? = null,
    val notTextContains: String? = null,
    val desc: String? = null,
    val descContains: String? = null,
    val viewId: String? = null,
    val cls: String? = null,
    val clickable: Boolean? = null,
    val enabled: Boolean? = null,
    val parent: Selector? = null,
    val within: Selector? = null,
    val cardWith: Selector? = null,
    val index: Int = 0,
)

/** Screen-level match rule; node fields are ANDed and list fields cover the page. */
data class ScreenMatch(
    val text: String? = null,
    val textContains: String? = null,
    val desc: String? = null,
    val descContains: String? = null,
    val viewId: String? = null,
    val cls: String? = null,
    val clickable: Boolean? = null,
    val notTextContains: String? = null,
    val allTextContains: List<String>? = null,
    val anyTextContains: List<String>? = null,
)

/** A declared view rendered by the host with its own layout and typography. */
data class ViewDefinition(
    val title: String,
    val subtitle: ValueSource?,
    val metrics: List<MetricDefinition>,
    val actions: List<ActionDefinition>,
    val layout: Layout,
)

/** Layout chosen by the module for the action list. */
enum class Layout { List, Grid, Pager }

/** One read-only value card. */
data class MetricDefinition(
    val id: String,
    val label: String,
    val value: ValueSource,
    val unit: String,
    val precision: Int,
    val tone: Tone,
    val progress: ProgressDefinition?,
)

/** Tone of a value card. */
enum class Tone { Normal, Ok, Warn, Danger }

/** Progress pair for a metric card. */
data class ProgressDefinition(val current: ValueSource, val total: ValueSource)

/** A value shown literally or extracted from a screen node. */
sealed interface ValueSource {
    /** A literal string or number from the module file. */
    data class Literal(val value: Any) : ValueSource

    /** A selector and how to read the selected node's text. */
    data class Extract(val selector: Selector, val parse: ParseMode) : ValueSource
}

/** How extracted text becomes a value. */
enum class ParseMode { Number, Text }

/** One large action button. */
data class ActionDefinition(
    val id: String,
    val label: String,
    val icon: String,
    val style: ActionStyle,
    val hue: Int?,
    val confirm: ConfirmDefinition?,
    val steps: List<Step>,
    val state: State,
)

/** Visual weight of an action. */
enum class ActionStyle { Normal, Primary, Danger }

/** Host-rendered confirmation before the steps run. */
data class ConfirmDefinition(val title: String, val body: String, val ok: String, val cancel: String)

/** An operation the host executes in order. */
sealed interface Step {
    /** Accessibility click on the node or its clickable ancestor. */
    data class Click(val selector: Selector) : Step

    /** Gesture tap on the selected node center or on a screen point. */
    data class Tap(val selector: Selector?, val point: TapPoint?) : Step

    /** System back. */
    data object Back : Step

    /** Wait for the next screen to settle. */
    data class Wait(val ms: Int) : Step

    /** Poll the selector until it appears or the timeout expires. */
    data class WaitFor(val selector: Selector, val timeout: Int) : Step

    /** Scroll the selected container. */
    data class Scroll(val selector: Selector, val direction: ScrollDirection) : Step

    /** Open the dialer with a number filled in. */
    data class Call(val number: String) : Step

    /** Open an https, tel or sms URI with a system intent. */
    data class OpenUri(val uri: String) : Step
}

/** A screen point in pixels. */
data class TapPoint(val x: Int, val y: Int)

/** Direction of a scroll step. */
enum class ScrollDirection { Up, Down }

/** Result of rendering the current screen for the host. */
data class RenderResult(val matched: String, val view: RenderView?)

/** Resolved view output. */
data class RenderView(
    val title: String,
    val subtitle: String?,
    val metrics: List<RenderMetric>,
    val actions: List<RenderAction>,
    val layout: Layout,
)

/** Resolved value card. */
data class RenderMetric(
    val id: String,
    val label: String,
    val value: String,
    val unit: String,
    val precision: Int,
    val tone: Tone,
    val progress: RenderProgress?,
)

/** Resolved progress pair. */
data class RenderProgress(val current: Double, val total: Double)

/** Resolved action button. */
data class RenderAction(
    val id: String,
    val label: String,
    val icon: String,
    val style: ActionStyle,
    val hue: Int?,
)

/** Result of asking a module to act on one button. */
data class ActResult(
    val confirm: ConfirmDefinition?,
    val steps: List<Step>,
    val state: State,
)

/** One node in a screen snapshot. */
data class ScreenNode(
    val id: String,
    val parentId: String?,
    val text: String?,
    val desc: String?,
    val hint: String?,
    val cls: String,
    val viewId: String?,
    val bounds: List<Int>,
    val clickable: Boolean,
    val enabled: Boolean,
    val editable: Boolean,
    val password: Boolean,
)

/** Immutable snapshot of the current screen. */
data class ScreenModel(
    val api: Int,
    val packageName: String,
    val activity: String,
    val windowTitle: String,
    val secure: Boolean,
    val width: Int,
    val height: Int,
    val nodes: List<ScreenNode>,
)
