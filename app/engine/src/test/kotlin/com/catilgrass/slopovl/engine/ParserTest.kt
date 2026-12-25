package com.catilgrass.slopovl.engine

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ParserTest {
    private val header =
        """
        id: com.example.test
        name: Test
        version: 1.0.0
        api: 1
        packages: [com.example.test]
        author: tester
        license: MIT
        description: test module
        screens:
          - id: home
            match: { text: Home }
            view:
              title: Home
        """.trimIndent()

    private fun parse(yaml: String): ModuleParseResult = ModuleParser.parse(yaml)

    @Test
    fun acceptsBareBackStep() {
        val yaml =
            header +
                "\n      actions:\n" +
                "        - id: leave\n" +
                "          label: Leave\n" +
                "          icon: back\n" +
                "          steps:\n" +
                "            - back\n"
        val result = parse(yaml)
        assertTrue(result.errors.joinToString("; "), result.isValid)
        assertTrue(result.warnings.joinToString("; "), result.warnings.isEmpty())
        val module = result.module ?: throw AssertionError("missing module")
        val view = module.screens[0].view ?: throw AssertionError("missing view")
        val action = view.actions.single()
        assertEquals(listOf<Step>(Step.Back), action.steps)
    }

    @Test
    fun acceptsDangerActionWithConfirmAndOpenUri() {
        val yaml =
            header +
                "\n      actions:\n" +
                "        - id: open\n" +
                "          label: Open\n" +
                "          icon: confirm\n" +
                "          style: danger\n" +
                "          confirm: { title: \"Open?\", body: \"Really open this?\", ok: Open, cancel: \"No\" }\n" +
                "          steps:\n" +
                "            - waitFor: { text: Done }\n" +
                "            - openUri: \"https://example.com\"\n"
        val result = parse(yaml)
        assertTrue(result.errors.joinToString("; "), result.isValid)
        assertTrue(result.warnings.joinToString("; "), result.warnings.isEmpty())
        val action = result.module?.screens?.get(0)?.view?.actions?.single()
        val waitFor = action?.steps?.firstOrNull() as? Step.WaitFor
        assertTrue("waitFor did not parse", waitFor != null)
        assertEquals(DEFAULT_WAIT_FOR_MS, waitFor?.timeout ?: -1)
    }

    @Test
    fun rejectsUnknownRootField() {
        val result = parse("$header\nscript: logic.js\n")
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("unknown field") })
    }

    @Test
    fun rejectsUnsupportedApi() {
        val result = parse(header.replace("api: 1", "api: 2"))
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("unsupported api") })
    }

    @Test
    fun rejectsLongTitleAndLabel() {
        val longTitle = "一二三四五六七八九十一二三四五六七"
        val longLabel = "一二三四五六七八九十一二三"
        val yaml =
            header.replace("title: Home", "title: $longTitle") +
                "\n      actions:\n" +
                "        - id: go\n" +
                "          label: $longLabel\n" +
                "          icon: home\n"
        val result = parse(yaml)
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("title must be at most") })
        assertTrue(result.errors.any { it.message.contains("label must be at most") })
    }

    @Test
    fun rejectsTooManyListActions() {
        val yaml =
            header +
                "\n      layout: list\n" +
                "      actions:\n" +
                "        - { id: a, label: A, icon: home }\n" +
                "        - { id: b, label: B, icon: home }\n" +
                "        - { id: c, label: C, icon: home }\n" +
                "        - { id: d, label: D, icon: home }\n"
        val result = parse(yaml)
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("at most 3 actions") })
    }

    @Test
    fun rejectsDangerWithoutConfirm() {
        val yaml =
            header +
                "\n      actions:\n" +
                "        - id: pay\n" +
                "          label: Pay\n" +
                "          icon: bolt\n" +
                "          style: danger\n"
        val result = parse(yaml)
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("danger action needs a confirm") })
    }

    @Test
    fun rejectsOpenUriWithoutConfirmAndNonTerminalCall() {
        val yaml =
            header +
                "\n      actions:\n" +
                "        - id: open\n" +
                "          label: Open\n" +
                "          icon: home\n" +
                "          steps:\n" +
                "            - openUri: \"https://example.com\"\n" +
                "        - id: call\n" +
                "          label: Call\n" +
                "          icon: phone\n" +
                "          steps:\n" +
                "            - call: \"10086\"\n" +
                "            - wait: 100\n"
        val result = parse(yaml)
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("openUri needs a confirm") })
        assertTrue(result.errors.any { it.message.contains("must be the last step") })
    }

    @Test
    fun warnsOnPointTapAndRejectsBadSteps() {
        val yaml =
            header +
                "\n      actions:\n" +
                "        - id: bad\n" +
                "          label: Bad\n" +
                "          icon: home\n" +
                "          steps:\n" +
                "            - jump: 10\n" +
                "            - wait: 6000\n" +
                "            - tap: { point: [10, 20] }\n"
        val result = parse(yaml)
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("unknown step operation") })
        assertTrue(result.errors.any { it.message.contains("between 0 and 5000") })
        assertTrue(result.warnings.any { it.message.contains("screen size") })
    }

    @Test
    fun warnsAboutUnreachableStateAndDisabledSelector() {
        val yaml =
            header +
                "\n      actions:\n" +
                "        - id: go\n" +
                "          label: Go\n" +
                "          icon: home\n" +
                "          steps:\n" +
                "            - click: { text: Go, enabled: false }\n" +
                "  - id: later\n" +
                "    whenState: { flow: missing }\n" +
                "    match: { text: Later }\n" +
                "    view: { title: Later }\n"
        val result = parse(yaml)
        assertTrue(result.errors.joinToString("; "), result.isValid)
        assertTrue(result.warnings.any { it.message.contains("never set by an action") })
        assertTrue(result.warnings.any { it.message.contains("enabled: false") })
    }

    @Test
    fun rejectsStateOverLimitAndEmptyPackages() {
        val big = "x".repeat(3000)
        val yaml =
            header.replace("packages: [com.example.test]", "packages: []") +
                "\n      actions:\n" +
                "        - id: go\n" +
                "          label: Go\n" +
                "          icon: home\n" +
                "          state: { flow: \"$big\" }\n"
        val result = parse(yaml)
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("must not be empty") })
        assertTrue(result.errors.any { it.message.contains("larger than") })
    }
}
