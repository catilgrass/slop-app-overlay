package com.catilgrass.slopovl

import android.app.Activity

class MainActivity : Activity() {
    companion object {
        internal var resumed = false
    }

    override fun onResume() {
        super.onResume()
        resumed = true
    }

    override fun onPause() {
        resumed = false
        super.onPause()
    }
}
