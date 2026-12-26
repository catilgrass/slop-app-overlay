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
        val directories =
            modulesDir
                .listFiles()
                ?.filter { it.isDirectory && !it.name.startsWith(".") }
                ?.sortedBy { it.name }
                ?: return emptyList()
        return directories.map { directory -> readInstalled(directory) }
    }

    fun install(modulePackage: ParsedModulePackage) {
        if (!modulesDir.exists() && !modulesDir.mkdirs()) {
            throw ModuleFileException("不能创建模块目录。")
        }
        val definition = modulePackage.definition
        val target = File(modulesDir, definition.id)
        if (definition.id.isEmpty() || definition.id.contains('/') || definition.id.contains('\\')) {
            throw ModuleFileException("模块 ID 不能用作目录名。")
        }
        val incoming = File(modulesDir, ".incoming-${System.nanoTime()}")
        if (!incoming.mkdirs()) throw ModuleFileException("不能写入模块目录。")
        try {
            File(incoming, "module.yaml").writeBytes(modulePackage.yaml)
            File(incoming, "ui.xml").writeBytes(modulePackage.ui)
            modulePackage.iconPng?.let { File(incoming, "icon.png").writeBytes(it) }
            File(incoming, "enabled").writeText("enabled\n")
            if (target.exists() && !target.deleteRecursively()) {
                throw ModuleFileException("不能替换原来的模块。")
            }
            if (!incoming.renameTo(target)) {
                throw ModuleFileException("不能保存模块。")
            }
        } catch (error: IOException) {
            incoming.deleteRecursively()
            throw ModuleFileException("不能保存模块。")
        } catch (error: ModuleFileException) {
            incoming.deleteRecursively()
            throw error
        }
    }

    fun setEnabled(module: InstalledModule, enabled: Boolean) {
        val directory = File(modulesDir, module.directoryName)
        val marker = File(directory, "enabled")
        try {
            if (enabled) {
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

    fun delete(module: InstalledModule) {
        val directory = File(modulesDir, module.directoryName)
        if (directory.exists() && !directory.deleteRecursively()) {
            throw ModuleFileException("不能删除这个模块。")
        }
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
}
