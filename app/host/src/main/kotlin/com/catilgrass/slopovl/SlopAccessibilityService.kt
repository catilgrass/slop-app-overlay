package com.catilgrass.slopovl

import android.accessibilityservice.AccessibilityService
import android.view.accessibility.AccessibilityEvent

class SlopAccessibilityService : AccessibilityService() {
    override fun onAccessibilityEvent(event: AccessibilityEvent?) {}

    override fun onInterrupt() {}
}
