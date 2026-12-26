package com.catilgrass.slopovl

import android.content.Context
import android.graphics.Typeface

/** Loads the bundled sans-serif face so the host does not inherit a device theme face. */
internal object HostFonts {
    @Volatile private var regularCache: Typeface? = null
    @Volatile private var boldCache: Typeface? = null

    fun regular(context: Context): Typeface =
        regularCache
            ?: synchronized(this) {
                regularCache
                    ?: context.resources.getFont(R.font.slop_sans_regular).also { regularCache = it }
            }

    fun bold(context: Context): Typeface =
        boldCache
            ?: synchronized(this) {
                boldCache
                    ?: context.resources.getFont(R.font.slop_sans_bold).also { boldCache = it }
            }

    fun typeface(context: Context, bold: Boolean): Typeface =
        if (bold) bold(context) else regular(context)
}
