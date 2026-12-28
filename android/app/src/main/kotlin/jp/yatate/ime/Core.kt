package jp.yatate.ime

// 核（Rust）への橋。**ここに頭脳は無い。**
//
// 打鍵の意味・変換・旧字確定はすべて `yatate_core` が決める。Kotlin 側は
// 描くことと Android の作法だけを引き受ける（docs/ime/cross-platform.md §4）。
//
// Android は JNI、iOS / macOS は C ABI を通して同じ核を呼ぶ。

/// 核が返す指示。**番号は `android/rust/src/lib.rs` の `ACT_*` と一致する。**
object Act {
    const val UPDATE = 0            // 未確定文字列が変はつた
    const val SWALLOW = 1           // 食つたが見た目は変はらない
    const val PASSTHROUGH = 2       // 矢立の鍵でない
    const val COMMIT = 3            // 確定した
    const val COMMIT_THEN_UPDATE = 4 // 確定し、続けて新しい未確定が立つてゐる
    const val CANCEL = 5            // 捨てて閉ぢる
}

/// 引数を取らぬ操作。**番号は `nativeOp` の分岐と一致する。**
object Op {
    const val CONVERT = 0
    const val COMMIT = 1
    const val CANCEL = 2
    const val BACKSPACE = 3
    const val FOCUS_PREV = 4
    const val FOCUS_NEXT = 5
    const val SHRINK = 6
    const val GROW = 7
    const val PREV_CAND = 8
    const val NEXT_CAND = 9
    const val UNCONVERT = 10
    /** 注目文節で選んでゐる表記を覚えから忘れる（外付け鍵盤の Shift+Delete）。 */
    const val FORGET_CHOSEN = 13
    /** 「゛」の鍵 — 打ちかけの末尾の字を、濁點・半濁點・小書きの次の形へ替へる。 */
    const val NIGORI = 14
    /** 直前の綴りの差し替へを取り消し、元の読みへ戻す（変換中のまま）。 */
    const val REVERT_YOMI = 11
    /** 綴りの代案を順に送る（外付け鍵盤の Shift+↓）。尽きたら元の読みへ戻る。 */
    const val CYCLE_TSUZURI = 12
}

/// 一つの行（ぎゃう）— 核の五十音表から来る。**殻は配列表を持たない。**
///
/// 持つてしまふと「図と実際の打鍵がずれる」事故が起きる。核が唯一の出所である。
data class Gyo(
    val name: String,
    val seion: List<String?>,
    val daku: List<String?>?,
    val ko: List<String?>?,
) {
    /// 段と逸らしから仮名を引く。空きスロットは null（何も入力しない）。
    fun kana(dan: Int, deflect: Deflect): String? {
        if (dan !in 0..4) return null
        return when (deflect) {
            Deflect.NONE -> seion[dan]
            Deflect.DAKU -> daku?.get(dan)
            Deflect.KO -> ko?.get(dan)
        }
    }
}

/// 逸らし — 書き下ろしスライド中の横方向の意味。
/// 濁点は字の右肩に打たれるものだから、右への逸らしが濁点になる。
enum class Deflect { NONE, DAKU, KO }

/// 五十音の地図（核から取る）。`extra` は機能列に置く行（踊り字 ゝ・ヽ・〳〵）。
class Layout(val first: List<Gyo>, val second: List<Gyo>, val extra: List<Gyo> = emptyList()) {
    val all: List<Gyo> get() = first + second
}

object Core {
    init {
        System.loadLibrary("yatate_android")
    }

