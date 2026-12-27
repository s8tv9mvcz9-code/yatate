package jp.yatate.ime

// 情緒の色 — 書いてゐる文の情調を日本の伝統色に写し、鍵盤を染める一揃ひを受け取る。
//
// **色を決めるのは核（core/src/iro.rs）である。** ここは TSV を Kotlin の形へ移すだけで、
// 語彙の表も混ぜる式も持たない。iPhone と web も同じ口を呼ぶので、同じ文からは同じ色が出る。

/// 鍵盤を染める一揃ひ（ARGB）。どこへ塗るかは [FutakudariView] が決める。
data class Someiro(
    val ji: Int, val men: Int, val fuchi: Int,
    val sumi: Int, val sashi: Int, val sashiMoji: Int,
)

/// 一つの文の情緒の色。[hiru] が null なら無地のまま描く（弱い信号）。
data class Iro(
    val hex: Int, val mei: String, val jouchou: List<String>,
    val hiru: Someiro?, val yoru: Someiro?,
) {
    companion object {
        val MUJI = Iro(0, "", emptyList(), null, null)
    }
}

/// `#RRGGBB` → 不透明の ARGB。形が違へば null（`android.graphics.Color` は JVM の試験で使へない）。
internal fun argb(hex: String): Int? {
    if (hex.length != 7 || hex[0] != '#') return null
    return hex.substring(1).toIntOrNull(16)?.let { it or (0xFF shl 24) }
}

/// 核の TSV（`iro`・`jouchou`・`some` の行）を読む。知らない行・欠けた行は捨てる。
internal fun parseIro(tsv: String): Iro {
    var out = Iro.MUJI
    val moods = ArrayList<String>()
    for (line in tsv.lineSequence()) {
        val c = line.split('\t')
        when {
            c[0] == "iro" && c.size == 6 -> out = out.copy(hex = argb(c[1]) ?: 0, mei = c[2])
            c[0] == "jouchou" && c.size == 4 -> moods.add(c[2])
            c[0] == "some" && c.size == 9 -> {
                val v = c.subList(2, 8).mapNotNull(::argb)
                if (v.size == 6) {
                    val s = Someiro(v[0], v[1], v[2], v[3], v[4], v[5])
                    out = if (c[1] == "yoru") out.copy(yoru = s) else out.copy(hiru = s)
                }
            }
        }
    }
    return out.copy(jouchou = moods)
}

/// **矢立が自分で書いた**今の段落の控へ（色を量るためだけに持つ）。
///
/// 欄の文は読まない（docs/privacy.md）。記憶の上だけに在り、仕舞ひも送りもしない。
/// 欄が替はれば捨て、改行で段落を改める。秘密の欄（[ireru] が偽）では控へない。
internal class Kakitome {
    var text = ""
        private set
    private var ireru = true

    fun aratameru(ireru: Boolean) {
        text = ""
        this.ireru = ireru
    }

    fun kaku(s: String) {
        if (!ireru) return
        text = (text + s).substringAfterLast('\n').takeLast(MAX)
    }

    /// 一字消す。基本多言語面の外の字（二つで一字）を割らない。
    fun kesu() {
        if (text.isEmpty()) return
        val n = Character.charCount(text.codePointBefore(text.length))
        text = text.dropLast(n)
    }

    private companion object {
        const val MAX = 400
    }
}
