package com.catilgrass.slopovl

/**
 * Packages the host never renders a module over.
 *
 * Banks, payment apps and app stores must keep their own screens: a module
 * cannot be trusted to describe them, and a password page must never be
 * covered by an overlay.
 */
internal object SensitivePackages {
    private val packages =
        setOf(
            "com.icbc",
            "com.chinamworld.main",
            "com.android.bankabc",
            "com.chinamworld.bocmbci",
            "com.bankcomm.Bankcomm",
            "cmb.pb",
            "com.yitong.mbank.psbc",
            "com.ecitic.bank.mobile",
            "com.cebbank.mobile.cemb",
            "com.cmbc.cc.mbank",
            "com.spdb.mbank",
            "com.cib.cibmb",
            "com.pingan.paces.ccms",
            "com.cgbchina.xpt",
            "com.hxb.mobile.client",
            "com.bankofbeijing.mobilebanking",
            "com.eg.android.AlipayGphone",
            "com.alipay.android.app",
            "com.unionpay",
            "com.android.vending",
            "com.xiaomi.market",
            "com.huawei.appmarket",
            "com.heytap.market",
            "com.oppo.market",
            "com.bbk.appstore",
            "com.tencent.android.qqdownloader",
            "com.qihoo.appstore",
            "com.wandoujia.phoenix2",
        )

    fun contains(packageName: String): Boolean = packageName in packages
}