    // ── JNI（`android/rust/src/lib.rs`）─────────────────────
    private external fun nativeNew(): Long
    private external fun nativeFree(ptr: Long)
    private external fun nativeKey(ptr: Long, codepoint: Int): Int
    private external fun nativeKana(ptr: Long, kana: String): Int
    private external fun nativeOp(ptr: Long, op: Int): Int
    private external fun nativeChoose(ptr: Long, index: Int): Int
    private external fun nativeReset(ptr: Long)
    private external fun nativePreedit(ptr: Long): String
    private external fun nativeCommitted(ptr: Long): String
    private external fun nativeCandidates(ptr: Long): String
    private external fun nativeFocusRange(ptr: Long): String
    private external fun nativeIsComposing(ptr: Long): Boolean
    private external fun nativeChosen(ptr: Long): Int
    private external fun nativeKehai(ptr: Long): String
    private external fun nativeGojuon(): String
    private external fun nativeLines(): String
    private external fun nativeYurai(yomi: String, surface: String): String
    private external fun nativeSeiji(text: String): String
    private external fun nativeHoshi(joutai: Int, dx: Float, dy: Float): Int
    private external fun nativeCandidateYurai(ptr: Long, index: Int): String
    private external fun nativeKigou(): String
    private external fun nativeIro(kakareta: String, uchikake: String, henkanChu: Boolean): String
    private external fun nativeForget(ptr: Long, index: Int): Int
    private external fun nativeIsLearned(ptr: Long, index: Int): Boolean
    private external fun nativeOboeTsv(ptr: Long): String
    private external fun nativeLoadOboe(ptr: Long, tsv: String)
    private external fun nativeOboeDirty(ptr: Long): Boolean
    private external fun nativeOboeCount(ptr: Long): Int
    private external fun nativeSetLearning(ptr: Long, on: Boolean)
    private external fun nativeClearOboe(ptr: Long)
    private external fun nativeSwapYomi(ptr: Long, spelling: String): Int
    private external fun nativeDaian(ptr: Long): String
    private external fun nativeSwappedFrom(ptr: Long): String

    /// 五十音の地図を核から組む。
    fun layout(): Layout = parseLayout(nativeGojuon(), nativeLines())

    /// 記号の面（常用・約物・符號・漢數・算用・半角）を核から組む（core/src/yakumono.rs。iOS と同じ表）。
    fun kigou(): List<KigouMen> = parseKigou(nativeKigou())

    /// 情緒の色。`kakareta` は**矢立が自分で書いた**今の段落だけを渡す。`uchikake` が仮名のまま
    /// （`henkanChu` が偽）なら、核が変換した形にして量る。
    fun iro(kakareta: String, uchikake: String, henkanChu: Boolean): Iro =
        parseIro(nativeIro(kakareta, uchikake, henkanChu))

    /// 星の運筆 — 觸れた所からの差（dp、下と右が正）を順に渡す。初めは 0、返る數の下の三ビットが段。
    fun hoshi(joutai: Int, dx: Float, dy: Float): Int = nativeHoshi(joutai, dx, dy)

    /// 確定した時と同じ正字へ。候補と打ちかけを、確定の前から正字で見せる。
    fun seiji(text: String): String = nativeSeiji(text)

    /// 読み `yomi` で表記 `surface` の候補の由来（ふりがなと出典）。表記が空なら null。
    fun yurai(yomi: String, surface: String): Yurai? = parseYurai(nativeYurai(yomi, surface))

    /// 一つの入力欄ぶんの状態機械。**閉ぢ忘れると Rust 側が漏れる。**
    class Session : AutoCloseable {
        private var ptr: Long = nativeNew()

        private fun alive(): Long {
            check(ptr != 0L) { "閉ぢた Session を使つてゐる" }
            return ptr
        }

        /// 原器の一打（仮名ではなく**原器の鍵の文字**）。外付け鍵盤用。
        fun key(ch: Char): Int = nativeKey(alive(), ch.code)

        /// 仮名を直に積む（**二行配列はこちら**。原器の写像を経ない）。
        fun kana(kana: String): Int = nativeKana(alive(), kana)

        fun op(op: Int): Int = nativeOp(alive(), op)
        fun choose(index: Int): Int = nativeChoose(alive(), index)

        // ── 覚え（選び直した変換・読みと字だけ。core/src/oboe.rs）──
        /// 注目文節の `index` 番の候補を覚えから忘れる。
        fun forget(index: Int): Int = nativeForget(alive(), index)
        /// 注目文節の `index` 番の候補を覚えてゐるか。
        fun isLearned(index: Int): Boolean = nativeIsLearned(alive(), index)
        /// 覚えを仕舞ふ形で（殻は自分のファイルにだけ書く。外へは送らない）。
        val oboeTsv: String get() = nativeOboeTsv(alive())
        fun loadOboe(tsv: String) = nativeLoadOboe(alive(), tsv)
        /// 覚えが変はつたか（読むと降りる）。
        fun takeOboeDirty(): Boolean = nativeOboeDirty(alive())
        val oboeCount: Int get() = nativeOboeCount(alive())
        /// この欄で覚えるか（パスワード欄・覚えるなと言はれた欄では false）。
        fun setLearning(on: Boolean) = nativeSetLearning(alive(), on)
        fun clearOboe() = nativeClearOboe(alive())

