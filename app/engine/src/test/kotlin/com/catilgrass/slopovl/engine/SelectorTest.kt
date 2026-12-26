package com.catilgrass.slopovl.engine

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class SelectorTest {
    private fun node(
        id: String,
        parent: String?,
        text: String? = null,
        desc: String? = null,
        cls: String = "TextView",
        viewId: String? = null,
        clickable: Boolean = false,
        enabled: Boolean = true,
        password: Boolean = false,
    ): ScreenNode =
        ScreenNode(
            id = id,
            parentId = parent,
            text = text,
            desc = desc,
            hint = null,
            cls = cls,
            viewId = viewId,
            bounds = listOf(0, 0, 100, 100),
            clickable = clickable,
            enabled = enabled,
            editable = false,
            password = password,
        )

    private fun screen(nodes: List<ScreenNode>, secure: Boolean = false): ScreenModel =
        ScreenModel(1, "com.example.test", "Activity", "Test", secure, 1080, 1920, nodes)

    @Test
    fun resolvesTextParentWithinAndCardWith() {
        val model =
            screen(
                listOf(
                    node("n0", null, cls = "LinearLayout", clickable = true),
                    node("n1", "n0", cls = "LinearLayout"),
                    node("n2", "n1", "话费余额"),
                    node("n3", "n1", "56.90 元"),
                    node("n4", "n0", text = "本月电费", cls = "LinearLayout"),
                    node("n5", "n4", "电费"),
                    node("n6", "n4", "确认缴费", clickable = true),
                ),
            )
        val cardValue =
            Selector(textContains = "元", cardWith = Selector(text = "话费余额")).find(model)
        assertEquals("n3", cardValue?.id)
        val underCard =
            Selector(text = "56.90 元", parent = Selector(cls = "LinearLayout")).find(model)
        assertEquals("n3", underCard?.id)
        val withinSibling = Selector(text = "确认缴费", within = Selector(text = "电费")).find(model)
        assertNull(withinSibling)
        val withinParent =
            Selector(text = "确认缴费", within = Selector(text = "本月电费")).find(model)
        assertEquals("n6", withinParent?.id)
        val valueTarget = Selector(text = "56.90 元").find(model)?.let { clickableTarget(model, it) }
        assertEquals("n0", valueTarget?.id)
        val clickTarget = Selector(text = "确认缴费").find(model)?.let { clickableTarget(model, it) }
        assertEquals("n6", clickTarget?.id)
    }

    @Test
    fun appliesIndexViewIdClassAndEnabledRules() {
        val model =
            screen(
                listOf(
                    node("n0", null, cls = "LinearLayout"),
                    node("n1", "n0", "30 元", cls = "android.widget.Button", clickable = true),
                    node("n2", "n0", "30 元", cls = "android.widget.Button", clickable = true),
                    node("n3", "n0", "隐藏", enabled = false),
                    node("n4", "n0", "领取", viewId = "com.example.test:id/claim", clickable = true),
                    node("n5", "n0", "￥100.00立即支付", cls = "Button", clickable = true),
                    node("n6", "n0", "￥0.00立即支付", cls = "Button", clickable = true),
                ),
            )
        assertEquals("n1", Selector(text = "30 元").find(model)?.id)
        assertEquals("n2", Selector(text = "30 元", index = 1).find(model)?.id)
        assertNull(Selector(text = "30 元", index = 2).find(model))
        assertNotNull(Selector(viewId = "claim").find(model))
        assertNotNull(Selector(viewId = "com.example.test:id/claim").find(model))
        assertNotNull(Selector(cls = "Button").find(model))
        assertNotNull(Selector(cls = "android.widget.Button").find(model))
        assertNull(Selector(text = "隐藏").find(model))
        assertNull(Selector(text = "隐藏", enabled = true).find(model))
        assertEquals("n1", Selector(textContains = "30", clickable = true).find(model)?.id)
        assertEquals(
            "n5",
            Selector(
                textContains = "立即支付",
                notTextContains = "￥0.00",
                cls = "Button",
                clickable = true,
            ).find(model)?.id,
        )
        assertNull(Selector(textContains = "立即支付", notTextContains = "立即支付").find(model))
    }

    @Test
    fun matchesScreenListsAndForbiddenText() {
        val model = screen(listOf(node("n0", null, "领福利"), node("n1", "n0", "生活缴费")))
        assertTrue(ScreenMatch(allTextContains = listOf("领福利", "生活缴费")).matches(model))
        assertFalse(ScreenMatch(allTextContains = listOf("领福利", "电费")).matches(model))
        assertTrue(ScreenMatch(anyTextContains = listOf("电费", "生活缴费")).matches(model))
        assertFalse(ScreenMatch(notTextContains = "生活缴费").matches(model))
        assertTrue(
            ScreenMatch(textContains = "生活", notTextContains = "电费", clickable = false)
                .matches(model),
        )
        assertFalse(ScreenMatch(textContains = "生活", clickable = true).matches(model))
        assertFalse(ScreenMatch(allTextContains = listOf("领福利")).matches(screen(emptyList())))
    }

    @Test
    fun moduleRunnerRefusesSecureScreensAndRespectsNumericState() {
        val action =
            ActionDefinition(
                id = "go",
                label = "Go",
                icon = "home",
                style = ActionStyle.Normal,
                hue = null,
                confirm = null,
                steps = emptyList(),
                state = emptyMap(),
            )
        val view = ViewDefinition("Home", null, emptyList(), listOf(action), Layout.List)
        val module =
            ModuleDefinition(
                id = "com.example.test",
                name = "Test",
                version = "1.0.0",
                api = 1,
                packages = listOf("com.example.test"),
                author = "tester",
                license = "MIT",
                description = "test module",
                home = "home",
                screens =
                    listOf(
                        ScreenDefinition(
                            id = "home",
                            match = ScreenMatch(text = "Home"),
                            whenState = mapOf("amount" to 30),
                            view = view,
                        ),
                    ),
            )
        val runner = ModuleRunner(module)
        val visible = screen(listOf(node("n0", null, "Home")))
        assertEquals("home", runner.render(visible, mapOf("amount" to 30.0))?.matched)
        assertNull(runner.render(visible, mapOf("amount" to 31)))
        assertNull(runner.render(visible, emptyMap()))
        val secure = screen(listOf(node("n0", null, "Home"), node("n1", "n0", password = true)), secure = true)
        assertNull(runner.render(secure, mapOf("amount" to 30)))
        assertNull(runner.match(secure, mapOf("amount" to 30)))
        assertThrows(ProtocolException::class.java) {
            runner.act(
                visible,
                "go",
                mapOf("amount" to 30, "big" to "x".repeat(3000)),
            )
        }
    }

    @Test
    fun parsesScreenJsonAndRejectsPasswordLeaks() {
        val model =
            screen(
                listOf(
                    node("n0", null, "Home", viewId = "com.example.test:id/home"),
                    node("n1", "n0", "56.90 元", desc = "话费余额"),
                ),
            )
        val json = screenModelToJsonString(model)
        assertEquals(model, parseScreenModel(json))
        val leaked =
            json.replace("\"password\": false", "\"password\": true")
                .replace("\"secure\": false", "\"secure\": true")
        assertThrows(ProtocolException::class.java) { parseScreenModel(leaked) }
        val insecure = json.replace("\"password\": false", "\"password\": true")
        assertThrows(ProtocolException::class.java) { parseScreenModel(insecure) }
    }

    @Test
    fun serializesSelectorsAndState() {
        val selector =
            Selector(
                textContains = "元",
                notTextContains = "0.00",
                cardWith = Selector(text = "话费余额"),
                index = 1,
            )
        val json = selectorToJson(selector)
        assertEquals("元", json.getString("textContains"))
        assertEquals("0.00", json.getString("notTextContains"))
        assertEquals(1, json.getInt("index"))
        assertEquals("话费余额", json.getJSONObject("cardWith").getString("text"))
        val state = mapOf("b" to 2, "a" to "x", "c" to true)
        val stateJson = stateToJson(state)
        assertEquals(state, stateFromJson(stateJson))
        assertTrue(stateBytes(state) < MAX_STATE_BYTES)
    }
}
