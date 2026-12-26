package com.catilgrass.slopovl

import android.graphics.BitmapFactory
import com.catilgrass.slopovl.engine.Diagnostic
import com.catilgrass.slopovl.engine.ModuleDefinition
import com.catilgrass.slopovl.engine.ModuleParser
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.util.zip.ZipInputStream

internal class ModuleFileException(message: String) : Exception(message)

internal data class ParsedModulePackage(
    val yaml: ByteArray,
    val ui: ByteArray,
    val iconPng: ByteArray?,
    val definition: ModuleDefinition,
    val warnings: List<Diagnostic>,
)

/** Reads and validates a `.slop` archive before anything is installed. */
internal object SlopArchive {
    private const val MAX_ARCHIVE_BYTES = 1_048_576
    private const val MAX_YAML_BYTES = 262_144
    private const val MAX_XML_BYTES = 262_144
    private const val MAX_ICON_BYTES = 262_144
    private const val MAX_TOTAL_BYTES = 524_288
    private const val MAX_ICON_EDGE = 128

    fun read(bytes: ByteArray): ParsedModulePackage {
        if (bytes.isEmpty()) throw ModuleFileException("文件是空的。")
        if (bytes.size > MAX_ARCHIVE_BYTES) throw ModuleFileException("文件太大了。")
        return try {
            readEntries(bytes)
        } catch (error: ModuleFileException) {
            throw error
        } catch (error: IOException) {
            throw ModuleFileException("不是有效的 .slop 模块文件。")
        } catch (error: RuntimeException) {
            throw ModuleFileException("不是有效的 .slop 模块文件。")
        }
    }

    private fun readEntries(bytes: ByteArray): ParsedModulePackage {
        var yaml: ByteArray? = null
        var ui: ByteArray? = null
        var icon: ByteArray? = null
        var total = 0
        ZipInputStream(ByteArrayInputStream(bytes)).use { zip ->
            while (true) {
                val entry = zip.nextEntry ?: break
                if (entry.isDirectory) throw ModuleFileException("模块包里不能有文件夹。")
                val name = entry.name
                val limit =
                    when (name) {
                        "module.yaml" -> MAX_YAML_BYTES
                        "ui.xml" -> MAX_XML_BYTES
                        "icon.png" -> MAX_ICON_BYTES
                        else ->
                            throw ModuleFileException(
                                "模块包里只能有 module.yaml、ui.xml 和 icon.png。",
                            )
                    }
                val data = readLimited(zip, limit, name)
                zip.closeEntry()
                total += data.size
                if (total > MAX_TOTAL_BYTES) throw ModuleFileException("模块包太大了。")
                if (name == "module.yaml") {
                    if (yaml != null) throw ModuleFileException("模块包里有重复的 module.yaml。")
                    yaml = data
                } else if (name == "ui.xml") {
                    if (ui != null) throw ModuleFileException("模块包里有重复的 ui.xml。")
                    ui = data
                } else {
                    if (icon != null) throw ModuleFileException("模块包里有重复的 icon.png。")
                    icon = data
                }
            }
        }
        val yamlBytes = yaml ?: throw ModuleFileException("模块包缺少 module.yaml。")
        val uiBytes = ui ?: throw ModuleFileException("模块包缺少 ui.xml。")
        if (icon != null) validateIcon(icon)
        val result =
            ModuleParser.parse(
                String(yamlBytes, Charsets.UTF_8),
                String(uiBytes, Charsets.UTF_8),
            )
        val definition =
            if (result.isValid) {
                result.module
            } else {
                null
            }
        if (definition == null) {
            val detail = result.errors.take(5).joinToString("\n") { it.toString() }
            throw ModuleFileException("模块有错误：\n$detail")
        }
        return ParsedModulePackage(yamlBytes, uiBytes, icon, definition, result.warnings)
    }

    private fun readLimited(zip: ZipInputStream, limit: Int, name: String): ByteArray {
        val out = ByteArrayOutputStream()
        val buffer = ByteArray(8192)
        var total = 0
        while (true) {
            val read = zip.read(buffer)
            if (read < 0) break
            total += read
            if (total > limit) throw ModuleFileException("$name 太大了。")
            out.write(buffer, 0, read)
        }
        return out.toByteArray()
    }

    private fun validateIcon(data: ByteArray) {
        val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(data, 0, data.size, options)
        if (options.outMimeType != "image/png") throw ModuleFileException("icon.png 必须是 PNG 图片。")
        if (options.outWidth !in 1..MAX_ICON_EDGE || options.outHeight !in 1..MAX_ICON_EDGE) {
            throw ModuleFileException("icon.png 的宽高不能超过 $MAX_ICON_EDGE 像素。")
        }
    }
}