        /// 注目文節の読みを綴りの代案 `spelling` へ差し替へて変換し直す（**確定はしない**）。
        fun swapYomi(spelling: String): Int = nativeSwapYomi(alive(), spelling)

        /// 注目文節の**綴りの代案**（歴史的仮名遣ひの綴り・漢字は含まない）。普通の候補とは別に見せる。
        val daian: List<String>
            get() = nativeDaian(alive()).let { if (it.isEmpty()) emptyList() else it.split('\n') }

        /// 直前の差し替へで替へられた元の綴り（戻る鍵の名）。戻せないなら空。
        val swappedFrom: String get() = nativeSwappedFrom(alive())
        fun reset() = nativeReset(alive())

        val preedit: String get() = nativePreedit(alive())
        val committed: String get() = nativeCommitted(alive())
        val isComposing: Boolean get() = nativeIsComposing(alive())
        val chosen: Int get() = nativeChosen(alive())
        /// 墨の氣配 — 次の一打の濃淡（iOS・web と同じ核の分布）。
        val kehai: Kehai get() = parseKehai(nativeKehai(alive()))

        /// 注目してゐる文節の候補。無ければ空。
        val candidates: List<String>
            get() = nativeCandidates(alive()).let {
                if (it.isEmpty()) emptyList() else it.split('\n')
            }

        /// 注目文節の `index` 番の候補の由来（長押しで見せる）。選びはしない。
        /// 読みは核がその文節の読みを使ふので、殻は番号だけ渡す。候補が無ければ null。
        fun candidateYurai(index: Int): Yurai? = parseYurai(nativeCandidateYurai(alive(), index))

        /// 注目文節が未確定文字列の何文字目から何文字か（下線を引き分けるため）。
        val focusRange: Pair<Int, Int>
            get() {
                val cols = nativeFocusRange(alive()).split('\t')
                if (cols.size != 2) return 0 to 0
                return (cols[0].toIntOrNull() ?: 0) to (cols[1].toIntOrNull() ?: 0)
            }

        override fun close() {
            if (ptr != 0L) {
                nativeFree(ptr)
                ptr = 0L
            }
        }
    }
}

// ── 覚えてよい欄か ──────────────────────────────────────────

/// この欄で覚えてよいか。パスワード欄と、アプリが「個人の学習をしないで」と
/// 頼んだ欄（`IME_FLAG_NO_PERSONALIZED_LEARNING`・シークレットタブなど）では覚えない。
/// `EditorInfo` の数だけを見るので JVM の試験から叩ける。
internal fun mayLearn(inputType: Int, imeOptions: Int): Boolean {
    val cls = inputType and android.text.InputType.TYPE_MASK_CLASS
    val variation = inputType and android.text.InputType.TYPE_MASK_VARIATION
    val secret = when (cls) {
        android.text.InputType.TYPE_CLASS_TEXT -> variation in setOf(
            android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD,
            android.text.InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD,
            android.text.InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD,
        )
        android.text.InputType.TYPE_CLASS_NUMBER ->
            variation == android.text.InputType.TYPE_NUMBER_VARIATION_PASSWORD
        else -> false
    }
    val noLearning =
        imeOptions and android.view.inputmethod.EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING != 0
    return !secret && !noLearning
}

// ── 作業帯の並び（綴りの鍵と候補）──────────────────────────────

/// 作業帯に並ぶ一つ。`index` は種類ごとの番号（候補なら候補の番号、代案なら代案の番号）。
data class BarItem(val label: String, val kind: Kind, val index: Int) {
    enum class Kind {
        /** 元の綴りへ戻す鍵（↶ こんごう）。 */
        REVERT,
        /** 綴りの代案（押すと確定せずに読みを差し替へ、変換し直す）。 */
        DAIAN,
        /** 普通の変換候補。 */
        CANDIDATE,
    }
}

