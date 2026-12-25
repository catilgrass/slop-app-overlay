package com.catilgrass.slopovl

import android.content.Context
import android.content.SharedPreferences

internal object Prefs {
    const val FILE = "slop_prefs"
    const val KEY_DEV_MODE = "dev_mode"
    const val KEY_BALL_X = "ball_x"
    const val KEY_BALL_Y = "ball_y"

    fun shared(context: Context): SharedPreferences =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    fun devMode(context: Context): Boolean =
        shared(context).getBoolean(KEY_DEV_MODE, false)
}
