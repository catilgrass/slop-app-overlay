package com.catilgrass.slopovl.engine

import org.json.JSONArray
import org.json.JSONObject

internal object JsonAssertions {
    fun assertJsonEquals(expected: Any?, actual: Any?) {
        if (!jsonEquals(expected, actual)) {
            throw AssertionError("JSON differs\nexpected: $expected\nactual: $actual")
        }
    }

    private fun jsonEquals(expected: Any?, actual: Any?): Boolean {
        val left = normalizeNull(expected)
        val right = normalizeNull(actual)
        return when {
            left == null && right == null -> true
            left is JSONObject && right is JSONObject -> objectEquals(left, right)
            left is JSONArray && right is JSONArray -> arrayEquals(left, right)
            left is Number && right is Number -> left.toDouble() == right.toDouble()
            else -> left == right
        }
    }

    private fun normalizeNull(value: Any?): Any? =
        if (value == null || value == JSONObject.NULL) null else value

    private fun objectEquals(expected: JSONObject, actual: JSONObject): Boolean {
        val expectedKeys = expected.keys().asSequence().toSet()
        val actualKeys = actual.keys().asSequence().toSet()
        if (expectedKeys != actualKeys) return false
        return expectedKeys.all { key ->
            jsonEquals(expected.get(key), actual.get(key))
        }
    }

    private fun arrayEquals(expected: JSONArray, actual: JSONArray): Boolean {
        if (expected.length() != actual.length()) return false
        return (0 until expected.length()).all { index ->
            jsonEquals(expected.get(index), actual.get(index))
        }
    }
}