/// 作業帯に並べる順 — **綴りの鍵を頭に、普通の候補と分けて**置く（iOS の殻と同じ）。
/// 候補は先頭の `maxCandidates` 個まで。
internal fun barItems(
    candidates: List<String>,
    daian: List<String>,
    swappedFrom: String,
    maxCandidates: Int = 4,
): List<BarItem> = buildList {
    if (swappedFrom.isNotEmpty()) add(BarItem("↶ $swappedFrom", BarItem.Kind.REVERT, 0))
    daian.forEachIndexed { i, d -> add(BarItem("綴 $d", BarItem.Kind.DAIAN, i)) }
    candidates.take(maxCandidates).forEachIndexed { i, c ->
        add(BarItem(c, BarItem.Kind.CANDIDATE, i))
    }
}

// ── 墨の氣配 ────────────────────────────────────────────────

/// 次の一打の濃淡。鍵は行の名（あ〜わ）か ん・、・。 で指す。墨は 0…1。
class Kehai(
    val ink: Map<String, Float> = emptyMap(),
    /// 行の中の五段の墨（梯子の下地）。
    val dan: Map<String, List<Float>> = emptyMap(),
    /// 筆脈の先（最も濃い鍵）。無地なら null。
    val peak: String? = null,
)

/// 核の `ActionField::to_tsv` を読む（iOS の `Kehai.parse` と同じ書式）。知らない行は飛ばす。
internal fun parseKehai(tsv: String): Kehai {
    val ink = HashMap<String, Float>()
    val dan = HashMap<String, List<Float>>()
    var peak: String? = null
    for (line in tsv.split('\n')) {
        val c = line.split('\t')
        when {
            c[0] == "peak" && c.size == 3 -> peak = c[2]
            c[0] == "ink" && c.size == 4 -> c[3].toFloatOrNull()?.let { ink[c[2]] = it }
            c[0] == "dan" && c.size == 7 ->
                dan[c[1]] = c.drop(2).map { it.toFloatOrNull() ?: 0f }
        }
    }
    return Kehai(ink, dan, peak)
}

/// 作業帯の一つと、その場所（作業帯の左端からの画素）。
data class BarSlot(val item: BarItem, val left: Float, val right: Float)

/// 綴りの鍵を頭に、続けて選んでゐる候補の組（四件づつ。[ConversionBar.slots]）を並べる。
///
/// 選んでゐる候補の場所（長くても幅の半分まで）を先に取り置き、綴りの鍵はその残りに入る分だけ出す。
/// 最初の鍵は幅が足りなくても出す（表示だけ縮める）——硝子の上ではここからしか綴りを替へられない。
internal fun barSlots(
    candidates: List<String>,
    chosen: Int,
    daian: List<String>,
    swappedFrom: String,
    width: Float,
    gap: Float,
    measure: (String) -> Float,
): List<BarSlot> {
    if (width <= 0f) return emptyList()
    val active = candidates.getOrNull(chosen) ?: candidates.firstOrNull()
    val room = width - (active?.let { minOf(measure(it), width / 2f) + gap } ?: 0f)
    val out = ArrayList<BarSlot>()
    var x = 0f
    for (item in barItems(emptyList(), daian, swappedFrom)) {
        val end = x + measure(item.label)
        if (end > room && (out.isNotEmpty() || room <= 0f)) break
        out.add(BarSlot(item, x, minOf(end, room)))
        x = minOf(end, room) + gap
    }
    for (s in ConversionBar.slots(candidates, chosen, width - x, gap) { measure(it) }) {
        out.add(BarSlot(BarItem(candidates[s.index], BarItem.Kind.CANDIDATE, s.index), x + s.left, x + s.right))
    }
    return out
}

// ── TSV の読み取り（**Kotlin 側で唯一の論理**なので試験で縛る）──────
//
// 核が吐く形:
//   五十音  行の名 \t 面(sei|daku|ko) \t 段0 … 段4   （空きは空文字）
//   並び    first \t あ \t か \t さ \t た \t な
//
// `object` の外に出してあるのは、`System.loadLibrary` を呼ばずに
// JVM の単体試験から叩けるやうにするためである。
internal fun parseLayout(gojuonTsv: String, linesTsv: String): Layout {
    val planes = HashMap<String, HashMap<String, List<String?>>>()
    for (line in gojuonTsv.lineSequence()) {
        if (line.isBlank()) continue
        val c = line.split('\t')
        if (c.size < 7) continue
        val slots = (2..6).map { c[it].ifEmpty { null } }
        planes.getOrPut(c[0]) { HashMap() }[c[1]] = slots
    }

    fun gyo(name: String): Gyo? {
        val p = planes[name] ?: return null
        val sei = p["sei"] ?: return null
        return Gyo(name, sei, p["daku"], p["ko"])
    }

    var first = emptyList<Gyo>()
    var second = emptyList<Gyo>()
    var extra = emptyList<Gyo>()
    for (line in linesTsv.lineSequence()) {
        if (line.isBlank()) continue
        val c = line.split('\t')
        val names = c.drop(1).filter { it.isNotEmpty() }
        val gyos = names.mapNotNull { gyo(it) }
        when (c[0]) {
            "first" -> first = gyos
            "second" -> second = gyos
            "extra" -> extra = gyos
        }
    }
    return Layout(first, second, extra)
}

