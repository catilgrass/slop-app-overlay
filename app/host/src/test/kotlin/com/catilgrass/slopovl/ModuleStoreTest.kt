package com.catilgrass.slopovl

import com.catilgrass.slopovl.engine.ModuleParser
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class ModuleStoreTest {
    @get:Rule val temp = TemporaryFolder()

    @Test
    fun reviewBlocksOverlapWithEnabledModule() {
        val store = store()
        val first = modulePackage("com.example.one", "模块甲", listOf("com.example.one"))
        val second = modulePackage("com.example.two", "模块乙", listOf("com.example.one"))
        store.install(first)

        val review = ModuleImportReview.review(store, second)

        assertFalse(review.canInstall)
        assertTrue(review.blockedReason?.contains("模块甲") == true)
    }

    @Test
    fun storeRejectsOverlapWhenEnabled() {
        val store = store()
        val first = modulePackage("com.example.one", "模块甲", listOf("com.example.one"))
        val second = modulePackage("com.example.two", "模块乙", listOf("com.example.one"))
        store.install(first)

        val error = failure { store.install(second) }

        assertTrue(error.message?.contains("模块甲") == true)
        assertEquals(1, store.installed().size)
    }

    @Test
    fun disabledReplacementStaysDisabled() {
        val store = store()
        val first = modulePackage("com.example.one", "模块甲", listOf("com.example.one"))
        store.install(first)
        store.setEnabled(store.installed().single(), false)
        val replacement = modulePackage("com.example.one", "模块甲", listOf("com.example.one"))

        val review = ModuleImportReview.review(store, replacement)
        assertTrue(review.canInstall)
        assertFalse(review.enabledAfterInstall)

        store.install(replacement, enabled = review.enabledAfterInstall)
        assertFalse(store.installed().single().enabled)
    }

    @Test
    fun enablingOverlappingModuleIsRejected() {
        val store = store()
        val first = modulePackage("com.example.one", "模块甲", listOf("com.example.one"))
        val second = modulePackage("com.example.two", "模块乙", listOf("com.example.one"))
        store.install(first)
        store.install(second, enabled = false)
        val disabled = store.installed().first { it.directoryName == "com.example.two" }

        val error = failure { store.setEnabled(disabled, true) }

        assertTrue(error.message?.contains("模块甲") == true)
        assertFalse(store.installed().first { it.directoryName == "com.example.two" }.enabled)
    }

    @Test
    fun replacementUsesCurrentDisabledState() {
        val store = store()
        val first = modulePackage("com.example.one", "模块甲", listOf("com.example.one"))
        store.install(first)
        val review =
            ModuleImportReview.review(
                store,
                modulePackage("com.example.one", "模块甲", listOf("com.example.one")),
            )
        assertTrue(review.enabledAfterInstall)

        store.setEnabled(store.installed().single(), false)
        val applied =
            store.install(
                modulePackage("com.example.one", "模块甲", listOf("com.example.one")),
                enabled = true,
            )

        assertFalse(applied)
        assertFalse(store.installed().single().enabled)
    }

    @Test
    fun interruptedReplacementIsRecovered() {
        val store = store()
        store.install(modulePackage("com.example.one", "模块甲", listOf("com.example.one")))
        val moduleDir = File(temp.root, "modules/com.example.one")
        val backup = File(temp.root, "modules/.backup-com.example.one-1")
        assertTrue(moduleDir.renameTo(backup))

        val restored = store.installed().single()

        assertTrue(restored.effectiveEnabled)
        assertTrue(moduleDir.isDirectory)
        assertFalse(backup.exists())
    }

    @Test
    fun invalidExistingModuleIsNotReplaced() {
        val store = store()
        val original = modulePackage("com.example.one", "模块甲", listOf("com.example.one"))
        store.install(original)
        val moduleDir = File(temp.root, "modules/com.example.one")
        assertTrue(File(moduleDir, "module.yaml").delete())
        val replacement = modulePackage("com.example.one", "模块甲", listOf("com.example.one"))

        val error = failure { store.install(replacement) }

        assertNotNull(error.message)
        assertFalse(store.installed().single().enabled)
        assertTrue(File(moduleDir, "ui.xml").isFile)
    }

    private fun store(): ModuleStore = ModuleStore(temp.root)

    private fun modulePackage(
        id: String,
        name: String,
        packages: List<String>,
    ): ParsedModulePackage {
        val yaml =
            File("modules/com.example.slop/module.yaml")
                .readText()
                .replaceFirst("id: com.example.slop", "id: $id")
                .replaceFirst("name: 示例垃圾应用", "name: $name")
                .replaceFirst(
                    "packages: [com.example.slop]",
                    "packages: [${packages.joinToString(", ")}]",
                )
        val ui = File("modules/com.example.slop/ui.xml").readText()
        val result = ModuleParser.parse(yaml, ui)
        assertTrue(result.errors.joinToString("\n"), result.isValid)
        val definition =
            result.module ?: throw AssertionError(result.errors.joinToString("\n"))
        return ParsedModulePackage(
            yaml = yaml.toByteArray(),
            ui = ui.toByteArray(),
            iconPng = null,
            definition = definition,
            warnings = result.warnings,
        )
    }

    private fun failure(block: () -> Unit): ModuleFileException {
        try {
            block()
        } catch (error: ModuleFileException) {
            return error
        }
        throw AssertionError("expected ModuleFileException")
    }
}
