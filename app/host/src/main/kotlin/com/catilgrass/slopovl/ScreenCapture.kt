package com.catilgrass.slopovl

import android.accessibilityservice.AccessibilityService
import android.graphics.Rect
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import com.catilgrass.slopovl.engine.PROTOCOL_API
import com.catilgrass.slopovl.engine.ScreenModel
import com.catilgrass.slopovl.engine.ScreenNode

internal class LiveSnapshot(
    val screen: ScreenModel,
    private val refs: Map<String, AccessibilityNodeInfo>,
) {
    fun ref(nodeId: String): AccessibilityNodeInfo? = refs[nodeId]
}

/** Builds one immutable snapshot of the current app window. */
internal object ScreenCapture {
    private const val MAX_NODES = 300
    // Deep home-screen containers can push visible cards beyond 20 levels.
    private const val MAX_DEPTH = 32

    private data class ChosenWindow(
        val window: AccessibilityWindowInfo,
        val root: AccessibilityNodeInfo,
    )

    fun capture(
        service: AccessibilityService,
        ownPackage: String,
        lastEventPackage: String?,
        lastEventClass: String?,
    ): LiveSnapshot? {
        val chosen = selectWindow(service, ownPackage) ?: return null
        val packageName = chosen.root.packageName?.toString() ?: return null
        val nodes = ArrayList<ScreenNode>()
        val refs = HashMap<String, AccessibilityNodeInfo>()
        var passwordFound = false

        fun visit(node: AccessibilityNodeInfo, parentId: String?, depth: Int) {
            if (depth > MAX_DEPTH || nodes.size >= MAX_NODES) return
            if (!node.isVisibleToUser) return
            val id = "n${nodes.size}"
            val password = node.isPassword
            if (password) passwordFound = true
            val bounds = Rect()
            node.getBoundsInScreen(bounds)
            val classSimpleName =
                node.className
                    ?.toString()
                    ?.substringAfterLast('.')
                    ?.takeIf { it.isNotEmpty() }
                    ?: "View"
            nodes +=
                ScreenNode(
                    id = id,
                    parentId = parentId,
                    text = if (password) null else node.text?.toString(),
                    desc = if (password) null else node.contentDescription?.toString(),
                    hint = node.hintText?.toString(),
                    cls = classSimpleName,
                    viewId = node.viewIdResourceName,
                    bounds = listOf(bounds.left, bounds.top, bounds.right, bounds.bottom),
                    clickable = node.isClickable,
                    enabled = node.isEnabled,
                    editable = node.isEditable,
                    password = password,
                )
            refs[id] = node
            val childCount = node.childCount
            for (index in 0 until childCount) {
                if (nodes.size >= MAX_NODES) break
                val child = node.getChild(index) ?: continue
                visit(child, id, depth + 1)
            }
        }

        visit(chosen.root, null, 1)
        if (nodes.isEmpty()) return null
        val metrics = service.resources.displayMetrics
        val activity = if (lastEventPackage == packageName) lastEventClass.orEmpty() else ""
        val screen =
            ScreenModel(
                api = PROTOCOL_API,
                packageName = packageName,
                activity = activity,
                windowTitle = chosen.window.title?.toString().orEmpty(),
                secure = passwordFound || SensitivePackages.contains(packageName),
                width = metrics.widthPixels,
                height = metrics.heightPixels,
                nodes = nodes,
            )
        return LiveSnapshot(screen, refs)
    }

    private fun selectWindow(service: AccessibilityService, ownPackage: String): ChosenWindow? {
        // Accessibility does not expose whether another app set FLAG_SECURE.
        // Password nodes, the host package blacklist and empty content are the
        // signals this service can see, and any of them keeps modules away.
        val windows =
            try {
                service.windows
            } catch (error: RuntimeException) {
                return null
            }
        var best: ChosenWindow? = null
        var bestLayer = Int.MIN_VALUE
        for (window in windows) {
            if (window.type != AccessibilityWindowInfo.TYPE_APPLICATION) continue
            val root =
                try {
                    window.root
                } catch (error: RuntimeException) {
                    null
                } ?: continue
            val packageName = root.packageName?.toString() ?: continue
            if (packageName == ownPackage) continue
            if (window.layer > bestLayer) {
                best = ChosenWindow(window, root)
                bestLayer = window.layer
            }
        }
        return best
    }
}
