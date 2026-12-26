package com.catilgrass.slopovl.engine

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ParserTest {
    private val yamlHeader =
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
            ui: home
            match: { text: Home }
        """.trimIndent()

    private fun action(
        id: String,
        label: String = id,
        icon: String = "home",
        attributes: String = "",
    ): String = """<action id="$id" label="$label" icon="$icon"$attributes/>"""

    private fun ui(
        title: String = "Home",
        actions: List<String> = emptyList(),
        later: Boolean = false,
        layout: String = "list",
    ): String {
        val actionBlock =
            if (actions.isEmpty()) {
                ""
            } else {
                """<actions layout="$layout">${actions.joinToString("")}</actions>"""
            }
        val laterBlock =
            if (later) """<screen id="later"><header title="Later"/></screen>""" else ""
        return """<ui><screen id="home"><header title="$title"/>$actionBlock</screen>$laterBlock</ui>"""
    }

    private fun parse(yaml: String, xml: String): ModuleParseResult = ModuleParser.parse(yaml, xml)

    @Test
    fun acceptsBareBackStep() {
        val yaml =
            yamlHeader +
                "\n    actions:\n" +
                "      - id: leave\n" +
                "        steps:\n" +
                "          - back\n"
        val result = parse(yaml, ui(actions = listOf(action("leave", "Leave", "back"))))
        assertTrue(result.errors.joinToString("; "), result.isValid)
        assertTrue(result.warnings.joinToString("; "), result.warnings.isEmpty())
        val module = result.module ?: throw AssertionError("missing module")
        val view = module.screens[0].view ?: throw AssertionError("missing view")
        val behavior = view.actions.single()
        assertEquals(listOf<Step>(Step.Back), behavior.steps)
    }

    @Test
    fun acceptsDangerActionWithConfirmAndOpenUri() {
        val yaml =
            yamlHeader +
                "\n    actions:\n" +
                "      - id: open\n" +
                "        steps:\n" +
                "          - waitFor: { text: Done }\n" +
                "          - openUri: \"https://example.com\"\n"
        val xml =
            ui(
                actions =
                    listOf(
                        """<action id="open" label="Open" icon="confirm" style="danger"><confirm title="Open?" body="Really open this?" ok="Open" cancel="No"/></action>""",
                    ),
            )
        val result = parse(yaml, xml)
        assertTrue(result.errors.joinToString("; "), result.isValid)
        assertTrue(result.warnings.joinToString("; "), result.warnings.isEmpty())
        val action = result.module?.screens?.get(0)?.view?.actions?.single()
        assertEquals("Really open this?", action?.confirm?.body)
        val waitFor = action?.steps?.firstOrNull() as? Step.WaitFor
        assertTrue("waitFor did not parse", waitFor != null)
        assertEquals(DEFAULT_WAIT_FOR_MS, waitFor?.timeout ?: -1)
    }

    @Test
    fun acceptsHomePagerAndActionHue() {
        val yaml =
            yamlHeader.replace(
                "description: test module",
                "description: test module\nhome: home",
            ) +
                "\n    actions:\n" +
                "      - id: a\n" +
                "      - id: b\n"
        val xml =
            ui(
                layout = "pager",
                actions =
                    listOf(
                        action("a", "A", "home", " hue=\"140\""),
                        action("b", "B", "phone"),
                    ),
            )
        val result = parse(yaml, xml)
        assertTrue(result.errors.joinToString("; "), result.isValid)
        assertTrue(result.warnings.joinToString("; "), result.warnings.isEmpty())
        val module = result.module ?: throw AssertionError("missing module")
        val view = module.screens[0].view ?: throw AssertionError("missing view")
        assertEquals("home", module.home)
        assertEquals(Layout.Pager, view.layout)
        assertEquals(140, view.actions.first().hue)
    }

    @Test
    fun defaultsHomeToFirstScreen() {
        val xml = ui(actions = listOf(action("go", "Go")))
        val yaml = yamlHeader + "\n    actions:\n" + "      - id: go\n"
        val result = parse(yaml, xml)
        assertTrue(result.errors.joinToString("; "), result.isValid)
        assertEquals("home", result.module?.home)
    }

    @Test
    fun rejectsUnknownHome() {
        val yaml =
            yamlHeader.replace(
                "description: test module",
                "description: test module\nhome: missing",
            )
        val result = parse(yaml, ui())
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("unknown screen id") })
    }

    @Test
    fun rejectsPagerOverflowAndBadHue() {
        val yaml =
            yamlHeader +
                "\n    actions:\n" +
                "      - id: a\n" +
                "      - id: b\n" +
                "      - id: c\n" +
                "      - id: d\n"
        val xml =
            ui(
                layout = "pager",
                actions =
                    listOf(
                        action("a", "A", "home", " hue=\"360\""),
                        action("b", "B"),
                        action("c", "C"),
                        action("d", "D"),
                    ),
            )
        val result = parse(yaml, xml)
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("at most 3 actions") })
        assertTrue(result.errors.any { it.message.contains("must be at most 359") })
    }

    @Test
    fun rejectsUnknownRootField() {
        val result = parse("$yamlHeader\nscript: logic.js\n", ui())
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("unknown field") })
    }

    @Test
    fun rejectsUnsupportedApi() {
        val result = parse(yamlHeader.replace("api: 1", "api: 2"), ui())
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("unsupported api") })
    }

    @Test
    fun rejectsLongTitleAndLabel() {
        val longTitle = "一二三四五六七八九十一二三四五六七"
        val longLabel = "一二三四五六七八九十一二三"
        val yaml =
            yamlHeader +
                "\n    actions:\n" +
                "      - id: go\n"
        val result = parse(yaml, ui(title = longTitle, actions = listOf(action("go", longLabel, "home"))))
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("title must be at most") })
        assertTrue(result.errors.any { it.message.contains("label must be at most") })
    }

    @Test
    fun rejectsTooManyListActions() {
        val yaml =
            yamlHeader +
                "\n    actions:\n" +
                "      - id: a\n" +
                "      - id: b\n" +
                "      - id: c\n" +
                "      - id: d\n"
        val xml =
            ui(
                actions =
                    listOf(
                        action("a", "A"),
                        action("b", "B"),
                        action("c", "C"),
                        action("d", "D"),
                    ),
            )
        val result = parse(yaml, xml)
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("at most 3 actions") })
    }

    @Test
    fun rejectsDangerWithoutConfirm() {
        val yaml =
            yamlHeader +
                "\n    actions:\n" +
                "      - id: pay\n"
        val xml =
            ui(actions = listOf(action("pay", "Pay", "bolt", " style=\"danger\"")))
        val result = parse(yaml, xml)
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("danger action needs a confirm") })
    }

    @Test
    fun rejectsOpenUriWithoutConfirmAndNonTerminalCall() {
        val yaml =
            yamlHeader +
                "\n    actions:\n" +
                "      - id: open\n" +
                "        steps:\n" +
                "          - openUri: \"https://example.com\"\n" +
                "      - id: call\n" +
                "        steps:\n" +
                "          - call: \"10086\"\n" +
                "          - wait: 100\n"
        val xml = ui(actions = listOf(action("open", "Open", "home"), action("call", "Call", "phone")))
        val result = parse(yaml, xml)
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("openUri needs a confirm") })
        assertTrue(result.errors.any { it.message.contains("must be the last step") })
    }

    @Test
    fun warnsOnPointTapAndRejectsBadSteps() {
        val yaml =
            yamlHeader +
                "\n    actions:\n" +
                "      - id: bad\n" +
                "        steps:\n" +
                "          - jump: 10\n" +
                "          - wait: 6000\n" +
                "          - tap: { point: [10, 20] }\n"
        val result = parse(yaml, ui(actions = listOf(action("bad", "Bad"))))
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("unknown step operation") })
        assertTrue(result.errors.any { it.message.contains("between 0 and 5000") })
        assertTrue(result.warnings.any { it.message.contains("screen size") })
    }

    @Test
    fun warnsAboutUnreachableStateAndDisabledSelector() {
        val yaml =
            yamlHeader +
                "\n    actions:\n" +
                "      - id: go\n" +
                "        steps:\n" +
                "          - click: { text: Go, enabled: false }\n" +
                "  - id: later\n" +
                "    ui: later\n" +
                "    whenState: { flow: missing }\n" +
                "    match: { text: Later }\n"
        val xml = ui(actions = listOf(action("go", "Go")), later = true)
        val result = parse(yaml, xml)
        assertTrue(result.errors.joinToString("; "), result.isValid)
        assertTrue(result.warnings.any { it.message.contains("never set by an action") })
        assertTrue(result.warnings.any { it.message.contains("enabled: false") })
    }

    @Test
    fun rejectsStateOverLimitAndEmptyPackages() {
        val big = "x".repeat(3000)
        val yaml =
            yamlHeader.replace("packages: [com.example.test]", "packages: []") +
                "\n    actions:\n" +
                "      - id: go\n" +
                "        state: { flow: \"$big\" }\n"
        val result = parse(yaml, ui(actions = listOf(action("go", "Go"))))
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("must not be empty") })
        assertTrue(result.errors.any { it.message.contains("larger than") })
    }

    @Test
    fun rejectsInvalidXmlAndDoctype() {
        val invalid = parse(yamlHeader, "<ui>")
        assertFalse(invalid.isValid)
        assertTrue(invalid.errors.any { it.message.contains("invalid XML") })
        val doctype = parse(yamlHeader, "<!DOCTYPE ui><ui/>")
        assertFalse(doctype.isValid)
        assertTrue(doctype.errors.any { it.message.contains("DOCTYPE") })
    }

    @Test
    fun rejectsNamespaces() {
        val xml =
            """<ui xmlns="urn:test"><screen id="home"><header title="Home"/></screen></ui>"""
        val result = parse(yamlHeader, xml)
        assertFalse(result.isValid)
    }

    @Test
    fun rejectsUnknownUiScreen() {
        val yaml = yamlHeader.replace("ui: home", "ui: missing")
        val result = parse(yaml, ui())
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("unknown UI screen") })
    }

    @Test
    fun rejectsUnknownDataAndActionReferences() {
        val xml =
            """
            <ui>
              <screen id="home">
                <header title="Home"/>
                <metrics>
                  <metric id="balance" label="Balance" valueRef="balance" unit="元" precision="2"/>
                </metrics>
                <actions layout="list">
                  <action id="go" label="Go" icon="home"/>
                </actions>
              </screen>
            </ui>
            """.trimIndent()
        val result = parse(yamlHeader, xml)
        assertFalse(result.isValid)
        assertTrue(result.errors.any { it.message.contains("unknown data id") })
        assertTrue(result.errors.any { it.message.contains("unknown action id") })
    }

    @Test
    fun warnsAboutUnusedDataAndActions() {
        val yaml =
            yamlHeader +
                "\n    data:\n" +
                "      - id: unused\n" +
                "        value: unused\n" +
                "    actions:\n" +
                "      - id: unused\n"
        val result = parse(yaml, ui())
        assertTrue(result.errors.joinToString("; "), result.isValid)
        assertTrue(result.warnings.any { it.message.contains("is not used") })
    }
}
