package com.catilgrass.slopovl

import android.content.ContentResolver
import android.net.Uri
import com.catilgrass.slopovl.engine.Step
import java.io.ByteArrayOutputStream
import java.io.IOException

internal data class ImportFacts(
    val screenCount: Int,
    val actionCount: Int,
    val confirmCount: Int,
    val callCount: Int,
    val uriCount: Int,
)

internal fun ParsedModulePackage.importFacts(): ImportFacts {
    val actions = definition.screens.flatMap { screen -> screen.view?.actions ?: emptyList() }
    return ImportFacts(
        screenCount = definition.screens.size,
        actionCount = actions.size,
        confirmCount = actions.count { action -> action.confirm != null },
        callCount = actions.count { action -> action.steps.any { it is Step.Call } },
        uriCount = actions.count { action -> action.steps.any { it is Step.OpenUri } },
    )
}

internal object ModuleImportReader {
    private const val MAX_DOCUMENT_BYTES = 1_048_576
    private const val OPEN_ERROR = "打不开这个文件。请重新选一次。"

    fun read(resolver: ContentResolver, uri: Uri): ParsedModulePackage {
        if (uri.scheme?.equals("content", ignoreCase = true) != true) {
            throw ModuleFileException("只能打开本机提供的模块文件。")
        }
        val input =
            try {
                resolver.openInputStream(uri)
            } catch (error: SecurityException) {
                throw ModuleFileException(OPEN_ERROR)
            } catch (error: IOException) {
                throw ModuleFileException(OPEN_ERROR)
            } catch (error: RuntimeException) {
                throw ModuleFileException(OPEN_ERROR)
            } ?: throw ModuleFileException(OPEN_ERROR)
        val bytes =
            try {
                input.use { stream ->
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
            } catch (error: SecurityException) {
                throw ModuleFileException(OPEN_ERROR)
            } catch (error: IOException) {
                throw ModuleFileException("不能读取这个文件。")
            }
        return SlopArchive.read(bytes)
    }
}

internal data class ImportReview(
    val modulePackage: ParsedModulePackage,
    val existing: InstalledModule?,
    val overlapping: List<InstalledModule>,
    val enabledAfterInstall: Boolean,
    val invalidReplacement: Boolean,
) {
    val blockedReason: String?
        get() =
            when {
                invalidReplacement -> "同名模块已经损坏，请先在设置里删除它。"
                enabledAfterInstall && overlapping.isNotEmpty() ->
                    "先停用${overlapping.joinToString("、") { "“${it.displayName()}”" }}，再安装。"
                else -> null
            }

    val canInstall: Boolean
        get() = blockedReason == null
}

internal object ModuleImportReview {
    fun review(store: ModuleStore, modulePackage: ParsedModulePackage): ImportReview {
        val installed = store.installed()
        val id = modulePackage.definition.id
        val existing =
            installed.firstOrNull { it.definition?.id == id }
                ?: installed.firstOrNull { it.directoryName == id }
        val invalidReplacement = existing != null && existing.definition == null
        val enabledAfterInstall = existing?.effectiveEnabled ?: true
        val overlapping = store.enabledOverlaps(modulePackage.definition.packages, id)
        return ImportReview(
            modulePackage = modulePackage,
            existing = existing,
            overlapping = overlapping,
            enabledAfterInstall = enabledAfterInstall,
            invalidReplacement = invalidReplacement,
        )
    }
}

internal fun InstalledModule.displayName(): String = definition?.name ?: directoryName

internal fun ImportReview.summaryText(): String =
    buildString {
        blockedReason?.let { reason ->
            appendLine(reason)
            appendLine()
        }
        existing?.let { old ->
            val version = old.definition?.version
            append("将替换 ${old.displayName()}")
            if (!version.isNullOrBlank()) append(" $version")
            appendLine("。")
            if (!enabledAfterInstall) appendLine("安装后保持停用。")
            appendLine()
        }
        val definition = modulePackage.definition
        val facts = modulePackage.importFacts()
        appendLine("名称：${definition.name}")
        appendLine("版本：${definition.version}")
        appendLine("作者：${definition.author}")
        appendLine("目标应用：${definition.packages.joinToString("，")}")
        appendLine("屏幕 ${facts.screenCount} 个，动作 ${facts.actionCount} 个")
        if (facts.confirmCount > 0 || facts.callCount > 0 || facts.uriCount > 0) {
            appendLine(
                "会用到的动作：需要确认 ${facts.confirmCount} 个，打开拨号 ${facts.callCount} 个，打开链接 ${facts.uriCount} 个",
            )
        }
        if (modulePackage.warnings.isNotEmpty()) {
            appendLine()
            appendLine("校验提醒：${modulePackage.warnings.joinToString("；") { it.toString() }}")
        }
    }.trimEnd()
