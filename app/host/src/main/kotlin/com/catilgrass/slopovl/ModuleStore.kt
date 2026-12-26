package com.catilgrass.slopovl

import com.catilgrass.slopovl.engine.Diagnostic
import com.catilgrass.slopovl.engine.ModuleDefinition
import com.catilgrass.slopovl.engine.ModuleParser
import java.io.File
import java.io.IOException

internal data class InstalledModule(
    val directoryName: String,
    val definition: ModuleDefinition?,
    val errors: List<Diagnostic>,
    val warnings: List<Diagnostic>,
    val enabled: Boolean,
    val iconFile: File?,
) {
    val effectiveEnabled: Boolean
        get() = enabled && definition != null
}

/** Owns the private module directory and the enabled marker of each module. */
internal class ModuleStore(root: File) {
    private val modulesDir = File(root, "modules")

    fun installed(): List<InstalledModule> {
        return synchronized(lock) {
            recoverInterrupted()
            val directories =
                modulesDir
                    .listFiles()
                    ?.filter { it.isDirectory && !it.name.startsWith(".") }
                    ?.sortedBy { it.name }
                    ?: emptyList()
            directories.map { directory -> readInstalled(directory) }
        }
    }

    /** Returns the enabled state left on disk. A replacement keeps the current module state. */
    fun install(modulePackage: ParsedModulePackage, enabled: Boolean = true): Boolean {
        synchronized(lock) {
            if (!modulesDir.exists() && !modulesDir.mkdirs()) {
                throw ModuleFileException("不能创建模块目录。")
            }
            recoverInterrupted()
            val definition = modulePackage.definition
            if (definition.id.isEmpty() || definition.id.contains('/') || definition.id.contains('\\')) {
                throw ModuleFileException("模块 ID 不能用作目录名。")
            }
            val target = File(modulesDir, definition.id)
            val existing = if (target.exists()) readInstalled(target) else null
            if (existing != null && existing.definition == null) {
                throw ModuleFileException("同名模块已经损坏，请先在设置里删除它。")
            }
            val finalEnabled = existing?.effectiveEnabled ?: enabled
            if (finalEnabled) {
                val overlapping = enabledOverlaps(definition.packages, definition.id)
                if (overlapping.isNotEmpty()) {
                    throw ModuleFileException(
                        "先停用${overlapping.joinToString("、") { "“${it.displayName()}”" }}，再启用这个模块。",
                    )
                }
            }
            val incoming = uniqueDirectory(INCOMING_PREFIX, definition.id)
            if (!incoming.mkdirs()) throw ModuleFileException("不能写入模块目录。")
            try {
                File(incoming, "module.yaml").writeBytes(modulePackage.yaml)
                File(incoming, "ui.xml").writeBytes(modulePackage.ui)
                modulePackage.iconPng?.let { File(incoming, "icon.png").writeBytes(it) }
                if (finalEnabled) File(incoming, "enabled").writeText("enabled\n")
            } catch (error: IOException) {
                incoming.deleteRecursively()
                throw ModuleFileException("不能保存模块。")
            }
            val backup = uniqueDirectory(BACKUP_PREFIX, definition.id)
            var movedTarget = false
            var installedNew = false
            try {
                if (target.exists()) {
                    if (!target.renameTo(backup)) throw ModuleFileException("不能替换原来的模块。")
                    movedTarget = true
                }
                if (!incoming.renameTo(target)) {
                    if (movedTarget && !target.exists() && !backup.renameTo(target)) {
                        throw ModuleFileException("不能保存模块，原来的模块留在备份里。")
                    }
                    throw ModuleFileException("不能保存模块。")
                }
                installedNew = true
            } catch (error: ModuleFileException) {
                incoming.deleteRecursively()
                throw error
            } finally {
                if (installedNew && backup.exists()) backup.deleteRecursively()
            }
            return finalEnabled
        }
    }

    internal fun enabledOverlaps(packages: List<String>, excludingId: String): List<InstalledModule> =
        synchronized(lock) {
            installed().filter { module ->
                module.directoryName != excludingId &&
                    module.definition?.id != excludingId &&
                    module.effectiveEnabled &&
                    module.definition?.packages?.any { name -> name in packages } == true
            }
        }

