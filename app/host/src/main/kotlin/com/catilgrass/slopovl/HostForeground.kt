package com.catilgrass.slopovl

/** Tracks visible host activities so a reconnecting service keeps overlays off. */
internal object HostForeground {
    private var active = 0

    @Synchronized
    fun enter() {
        active += 1
    }

    @Synchronized
    fun leave() {
        active = (active - 1).coerceAtLeast(0)
    }

    @Synchronized
    fun isActive(): Boolean = active > 0
}
