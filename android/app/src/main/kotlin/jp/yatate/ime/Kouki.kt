package jp.yatate.ime

import android.content.Context
import android.graphics.Typeface

// 康熙字典以來の活字の字形で字を出す書體（一點明體 I.Ming 8.10、IPA フォント使用許諾）。
//
// 端末の明朝（Noto Serif CJK など）は JIS や各地の今の字形なので「漢」の旁の上が廿にならない。
// 候補と由来の字はこの書體で出す（iOS の `ios/YatateKeyboard/Kouki.swift` と同じ理由・同じ書體）。
//
// 書體は約 26MB あるので git に入れない。`ios/scripts/fetch-font.sh` が組む前に
// `app/src/main/assets/fonts/` へ置き（CI の APK の段も呼ぶ）、許諾書も同じ所に添へる。
// 改変せずそのまま同梱する。**無ければ明朝（Typeface.SERIF）に落ちて組める。**

object Kouki {
    /// 資源の中の道。名は iOS・Windows と同じ版（I.Ming 8.10）。
    const val ASSET = "fonts/I.Ming-8.10.ttf"

    @Volatile
    private var cached: Typeface? = null

    /// 一度だけ読む（鍵盤は開くたびに View を作り直すので、ここで使ひ回す）。
    fun typeface(context: Context): Typeface =
        cached ?: synchronized(this) {
            cached ?: load(context).also { cached = it }
        }

    private fun load(context: Context): Typeface =
        try {
            // 資源に無ければ RuntimeException（"Font asset not found"）が来る
            Typeface.createFromAsset(context.applicationContext.assets, ASSET)
        } catch (e: Exception) {
            Typeface.SERIF
        }
}
