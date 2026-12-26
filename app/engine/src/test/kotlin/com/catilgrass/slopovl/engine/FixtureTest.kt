package com.catilgrass.slopovl.engine

import java.io.File
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class FixtureTest {
    @Test
    fun firstRechargeEntryStartsUnselected() {
        val module =
            loadModules()["com.greenpoint.android.mc10086.activity"]
                ?: throw AssertionError("missing China Mobile module")
        val screen =
            parseScreenModel(
                File(
                    "fixtures/com.greenpoint.android.mc10086.activity/recharge_selected.screen.json",
                ).readText(),
            )
        val render =
            ModuleRunner(module).render(screen, emptyMap())
                ?: throw AssertionError("no render for first recharge entry")
        assertEquals("cmcc_recharge", render.matched)
        assertEquals("选择充值金额", render.view?.title)
    }

    @Test
    fun fixturesMatchExpectedRendersAndActions() {
        val modules = loadModules()
        val screenFiles =
            File("fixtures")
                .walkTopDown()
                .filter { it.isFile && it.name.endsWith(".screen.json") }
                .sortedBy { it.path }
                .toList()
        assertTrue("no screen fixtures found", screenFiles.isNotEmpty())
        for (screenFile in screenFiles) {
            val expectedFile =
                File(screenFile.path.removeSuffix(".screen.json") + ".expected.json")
            assertTrue("missing expectation for ${screenFile.path}", expectedFile.isFile)
            val screen = parseScreenModel(screenFile.readText())
            val expected = JSONObject(expectedFile.readText())
            val moduleId = expected.getString("module")
            val module =
                modules[moduleId]
                    ?: throw AssertionError("${expectedFile.path} names unknown module $moduleId")
            assertTrue(
                "${screenFile.path}: ${screen.packageName} is not listed by $moduleId",
                screen.packageName in module.packages,
            )
            val runner = ModuleRunner(module)
            val state = stateFromJson(expected.getJSONObject("state"))
            val expectedRender = expected.get("render")
            val actualRender =
                runner.render(screen, state)?.let { renderResultToJson(it) } ?: JSONObject.NULL
            JsonAssertions.assertJsonEquals(expectedRender, actualRender)
            val acts = expected.optJSONArray("acts") ?: JSONArray()
            for (index in 0 until acts.length()) {
                val entry = acts.getJSONObject(index)
                val actionId = entry.getString("action")
                val actual =
                    runner.act(screen, actionId, state)
                        ?: throw AssertionError("${expectedFile.path}: action $actionId returned null")
                JsonAssertions.assertJsonEquals(entry.get("result"), actResultToJson(actual))
            }
        }
    }

    private fun loadModules(): Map<String, ModuleDefinition> {
        val moduleDirs =
            File("modules")
                .listFiles()
                ?.filter { it.isDirectory }
                ?.sortedBy { it.name }
                ?: emptyList()
        assertTrue("no modules found", moduleDirs.isNotEmpty())
        val modules = LinkedHashMap<String, ModuleDefinition>()
        for (directory in moduleDirs) {
            val file = File(directory, "module.yaml")
            val uiFile = File(directory, "ui.xml")
            assertTrue("${directory.path} has no module.yaml", file.isFile)
            assertTrue("${directory.path} has no ui.xml", uiFile.isFile)
            val result = ModuleParser.parse(file.readText(), uiFile.readText())
            assertTrue(
                "${file.path} has errors: ${result.errors.joinToString("; ")}",
                result.isValid,
            )
            assertTrue(
                "${file.path} has warnings: ${result.warnings.joinToString("; ")}",
                result.warnings.isEmpty(),
            )
            val module =
                result.module
                    ?: throw AssertionError("${file.path} parsed without a module")
            modules[module.id] = module
        }
        return modules
    }
}