// ── 記号の面 ──────────────────────────────────────────
//
// 核が吐く形（Apple の殻の `yatate_kigou_men` と同じ）: 一行一段 `頁の名 \t 字 \t 字 …`。
// 同じ名の行が続く間が一つの頁。並びは核が持ち、殻は描くだけ（二枚目の地図を作らない）。

/// 記号の面の一頁。
data class KigouMen(val name: String, val rows: List<List<String>>)

/// 記号の面の TSV を読む。字の無い行は黙つて捨てる。
internal fun parseKigou(tsv: String): List<KigouMen> {
    val out = ArrayList<KigouMen>()
    for (line in tsv.lineSequence()) {
        val c = line.split('\t')
        if (c.size < 2 || c[0].isEmpty()) continue
        val keys = c.drop(1).filter { it.isNotEmpty() }
        if (keys.isEmpty()) continue
        val last = out.lastOrNull()
        if (last != null && last.name == c[0]) {
            out[out.size - 1] = KigouMen(last.name, last.rows + listOf(keys))
        } else {
            out.add(KigouMen(c[0], listOf(keys)))
        }
    }
    return out
}

// ── 候補の由来（ふりがなと出典）──────────────────────────
//
// 候補を長押しすると、その候補の字ごとの読み（歴史的仮名遣ひ）と、どの辞書・どの規則
// （契沖・宣長・文語文法・『廣韻』の音韻地位と國語の規則表の行・新字体→旧字体の対応表）に
// 拠つたかを見せる。**頭脳は核に在る**（core/src/yurai.rs）。端末の中だけで決まり、通信しない。
//
// 核が吐く形（Apple の殻の `yatate_yurai` と同じ）:
//   表記（舊字體） \t 読み
//   ruby \t 字 \t 読み          読みが空なら仮名（振らない）
//   src  \t 種類 \t 出典の名 \t 中身

/// ふりがなの一区切り。`yomi` が空なら仮名（振らない）。
data class Rubi(val moji: String, val yomi: String)

/// 出典の一行。
data class Shutten(
    /// 種類（jisho・kanazukai・katsuyo・jion・reigai・kokugo・kyuji）。
    val kind: String,
    /// 出典の名。
    val mei: String,
    /// この候補で何に拠つたか。
    val naiyou: String,
)

/// 候補ひとつの由来。
data class Yurai(
    /// 確定する表記（舊字體）。
    val surface: String,
    /// 打ち手の読み（歴史的仮名遣ひ）。
    val yomi: String,
    val rubi: List<Rubi>,
    val shutten: List<Shutten>,
)

/// 由来の TSV を読む。一行目が無い（表記が空だつた）なら null。
///
/// `parseLayout` と同じく `object` の外に置き、JVM の単体試験から叩けるやうにしてある。
/// 知らない行・列の足りない行は黙つて捨てる（核が行を足しても古い殻が落ちない）。
internal fun parseYurai(tsv: String): Yurai? {
    val rows = tsv.lineSequence().filter { it.isNotEmpty() }.map { it.split('\t') }.toList()
    val head = rows.firstOrNull() ?: return null
    if (head.size < 2) return null
    val rubi = ArrayList<Rubi>()
    val shutten = ArrayList<Shutten>()
    for (row in rows.drop(1)) {
        when {
            row[0] == "ruby" && row.size >= 3 -> rubi.add(Rubi(row[1], row[2]))
            row[0] == "src" && row.size >= 4 -> shutten.add(Shutten(row[1], row[2], row[3]))
        }
    }
    return Yurai(head[0], head[1], rubi, shutten)
}
