package com.catilgrass.slopovl.engine

/** Finds nodes in a snapshot using selector rules. */
fun Selector.findAll(screen: ScreenModel): List<ScreenNode> {
    val index = NodeIndex(screen)
    return index.eligible.filter { matchesNode(index, it) }
}

/** Finds the selected node in a snapshot, or null when nothing matches. */
fun Selector.find(screen: ScreenModel): ScreenNode? {
    val matches = findAll(screen)
    return matches.getOrNull(index)
}

/** Returns the strict ancestors of a node, nearest first. */
fun ancestors(screen: ScreenModel, node: ScreenNode): List<ScreenNode> {
    val index = NodeIndex(screen)
    return index.ancestorsOf(node)
}

/** Returns the node that receives an accessibility click for the selected node. */
fun clickableTarget(screen: ScreenModel, node: ScreenNode): ScreenNode? {
    val index = NodeIndex(screen)
    return index.selfAndAncestors(node).firstOrNull { it.clickable && it.enabled }
}

/** Returns the center of a node with non-empty bounds. */
fun centerOf(node: ScreenNode): TapPoint? {
    if (node.bounds.size != 4) return null
    val left = node.bounds[0]
    val top = node.bounds[1]
    val right = node.bounds[2]
    val bottom = node.bounds[3]
    if (right <= left || bottom <= top) return null
    return TapPoint((left + right) / 2, (top + bottom) / 2)
}

/** Checks the declared screen-level match rule against a snapshot. */
fun ScreenMatch.matches(screen: ScreenModel): Boolean {
    val index = NodeIndex(screen)
    val nodes = index.eligible
    if (nodes.isEmpty()) return false
    val nodeFields =
        text != null ||
            textContains != null ||
            desc != null ||
            descContains != null ||
            viewId != null ||
            cls != null ||
            clickable != null
    if (nodeFields) {
        val selector =
            Selector(
                text = text,
                textContains = textContains,
                desc = desc,
                descContains = descContains,
                viewId = viewId,
                cls = cls,
                clickable = clickable,
            )
        if (nodes.none { selector.matchesNode(index, it) }) return false
    }
    if (notTextContains != null && nodes.any { (it.text ?: "").contains(notTextContains) }) {
        return false
    }
    if (allTextContains != null) {
        for (needle in allTextContains) {
            if (nodes.none { (it.text ?: "").contains(needle) }) return false
        }
    }
    if (anyTextContains != null) {
        if (nodes.none { node -> anyTextContains.any { (node.text ?: "").contains(it) } }) {
            return false
        }
    }
    return true
}

/** Indexes a snapshot by node id and parent chain. */
internal class NodeIndex(val screen: ScreenModel) {
    private val byId: Map<String, ScreenNode> = screen.nodes.associateBy { it.id }

    /** Visible, enabled nodes in preorder. */
    val eligible: List<ScreenNode> = screen.nodes.filter { it.enabled }

    fun parentOf(node: ScreenNode): ScreenNode? = node.parentId?.let { byId[it] }

    fun ancestorsOf(node: ScreenNode): List<ScreenNode> {
        val result = mutableListOf<ScreenNode>()
        var current = parentOf(node)
        while (current != null) {
            result += current
            current = parentOf(current)
        }
        return result
    }

    fun selfAndAncestors(node: ScreenNode): List<ScreenNode> = listOf(node) + ancestorsOf(node)

    fun isDescendantOf(node: ScreenNode, ancestor: ScreenNode): Boolean =
        ancestorsOf(node).any { it.id == ancestor.id }
}

internal fun Selector.find(index: NodeIndex): ScreenNode? =
    index.eligible.filter { matchesNode(index, it) }.getOrNull(this.index)

internal fun Selector.matchesNode(index: NodeIndex, node: ScreenNode): Boolean {
    if (!node.enabled) return false
    if (text != null && node.text != text) return false
    if (textContains != null && !(node.text ?: "").contains(textContains)) return false
    if (notTextContains != null && (node.text ?: "").contains(notTextContains)) return false
    if (desc != null && node.desc != desc) return false
    if (descContains != null && !(node.desc ?: "").contains(descContains)) return false
    if (viewId != null && !viewIdMatches(node.viewId, viewId)) return false
    if (cls != null && !classNameMatches(node.cls, cls)) return false
    if (clickable != null && node.clickable != clickable) return false
    if (enabled == false) return false
    if (parent != null) {
        val parentNode = index.parentOf(node) ?: return false
        if (!parent.matchesNode(index, parentNode)) return false
    }
    if (within != null && index.ancestorsOf(node).none { within.matchesNode(index, it) }) {
        return false
    }
    if (cardWith != null) {
        val found =
            index.ancestorsOf(node).any { ancestor ->
                index.eligible.any { candidate ->
                    candidate.id != node.id &&
                        index.isDescendantOf(candidate, ancestor) &&
                        cardWith.matchesNode(index, candidate)
                }
            }
        if (!found) return false
    }
    return true
}

private fun viewIdMatches(nodeId: String?, wanted: String): Boolean {
    if (nodeId == null) return false
    return nodeId == wanted ||
        nodeId.substringAfterLast(':') == wanted ||
        nodeId.substringAfterLast('/') == wanted
}

private fun classNameMatches(nodeClass: String, wanted: String): Boolean =
    nodeClass.substringAfterLast('.') == wanted.substringAfterLast('.')