    fun setEnabled(module: InstalledModule, enabled: Boolean) {
        synchronized(lock) {
            val directory = File(modulesDir, module.directoryName)
            val marker = File(directory, "enabled")
            try {
                if (enabled) {
                    val definition = module.definition ?: throw ModuleFileException("这个模块不能用。")
                    val overlapping =
                        enabledOverlaps(definition.packages, module.directoryName)
                    if (overlapping.isNotEmpty()) {
                        throw ModuleFileException(
                            "先停用${overlapping.joinToString("、") { "“${it.displayName()}”" }}，再启用这个模块。",
                        )
                    }
                    if (!marker.isFile && !marker.createNewFile()) {
                        throw ModuleFileException("不能启用这个模块。")
                    }
                } else if (marker.exists() && !marker.delete()) {
                    throw ModuleFileException("不能停用这个模块。")
                }
            } catch (error: IOException) {
                throw ModuleFileException("不能修改这个模块。")
            }
        }
    }

    fun delete(module: InstalledModule) {
        synchronized(lock) {
            val directory = File(modulesDir, module.directoryName)
            if (directory.exists() && !directory.deleteRecursively()) {
                throw ModuleFileException("不能删除这个模块。")
            }
        }
    }

    private fun recoverInterrupted() {
        val entries = modulesDir.listFiles() ?: return
        entries
            .filter { it.isDirectory && it.name.startsWith(BACKUP_PREFIX) }
            .sortedByDescending { it.name }
            .forEach { backup ->
                val id = backupId(backup.name) ?: return@forEach
                val target = File(modulesDir, id)
                if (target.exists()) {
                    backup.deleteRecursively()
                } else {
                    backup.renameTo(target)
                }
            }
        entries
            .filter { it.isDirectory && it.name.startsWith(INCOMING_PREFIX) }
            .forEach { it.deleteRecursively() }
    }

    private fun uniqueDirectory(prefix: String, id: String): File {
        var stamp = System.currentTimeMillis()
        var directory = File(modulesDir, "$prefix$id-$stamp")
        while (directory.exists()) {
            stamp += 1
            directory = File(modulesDir, "$prefix$id-$stamp")
        }
        return directory
    }

    private fun backupId(name: String): String? {
        val rest = name.removePrefix(BACKUP_PREFIX)
        val separator = rest.lastIndexOf('-')
        if (separator <= 0) return null
        val stamp = rest.substring(separator + 1)
        if (stamp.isEmpty() || !stamp.all { it.isDigit() }) return null
        val id = rest.substring(0, separator)
        if (id.isEmpty() || id.contains('/') || id.contains('\\') || id.startsWith('.')) {
            return null
        }
        return id
    }

    private fun readInstalled(directory: File): InstalledModule {
        val yamlFile = File(directory, "module.yaml")
        val uiFile = File(directory, "ui.xml")
        val iconFile = File(directory, "icon.png").takeIf { it.isFile }
        if (!yamlFile.isFile) {
            return InstalledModule(
                directoryName = directory.name,
                definition = null,
                errors = listOf(Diagnostic("", "缺少 module.yaml。")),
                warnings = emptyList(),
                enabled = false,
                iconFile = iconFile,
            )
        }
        if (!uiFile.isFile) {
            return InstalledModule(
                directoryName = directory.name,
                definition = null,
                errors = listOf(Diagnostic("", "缺少 ui.xml。")),
                warnings = emptyList(),
                enabled = false,
                iconFile = iconFile,
            )
        }
        val yaml =
            try {
                yamlFile.readText()
            } catch (error: IOException) {
                return InstalledModule(
                    directoryName = directory.name,
                    definition = null,
                    errors = listOf(Diagnostic("", "无法读取 module.yaml。")),
                    warnings = emptyList(),
                    enabled = false,
                    iconFile = iconFile,
                )
            }
        val ui =
            try {
                uiFile.readText()
            } catch (error: IOException) {
                return InstalledModule(
                    directoryName = directory.name,
                    definition = null,
                    errors = listOf(Diagnostic("", "无法读取 ui.xml。")),
                    warnings = emptyList(),
                    enabled = false,
                    iconFile = iconFile,
                )
            }
        val result = ModuleParser.parse(yaml, ui)
        return InstalledModule(
            directoryName = directory.name,
            definition = result.module.takeIf { result.isValid },
            errors = result.errors,
            warnings = result.warnings,
            enabled = result.isValid && File(directory, "enabled").isFile,
            iconFile = iconFile,
        )
    }

    private companion object {
        const val INCOMING_PREFIX = ".incoming-"
        const val BACKUP_PREFIX = ".backup-"
        val lock = Any()
    }
}
