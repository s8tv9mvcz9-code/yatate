package jp.yatate.ime

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PointF
import android.graphics.RectF
import android.graphics.Typeface
import android.text.StaticLayout
import android.text.TextPaint
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

// 二行配列（ふたくだり）— 硝子の鍵盤。iOS の FutakudariView の写しである。
//
// 行の鍵は 10 個だけ置き、**段は星の運筆で選ぶ**（core/src/hoshi.rs）。觸れると金の星が出る。
// 離せば あ段、上へ一畫で い、左へ一畫で う、其處から折り返せば え・お。
// 濁點・半濁點・小書きは「゛」の鍵で、直前の字を替へる。
//
//   第二の行（画面左）      第一の行（画面右）
//     は ま や ら わ          あ か さ た な
//
// **この View は配列表を持たない。** 描くのは核（Core.layout()）が返した表だけで、
// 「図と実際の打鍵がずれる」事故は起きやうが無い。
//
// 原器（物理鍵盤の縦組五十音配列）とは別物である。硝子には硝子の作法があり、
// 二行配列は原器を硝子へ折り畳んだものにあたる（docs/ime/layout.md）。
//
// ## 候補の由来
//
// 作業帯の候補は**触れれば選ぶ**、**長押し（0.45 秒）すればその候補の由来**——字ごとの
// ふりがな（歴史的仮名遣ひ）と、拠つた辞書・規則——を**鍵の場所に**出す（iOS と同じ作法）。
// 鍵盤の高さは変へない。「閉ぢる」か、次の一打（下段の鍵・外付け鍵盤・候補を選ぶ）で閉ぢる。
// 由来を決めるのは核（core/src/yurai.rs）で、この View は貰つたものを明朝で描くだけである。
//
// ## 踊り字の鍵
//
// 仮名の面の左の列（iOS の機能列と同じ場所）の一番上に踊り字の鍵（核の `gojuon::ODORI`）を置く。
// 行の鍵と同じ作法で ゝ（あ段）・ヽ（い段）・〳〵（う段）、「゛」で ゞ・ヾ・〴〵。字は打ちかけの読みへ積み、核が開いて変換する
// （こ ゝ ろ → 心・いろ 〳〵 → 色々。core/src/odoriji.rs）。原器の第二面（^: ^; ^l ^k）と同じ字である。
//
// その下に ん・ー・、・。 の鍵（iOS の機能列と同じ四つ）。打ちかけの読みへ積む。
// 小書き（っ ゃ ぃ ゅ ぇ ょ）・半濁點・濁點（ゔ・ヷヸヹヺ も）は「゛」の鍵で出す。
//
// 候補と由来の字は**康熙字典以來の活字の字形**（一點明體、[Kouki]）で出す（iOS と同じ）。
// 書體が資源に無ければ明朝（Typeface.SERIF）に落ちる。

/// 鍵盤の面 — 仮名（二行配列）・英数・記号（iOS の `Men` と同じ三つ）。
enum class Men(val label: String) {
    KANA("かな"), EISU("英數"), KIGOU("記號");

    /// 主の切り替への先 — かなと記號だけを行き來する（英數からは、かなへ戾る）。鍵には先の名を書く。
    val next: Men
        get() = if (this == KANA) KIGOU else KANA

    /// 脇の切り替への先 — 英數は、記號の面から出し入れする。かなの面には脇の鍵を置かない。
    val waki: Men?
        get() = when (this) {
            KANA -> null
            EISU -> KIGOU
            KIGOU -> EISU
        }
}

class FutakudariView(context: Context) : View(context) {

    /// 仮名が決まつた（殻が核へ渡す）。
    var onKana: ((String) -> Unit)? = null
    /// 「゛」の鍵（直前の打ちかけの字を、濁點・半濁點・小書きへ巡らせる）。
    var onNigori: (() -> Unit)? = null
    /// 機能キー。
    var onCommit: (() -> Unit)? = null
    var onConvert: (() -> Unit)? = null
    var onDelete: (() -> Unit)? = null
    var onNextCandidate: (() -> Unit)? = null
    var onChooseCandidate: ((Int) -> Unit)? = null
    /// 綴りの代案を押した（殻が核へ渡し、確定せずに読みを差し替へる）。
    var onDaian: ((Int) -> Unit)? = null
    /// 元の綴りへ戻す鍵を押した。
    var onRevertDaian: (() -> Unit)? = null
    /// 候補を長押しした（殻がその候補の由来を核から取つて [yurai] へ入れる）。選びはしない。
    var onCandidateDetail: ((Int) -> Unit)? = null
    /// 由来の欄で「この語を忘れる」を押した（長押しした語を覚えから外す）。
    var onForgetYurai: (() -> Unit)? = null
    /// 由来の欄で「覚えを消す」を二度押した（覚えを全部消す）。
    var onClearOboe: (() -> Unit)? = null
    /// 英数・記号の面の一打（殻が、未確定を確定してから欄へ送る。仮名の踊り字は読みへ積む）。
    var onSymbol: ((String) -> Unit)? = null
    /// 未確定が無いときの空白（英数の面なら半角）。
    var onSpace: ((Boolean) -> Unit)? = null
    /// 未確定が無いときの改行（入力欄の動作——検索・送信——があればそれ）。
    var onEnter: (() -> Unit)? = null

    /// 墨の氣配（次の一打の濃淡）。描くだけで、濃さは核が決める。
    var kehai: Kehai = Kehai()
        set(v) { field = v; invalidate() }

    /// 最後に触れた鍵の名（筆脈の起点）。
    private var lastKey: String? = null

    /// 殻が入れ替へる表示（核から来たものをそのまま持つ）。
    var focusRange: Pair<Int, Int> = 0 to 0
        set(v) { field = v; invalidate() }
    var preedit: String = ""
        set(v) { field = v; invalidate() }
    var candidates: List<String> = emptyList()
        set(v) {
            removeCallbacks(longPress)
            candPress = -1
            field = v
            invalidate()
        }
    var chosenCandidate: Int = 0
        set(v) { field = v; invalidate() }
    /// 注目文節の綴りの代案（普通の候補とは別に、作業帯の頭へ点線の枠で出す）。
    var daian: List<String> = emptyList()
        set(v) { field = v; invalidate() }
    /// 差し替へる前の綴り（空なら戻る鍵を出さない）。
    var swappedFrom: String = ""
        set(v) { field = v; invalidate() }

    /// 長押しした候補の由来。null なら鍵を出す。殻は打てば null へ戻す（見てゐた候補は
    /// もう無いかもしれない）。
    /// 由来の欄で見てゐる語を覚えてゐるか（「この語を忘れる」を出す）。
    var yuraiLearned: Boolean = false
        set(v) { field = v; invalidate() }
    /// 覚えてゐる対の数（「覚えを消す」を出すか）。
    var oboeCount: Int = 0
        set(v) { field = v; invalidate() }
    /// 「覚えを消す」を一度押して構へてゐる（もう一度で消す）。
    private var clearArmed = false

    var yurai: Yurai? = null
        set(v) {
            field = v
            clearArmed = false
            yuraiScroll = 0f
            yuraiBlocks = null
            invalidate()
        }

    /// 書いてゐる文の情緒の色。地・鍵・縁・差し色を染める。立たなければ紙と墨のまま。
    var iro: Iro = Iro.MUJI
        set(v) {
            if (field == v) return
            field = v
            someru(v.hiru)
            invalidate()
        }

    private val layoutTable: Layout = Core.layout()

    /// 記号の面の頁（核の表 core/src/yakumono.rs。iOS と同じ）。
    private val kigouMen: List<KigouMen> = Core.kigou()

    /// いまの面。主の鍵で かな と 記號 を行き來し、英數は記號の面の脇の鍵から。
    private var men = Men.KANA
    /// 英数の面の大文字（一打で降りる）。
    private var shift = false
    /// 記号の面の頁。記号の面へ入るたびに一頁目（約物）から。
    private var kigouPage = 0
    /// 押してゐる英数・記号の鍵。
    private var gridPress: GridKey? = null

    // ── 触れてゐる最中の状態 ──────────────────────────────
    private var pressed: Gyo? = null
    private var startX = 0f
    private var startY = 0f
    /// 行の鍵に觸れてからの一筆（觸れた所が始め）。段の讀み取りは核（core/src/hoshi.rs）がする。
    private val ato = ArrayList<PointF>()
    private var hoshi = 0

    // ── 候補の押し方（触れれば選ぶ・長押しで由来）───────────────
    /// 押してゐる候補の番号。押してゐなければ -1。**選ぶのは指を離した時**にする
    /// （押した途端に選ぶと、長押しと区別が付かない）。
    private var candPress = -1
    private var candLongFired = false
    private val touchSlop = ViewConfiguration.get(context).scaledTouchSlop
    private val longPress = Runnable {
        // 長押しの由来は普通の候補だけ（綴りの鍵は仮名なので見せる由来が無い）
        val item = bar().getOrNull(candPress)?.item
        if (item != null && item.kind == BarItem.Kind.CANDIDATE) {
            candLongFired = true
            performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
            onCandidateDetail?.invoke(item.index)
        }
    }

    /// 作業帯の並びと場所（綴りの鍵が頭、続いて候補）。描くのも触れるのもこれで引く。
    private fun bar(): List<BarSlot> =
        barSlots(candidates, chosenCandidate, daian, swappedFrom, width - 32f, 28f) {
            candPaint.measureText(it)
        }

    // ── 由来の欄の状態 ────────────────────────────────────
    private var yuraiScroll = 0f
    private var yuraiMaxScroll = 0f
    private var panelDrag = false
    private var panelLastY = 0f
    private var closePressed = false
    /// 由来の欄の覚えの鍵（0 無し・1 忘れる・2 全部消す）を押してゐる。
    private var oboePressed = 0
    /// 出典の行を折り返したもの（幅と由来が変はるまで使ひ回す）。
    private var yuraiBlocks: List<Pair<StaticLayout, Float>>? = null

    // ── 寸法 ──────────────────────────────────────────────
    private var barH = 0f          // 作業帯（未確定＋候補）
    private var keyH = 0f
    private var colW = 0f
    private var fnW = 0f           // 仮名の面の左の列（踊り字・ん・ー・、・。）
    private var funcH = 0f

    private val paperPaint = Paint().apply { isAntiAlias = true }
    private val keyPaint = Paint().apply { isAntiAlias = true }
    private val textPaint = Paint().apply {
        isAntiAlias = true
        textAlign = Paint.Align.CENTER
    }
    private val fringePaint = Paint().apply {
        isAntiAlias = true
        textAlign = Paint.Align.CENTER
    }

    private val inkPaint = Paint().apply { isAntiAlias = true }
    private val hoshiPath = Path()
    private val hoshiPaint = Paint().apply {
        isAntiAlias = true
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val hoshiMoji = TextPaint().apply {
        isAntiAlias = true
        textAlign = Paint.Align.CENTER
        color = Color.WHITE
    }
    private val hitsuPath = Path()
    private val hitsuPaint = Paint().apply {
        isAntiAlias = true
        style = Paint.Style.STROKE
        strokeWidth = 2f * context.resources.displayMetrics.density
        strokeCap = Paint.Cap.ROUND
        color = USUI_HITSU
    }

    /// 英数・記号の鍵の字。
    private val gridPaint = Paint().apply {
        isAntiAlias = true
        textAlign = Paint.Align.CENTER
        color = Color.rgb(0x25, 0x22, 0x1E)
    }

    /// 康熙字典以來の活字の字形（一點明體）。無ければ明朝。
    private val kouki: Typeface = Kouki.typeface(context)

    /// 作業帯の候補。量る（[candidateAt]）のも描く（[drawBar]）のもこの筆で。
    private val candPaint = TextPaint().apply {
        isAntiAlias = true
        typeface = kouki
        textAlign = Paint.Align.LEFT
    }

    // 紙と墨の色。情緒の色が立てば [iro] の setter が核の一揃ひへ差し替へる
    private var paper = Color.rgb(0xF7, 0xF4, 0xEC)
    private var sumi = Color.rgb(0x25, 0x22, 0x1E)
    private var keyFace = Color.rgb(0xFF, 0xFD, 0xF8)
    private var keyEdge = Color.rgb(0xD8, 0xD1, 0xC2)
    private var accent = Color.rgb(0x8A, 0x6B, 0x3D)
    private var usuzumi = Color.rgb(0x6A, 0x63, 0x58)
    private var slipFace = Color.rgb(0xEC, 0xE3, 0xD0)
    /// 綴りの鍵の枠（点線）。普通の候補と見分けるため。
    private val tsuzuriFrame = Paint().apply {
        isAntiAlias = true
        style = Paint.Style.STROKE
        strokeWidth = 2f
        color = Color.rgb(0x6A, 0x63, 0x58)
        pathEffect = android.graphics.DashPathEffect(floatArrayOf(6f, 4f), 0f)
    }

    // 由来の欄は**明朝**（一點明體）で描く（ふりがなと出典は書物の文字である）。
    // StaticLayout は描く時に筆を参照するので、折り返しに使ふ筆は他で書き換へない。
    private val rubyPaint = TextPaint().apply {
        isAntiAlias = true
        typeface = kouki
        textAlign = Paint.Align.CENTER
    }
    private val meiPaint = TextPaint().apply {
        isAntiAlias = true
        typeface = Typeface.create(kouki, Typeface.BOLD)
        color = accent
    }
    private val naiyouPaint = TextPaint().apply {
        isAntiAlias = true
        typeface = kouki
        color = sumi
    }
    private val notePaint = TextPaint().apply {
        isAntiAlias = true
        typeface = kouki
        color = usuzumi
    }
    private val closePaint = TextPaint().apply {
        isAntiAlias = true
        typeface = Typeface.create(kouki, Typeface.BOLD)
        textAlign = Paint.Align.CENTER
        color = sumi
    }

    /// 色を差し替へる。この鍵盤は明るい画面の一枚だけなので、核の一揃ひも明るい方を使ふ。
    private fun someru(s: Someiro?) {
        paper = s?.ji ?: Color.rgb(0xF7, 0xF4, 0xEC)
        keyFace = s?.men ?: Color.rgb(0xFF, 0xFD, 0xF8)
        keyEdge = s?.fuchi ?: Color.rgb(0xD8, 0xD1, 0xC2)
        slipFace = s?.fuchi ?: Color.rgb(0xEC, 0xE3, 0xD0)
        accent = s?.sashi ?: Color.rgb(0x8A, 0x6B, 0x3D)
        usuzumi = s?.sumi ?: Color.rgb(0x6A, 0x63, 0x58)
        sumi = if (s == null) Color.rgb(0x25, 0x22, 0x1E) else Color.rgb(0x14, 0x12, 0x10)
        gridPaint.color = sumi
        meiPaint.color = accent
        naiyouPaint.color = sumi
        notePaint.color = usuzumi
        tsuzuriFrame.color = usuzumi
    }

    /// 色の札 — 伝統色の丸と名。作業帯の右肩、打ちかけに掛からない時だけ出す。
    private fun drawIroFuda(canvas: Canvas) {
        val s = iro.hiru ?: return
        val h = barH * 0.40f
        fringePaint.textSize = barH * 0.26f
        val w = fringePaint.measureText(iro.mei) + h * 1.7f
        val r = RectF(width - w - 10f, barH * 0.08f, width - 10f, barH * 0.08f + h)
        textPaint.textSize = barH * 0.42f
        if (16f + textPaint.measureText(preedit) < r.left - 12f) {
            keyPaint.color = s.fuchi
            canvas.drawRoundRect(r, h / 2, h / 2, keyPaint)
            val cx = r.left + h * 0.62f
            keyPaint.color = s.sashi
            canvas.drawCircle(cx, r.centerY(), h * 0.34f, keyPaint)
            keyPaint.color = iro.hex
            canvas.drawCircle(cx, r.centerY(), h * 0.27f, keyPaint)
            fringePaint.color = sumi
            fringePaint.textAlign = Paint.Align.LEFT
            canvas.drawText(
                iro.mei, cx + h * 0.55f, r.centerY() + fringePaint.textSize * 0.36f, fringePaint
            )
        }
        fringePaint.textAlign = Paint.Align.CENTER
        fringePaint.textSize = barH * 0.30f
        textPaint.textSize = keyH * 0.46f
    }

    /// 高さを自分で決める。
    ///
    /// 入力方式の窓は中身に合はせて縮む窓で、`View` の既定（`getDefaultSize`）は「ここまで広がつてよい」と
    /// 言はれるとその上限いつぱいを取る。決めないと画面を丸ごと覆ひ、書いてゐる欄が見えなくなる。
    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val dm = resources.displayMetrics
        val h = Takasa.kimeru(dm.widthPixels, dm.heightPixels, dm.density)
        setMeasuredDimension(getDefaultSize(suggestedMinimumWidth, widthSpec), resolveSize(h, heightSpec))
    }

    override fun onSizeChanged(w: Int, h: Int, ow: Int, oh: Int) {
        super.onSizeChanged(w, h, ow, oh)
        barH = h * 0.16f
        funcH = h * 0.14f
        keyH = (h - barH - funcH) / 5f
        fnW = w * 0.15f
        colW = (w - fnW) / 2f
        textPaint.textSize = keyH * 0.46f
        fringePaint.textSize = barH * 0.30f
        candPaint.textSize = barH * 0.32f
        meiPaint.textSize = keyH * 0.24f
        naiyouPaint.textSize = keyH * 0.28f
        notePaint.textSize = keyH * 0.28f
        yuraiBlocks = null
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(longPress)
        super.onDetachedFromWindow()
    }

    // ── 描く ──────────────────────────────────────────────
    override fun onDraw(canvas: Canvas) {
        paperPaint.color = paper
        canvas.drawRect(0f, 0f, width.toFloat(), height.toFloat(), paperPaint)

        drawBar(canvas)
        drawIroFuda(canvas)

        val y = yurai
        if (y != null) {
            // 候補を長押しした — 鍵の場所にその候補の由来を出す（高さは変へない）
            drawYurai(canvas, y)
        } else if (men != Men.KANA) {
            // 英数・記号の面 — 行キーの場所（高さは変へない）に四段で並べる
            drawGrid(canvas)
        } else {
            // 左の列 — 踊り字・ん・ー・、・。
            drawKanaColumn(canvas)
            // 行キー — 左が第二の行、右が第一の行（縦書きの紙面に合はせる）
            for (row in 0 until 5) {
                layoutTable.second.getOrNull(row)?.let { drawGyo(canvas, it, 0, row) }
                layoutTable.first.getOrNull(row)?.let { drawGyo(canvas, it, 1, row) }
            }
        }

        if (yurai == null && men == Men.KANA) drawHitsumyaku(canvas)
        drawFunctionRow(canvas)
        pressed?.let { drawHoshi(canvas, it) }
    }

    private fun drawBar(canvas: Canvas) {
        textPaint.color = sumi
        textPaint.textAlign = Paint.Align.LEFT
        val ts = barH * 0.42f
        textPaint.textSize = ts
        val focus = ConversionBar.focus(preedit, focusRange.first, focusRange.second)
        val left = focus?.let { textPaint.measureText(preedit, 0, it[0]) } ?: 0f
        val right = focus?.let { textPaint.measureText(preedit, 0, it[1]) }
            ?: textPaint.measureText(preedit)
        val shift = (right + 32f - width).coerceAtLeast(0f)
        val origin = 16f - if (focus == null) shift else minOf(left, shift)
        canvas.drawText(preedit, origin, barH * 0.44f, textPaint)
        if (focus != null) {
            keyPaint.color = accent
            canvas.drawRect(origin + left, barH * 0.48f, origin + right, barH * 0.52f, keyPaint)
        }

        // 綴りの鍵（点線の枠）と候補（四件づつの組）。触れると選べる、候補は長押しで由来。
        bar().forEachIndexed { n, slot ->
            val item = slot.item
            val candidate = item.kind == BarItem.Kind.CANDIDATE
            val on = n == candPress || (candidate && item.index == chosenCandidate)
            candPaint.color = if (on) accent else usuzumi
            val x = 16f + slot.left
            if (!candidate) {
                val r = RectF(x - 6f, barH * 0.58f, 16f + slot.right + 6f, barH * 0.96f)
                canvas.drawRoundRect(r, 6f, 6f, tsuzuriFrame)
            }
            val label = android.text.TextUtils.ellipsize(
                item.label, candPaint, slot.right - slot.left + 0.01f,
                android.text.TextUtils.TruncateAt.END
            )
            canvas.drawText(label.toString(), x, barH * 0.85f, candPaint)
        }
        textPaint.textAlign = Paint.Align.CENTER
        textPaint.textSize = keyH * 0.46f

        keyPaint.color = keyEdge
        canvas.drawRect(0f, barH - 1f, width.toFloat(), barH, keyPaint)
    }

    private fun drawPanelKey(canvas: Canvas, r: RectF, label: String, on: Boolean) {
        keyPaint.color = if (on) accent else slipFace
        canvas.drawRoundRect(r, 10f, 10f, keyPaint)
        closePaint.textSize = r.height() * 0.40f
        closePaint.color = if (on) paper else sumi
        canvas.drawText(label, r.centerX(), r.centerY() + closePaint.textSize * 0.35f, closePaint)
    }

    private fun gyoRect(col: Int, row: Int): RectF {
        val pad = 4f
        val l = fnW + col * colW + pad
        val t = barH + row * keyH + pad
        return RectF(l, t, l + colW - pad * 2, t + keyH - pad * 2)
    }

    private fun drawGyo(canvas: Canvas, gyo: Gyo, col: Int, row: Int) {
        val r = gyoRect(col, row)
        keyPaint.color = if (pressed?.name == gyo.name) slipFace else keyFace
        canvas.drawRoundRect(r, 10f, 10f, keyPaint)
        keyPaint.color = keyEdge
        canvas.drawRoundRect(r, 10f, 10f, Paint(keyPaint).apply {
            style = Paint.Style.STROKE
            strokeWidth = 1.5f
        })
        drawInk(canvas, r, kehai.ink[gyo.name])
        textPaint.color = sumi
        canvas.drawText(gyo.name, r.centerX(), r.centerY() + textPaint.textSize * 0.35f, textPaint)
    }

    /// 鍵の墨 — 次に来やすい鍵ほど濃く沈む（iOS の `Sumi.ink` と同じ濃さ）。字の下に敷く。
    private fun drawInk(canvas: Canvas, r: RectF, ink: Float?) {
        if (ink == null || ink <= 0f) return
        // 情緒の色が立てば墨の色だけ替へる（濃さは iPhone・web と同じ 0.42）
        val some = iro.hiru
        val a = (255 * (if (some == null) 0.26f else 0.42f) * ink.coerceIn(0f, 1f)).roundToInt()
        inkPaint.color = ((some?.sumi ?: Color.BLACK) and 0xFFFFFF) or (a shl 24)
        canvas.drawRoundRect(r, 10f, 10f, inkPaint)
    }

    /// 仮名の面の鍵の場所（行キーと、左の列の ん・、・。）。
    private fun kanaKeyRect(name: String): RectF? {
        for (row in 0 until 5) {
            if (layoutTable.second.getOrNull(row)?.name == name) return gyoRect(0, row)
            if (layoutTable.first.getOrNull(row)?.name == name) return gyoRect(1, row)
        }
        return kanaColumnKeys().firstOrNull { it.gyo == null && it.label == name }?.rect
    }

    /// 筆脈 — 最後に触れた鍵から、最も濃い鍵へ走る淡い一画（撓みは iOS と同じ）。
    private fun drawHitsumyaku(canvas: Canvas) {
        val from = lastKey ?: return
        val to = kehai.peak ?: return
        if (from == to) return
        val a = kanaKeyRect(from) ?: return
        val b = kanaKeyRect(to) ?: return
        val (ax, ay) = a.centerX() to a.centerY()
        val (bx, by) = b.centerX() to b.centerY()
        hitsuPaint.color = iro.hiru?.let { (it.sashi and 0xFFFFFF) or (0xD9 shl 24) } ?: USUI_HITSU
        hitsuPath.reset()
        hitsuPath.moveTo(ax, ay)
        hitsuPath.quadTo(
            (ax + bx) / 2 + (ay - by) * 0.12f, (ay + by) / 2 + (bx - ax) * 0.12f, bx, by
        )
        canvas.drawPath(hitsuPath, hitsuPaint)
    }

    /// 金の星 — 觸れた所が星の右下の角（あ段）で、一筆書きの線をなぞつた先の角が段になる。
    /// 色は制帽（濃紺の地・緋の輪・金の星）で、情緒の色には染まらない。寸法は web・iPhone と同じ。
    private fun drawHoshi(canvas: Canvas, gyo: Gyo) {
        val moto = ato.firstOrNull() ?: return
        val dp = resources.displayMetrics.density
        // 低い鍵盤では、入り切る大きさに縮める
        val k = dp * minOf(1f, height / (170f * dp))
        val r = 52f * k
        fun kx(i: Int) = r * cos(Math.toRadians(KADO[i])).toFloat()
        fun ky(i: Int) = -r * sin(Math.toRadians(KADO[i])).toFloat()
        val nx = moto.x - kx(0)
        val ny = moto.y - ky(0)
        // 端で切れる時は、星と跡を一緒に内へ寄せる（讀み取りは指の所のまま）
        val soto = r + 32f * k
        val ox = nx.coerceIn(soto, maxOf(soto, width - soto))
        val oy = ny.coerceIn(soto, maxOf(soto, height - soto))

        fun nuru(iro: Int) {
            hoshiPaint.style = Paint.Style.FILL
            hoshiPaint.color = iro
        }
        fun fuchi(iro: Int, w: Float) {
            hoshiPaint.style = Paint.Style.STROKE
            hoshiPaint.color = iro
            hoshiPaint.strokeWidth = w
        }
        nuru(KON)
        canvas.drawCircle(ox, oy, r + 30f * k, hoshiPaint)
        fuchi(HI, 9f * k)
        canvas.drawCircle(ox, oy, r + 24f * k, hoshiPaint)

        hoshiPath.reset()
        SEN.forEachIndexed { n, i ->
            if (n == 0) hoshiPath.moveTo(ox + kx(i), oy + ky(i)) else hoshiPath.lineTo(ox + kx(i), oy + ky(i))
        }
        hoshiPath.close()
        nuru(KIN)
        canvas.drawPath(hoshiPath, hoshiPaint)
        fuchi(KIN, 3f * k)
        canvas.drawPath(hoshiPath, hoshiPaint)

        hoshiPath.reset()
        ato.forEachIndexed { n, p ->
            val x = p.x + ox - nx
            val y = p.y + oy - ny
            if (n == 0) hoshiPath.moveTo(x, y) else hoshiPath.lineTo(x, y)
        }
        fuchi(ATO, 6f * k)
        canvas.drawPath(hoshiPath, hoshiPaint)

        for (dan in 0 until 5) {
            val on = dan == (hoshi and 7)
            val x = ox + kx(dan)
            val y = oy + ky(dan)
            nuru(if (on) HI else KON)
            canvas.drawCircle(x, y, (if (on) 20f else 15f) * k, hoshiPaint)
            // 來やすい段ほど、角の縁が太い（墨の氣配）
            val ink = kehai.dan[gyo.name]?.getOrNull(dan) ?: 0f
            fuchi(KIN, (if (on) 3f else 1.5f + 2f * ink) * k)
            canvas.drawCircle(x, y, (if (on) 20f else 15f) * k, hoshiPaint)
            hoshiMoji.textSize = (if (on) 22f else 17f) * k
            canvas.drawText(gyo.seion[dan] ?: "・", x, y + hoshiMoji.textSize * 0.35f, hoshiMoji)
        }
    }

    /// 一筆を始める。
    private fun fude(gyo: Gyo, x: Float, y: Float) {
        pressed = gyo
        ato.clear()
        ato.add(PointF(x, y))
        hoshi = 0
        invalidate()
    }

    /// 指が動いた。**間引かれた點も殘らず渡す**（速い折り返しの先端を取り落とさない）。
    private fun nazoru(event: MotionEvent) {
        for (h in 0 until event.historySize) nazoru(event.getHistoricalX(h), event.getHistoricalY(h))
        nazoru(event.x, event.y)
    }

    private fun nazoru(x: Float, y: Float) {
        val moto = ato.firstOrNull() ?: return
        val dp = resources.displayMetrics.density
        hoshi = Core.hoshi(hoshi, (x - moto.x) / dp, (y - moto.y) / dp)
        ato.add(PointF(x, y))
    }

    // ── 由来の欄 ──────────────────────────────────────────
    //
    //   ┌──────────────────────────────────────┐
    //   │ こむ がう                     ［閉ぢる］│   ふりがな（歴史的仮名遣ひ）
    //   │ 金   剛                              │   表記（舊字體）
    //   │ 字音仮名遣ひ（本居宣長『字音仮字用格』…）│   出典の名
    //   │ 剛 がう — 音韻地位「見開一唐平」…       │   この候補で何に拠つたか
    //   └──────────────────────────────────────┘
    //
    // 行キーの五段ぶんの場所だけを使ふ。下段の鍵は残す（押せば閉ぢて、その鍵が働く）。

    private fun panelRect() = RectF(6f, barH + 6f, width - 6f, height - funcH - 6f)

    /// 「この語を忘れる」の鍵（閉ぢるの左）。覚えてゐる語のときだけ出す。
    private fun forgetRect(): RectF? {
        if (!yuraiLearned) return null
        val c = closeRect()
        val w = c.height() * 3.6f
        return RectF(c.left - 10f - w, c.top, c.left - 10f, c.bottom)
    }

    /// 「覚えを消す」の鍵（忘れるの左、無ければ閉ぢるの左）。覚えが在るときだけ出す。
    private fun clearRect(): RectF? {
        if (oboeCount <= 0) return null
        val right = (forgetRect() ?: closeRect()).left - 10f
        val c = closeRect()
        val w = c.height() * 4.4f
        return RectF(right - w, c.top, right, c.bottom)
    }

    private fun closeRect(): RectF {
        val p = panelRect()
        val pad = keyH * 0.14f
        val h = keyH * 0.55f
        val w = h * 2.6f
        return RectF(p.right - pad - w, p.top + pad, p.right - pad, p.top + pad + h)
    }

    /// 出典の行を欄の幅で折り返す。名（太字）と中身を一つづつ、間合ひ付きで。
    private fun buildBlocks(y: Yurai, w: Int): List<Pair<StaticLayout, Float>> {
        fun lay(text: String, paint: TextPaint): StaticLayout =
            StaticLayout.Builder.obtain(text, 0, text.length, paint, w.coerceAtLeast(1))
                .setIncludePad(false)
                .build()
        val gap = keyH * 0.12f
        if (y.shutten.isEmpty()) {
            return listOf(lay("辭書にも規則にも當たらない形（假名のまま・打ち手の綴りのまま）", notePaint) to 0f)
        }
        val out = ArrayList<Pair<StaticLayout, Float>>()
        for (s in y.shutten) {
            out.add(lay(Core.seiji(s.mei), meiPaint) to 2f)
            out.add(lay(Core.seiji(s.naiyou), naiyouPaint) to gap)
        }
        return out
    }

    private fun drawYurai(canvas: Canvas, y: Yurai) {
        val p = panelRect()
        val pad = keyH * 0.14f
        keyPaint.color = keyFace
        canvas.drawRoundRect(p, 12f, 12f, keyPaint)
        keyPaint.color = keyEdge
        canvas.drawRoundRect(p, 12f, 12f, Paint(keyPaint).apply {
            style = Paint.Style.STROKE
            strokeWidth = 1.5f
        })

        // 閉ぢる
        val c = closeRect()
        keyPaint.color = if (closePressed) accent else slipFace
        canvas.drawRoundRect(c, 10f, 10f, keyPaint)
        closePaint.textSize = c.height() * 0.48f
        closePaint.color = if (closePressed) paper else sumi
        canvas.drawText("閉ぢる", c.centerX(), c.centerY() + closePaint.textSize * 0.35f, closePaint)

        // 覚えの鍵 — 長押しした語を忘れる／覚えを全部消す（二度押しで）
        forgetRect()?.let { drawPanelKey(canvas, it, "この語を忘れる", oboePressed == 1) }
        clearRect()?.let {
            val label = if (clearArmed) "もう一度で全部消す" else "覺えを消す（$oboeCount）"
            drawPanelKey(canvas, it, label, oboePressed == 2)
        }

        // ふりがな付きの表記 — 字（または漢字の並び）の上に読みを小さく。仮名には振らない。
        val rubi = y.rubi.ifEmpty { listOf(Rubi(y.surface, "")) }.map { it.copy(moji = Core.seiji(it.moji)) }
        val avail = c.left - pad - (p.left + pad)
        var mojiSize = keyH * 0.55f
        var rubySize = mojiSize * 0.45f
        val cellGap = 4f
        fun cells(): List<Float> = rubi.map { r ->
            rubyPaint.textSize = mojiSize
            val mw = rubyPaint.measureText(r.moji)
            rubyPaint.textSize = rubySize
            val rw = if (r.yomi.isEmpty()) 0f else rubyPaint.measureText(r.yomi)
            maxOf(mw, rw)
        }
        var widths = cells()
        val total = widths.sum() + cellGap * (widths.size - 1).coerceAtLeast(0)
        if (total > avail && avail > 0f) {
            // 長い表記は欄に収まるまで縮める（はみ出して切れるよりよい）
            val k = avail / total
            mojiSize *= k
            rubySize *= k
            widths = cells()
        }
        val rubyBase = p.top + pad + rubySize
        val mojiBase = rubyBase + mojiSize * 0.95f
        var x = p.left + pad
        rubi.forEachIndexed { i, r ->
            val cx = x + widths[i] / 2f
            if (r.yomi.isNotEmpty()) {
                rubyPaint.textSize = rubySize
                rubyPaint.color = usuzumi
                canvas.drawText(r.yomi, cx, rubyBase, rubyPaint)
            }
            rubyPaint.textSize = mojiSize
            rubyPaint.color = sumi
            canvas.drawText(r.moji, cx, mojiBase, rubyPaint)
            x += widths[i] + cellGap
        }

        // 出典 — 欄に収まらなければ縦に滑らせて読む
        val top = maxOf(mojiBase + mojiSize * 0.3f, c.bottom + pad * 0.5f)
        val bottom = p.bottom - pad * 0.5f
        val textW = (p.width() - pad * 2).toInt()
        val blocks = yuraiBlocks ?: buildBlocks(y, textW).also { yuraiBlocks = it }
        val contentH = blocks.sumOf { (l, g) -> (l.height + g).toDouble() }.toFloat()
        yuraiMaxScroll = (contentH - (bottom - top)).coerceAtLeast(0f)
        yuraiScroll = yuraiScroll.coerceIn(0f, yuraiMaxScroll)

        canvas.save()
        canvas.clipRect(p.left, top, p.right, bottom)
        canvas.translate(p.left + pad, top - yuraiScroll)
        for ((l, g) in blocks) {
            l.draw(canvas)
            canvas.translate(0f, l.height + g)
        }
        canvas.restore()

        // 続きがあることを細い棒で知らせる
        if (yuraiMaxScroll > 0f) {
            val trackH = bottom - top
            val barLen = (trackH * trackH / contentH).coerceAtLeast(16f)
            val barTop = top + (trackH - barLen) * (yuraiScroll / yuraiMaxScroll)
            keyPaint.color = keyEdge
            canvas.drawRoundRect(
                RectF(p.right - 8f, barTop, p.right - 4f, barTop + barLen), 2f, 2f, keyPaint
            )
        }
    }

    /// 機能の鍵。[gyo] が在れば行キーと同じく**書き下ろしで段を選ぶ**鍵（左の列の踊り字）で、[action] は使はない。
    private data class FuncKey(
        val label: String,
        val rect: RectF,
        val gyo: Gyo? = null,
        val action: () -> Unit = {},
    )

    /// 踊り字の行（核の `gojuon::ODORI`）。古い核なら無い。
    private val odori: Gyo? = layoutTable.extra.firstOrNull()

    // 下の段 — 面の切り替へ・変換（未確定が無ければ空白）・次候補・削除・確定（無ければ改行）。
    // どの面でも空白と改行が打てる（以前は未確定が無いと何も起きなかつた）。
    private fun functionKeys(): List<FuncKey> {
        val top = height - funcH
        val waki = men.waki
        val hazure = if (waki == null) 0 else 1
        val w = width / (5f + hazure)
        fun hako(i: Int) = RectF(i * w + 4f, top + 4f, (i + 1) * w - 4f, height - 4f)
        fun r(i: Int) = hako(if (i == 0) 0 else i + hazure)
        val empty = preedit.isEmpty()
        return listOfNotNull(
            FuncKey(men.next.label, r(0)) { switchMen(men.next) },
            waki?.let { FuncKey(it.label, hako(1)) { switchMen(it) } },
            FuncKey(if (empty) "空白" else "變換", r(1)) {
                if (empty) onSpace?.invoke(men == Men.EISU) else onConvert?.invoke()
            },
            FuncKey("次候補", r(2)) { onNextCandidate?.invoke() },
            FuncKey("削除", r(3)) { onDelete?.invoke() },
            FuncKey(if (empty) "改行" else "確定", r(4)) {
                if (empty) onEnter?.invoke() else onCommit?.invoke()
            },
        )
    }

    // 仮名の面の左の列 — 一番上が踊り字（星をなぞつて選ぶ）、その下が ゛・ん・ー・、・。（觸れて積む）。
    // 横置きで低い時は二列に分けて、一つを押せる大きさに保つ（右の列が先）。
    private fun kanaColumnKeys(): List<FuncKey> {
        val takasa = keyH * 5f
        val retsu = if (takasa < 200f * resources.displayMetrics.density) 2 else 1
        val w = fnW / retsu
        val h = takasa * retsu / 6f
        fun r(n: Int): RectF {
            val left = fnW - w * (n % retsu + 1)
            val top = barH + h * (n / retsu)
            return RectF(left + 4f, top + 4f, left + w - 4f, top + h - 4f)
        }
        val keys = ArrayList<FuncKey>()
        odori?.let { keys.add(FuncKey(it.name, r(0), gyo = it)) }
        keys.add(FuncKey("゛", r(keys.size)) { onNigori?.invoke() })
        for (k in listOf("ん", "ー", "、", "。")) {
            keys.add(FuncKey(k, r(keys.size)) {
                lastKey = k
                onKana?.invoke(k)
            })
        }
        return keys
    }

    /// 鍵の札を縱書きの向きで描く（打つ字は元のまま）。「ー」と括弧は立て、句讀點は右上へ寄せ、
    /// 二字より長い名は上から下へ積む。`takasa` は札を收める高さ（積む時に縮める）。
    private fun drawFuda(canvas: Canvas, label: String, x: Float, y: Float, paint: Paint, takasa: Float) {
        val em = paint.textSize
        when {
            label.length > 1 && label.all { it > '\u3000' } -> {
                val okuri = minOf(em * 1.05f, takasa * 0.94f / label.length)
                paint.textSize = okuri / 1.05f
                label.forEachIndexed { i, c ->
                    val cy = y + (i - (label.length - 1) / 2f) * okuri
                    canvas.drawText(c.toString(), x, cy + paint.textSize * 0.35f, paint)
                }
                paint.textSize = em
            }
            label.length == 1 && label[0] in MAWASU -> {
                canvas.save()
                canvas.rotate(90f, x, y)
                canvas.drawText(label, x, y + em * 0.35f, paint)
                canvas.restore()
            }
            label.length == 1 && label[0] in YOSERU ->
                canvas.drawText(label, x + em * 0.55f, y - em * 0.2f, paint)
            // 濁點は字の右肩の形なので、札では眞中へ寄せる
            label == "゛" -> canvas.drawText(label, x + em * 0.28f, y + em * 0.6f, paint)
            else -> canvas.drawText(label, x, y + em * 0.35f, paint)
        }
    }

    private fun drawKanaColumn(canvas: Canvas) {
        for (k in kanaColumnKeys()) {
            keyPaint.color = if (k.gyo != null && pressed === k.gyo) slipFace else keyFace
            canvas.drawRoundRect(k.rect, 10f, 10f, keyPaint)
            keyPaint.color = keyEdge
            canvas.drawRoundRect(k.rect, 10f, 10f, Paint(keyPaint).apply {
                style = Paint.Style.STROKE
                strokeWidth = 1.5f
            })
            if (k.gyo == null) drawInk(canvas, k.rect, kehai.ink[k.label])
            textPaint.color = sumi
            drawFuda(canvas, k.label, k.rect.centerX(), k.rect.centerY(), textPaint, k.rect.height())
        }
    }

    private fun switchMen(saki: Men) {
        men = saki
        shift = false
        kigouPage = 0
        gridPress = null
        pressed = null
        invalidate()
    }

    // ── 英数・記号の面 ────────────────────────────────────
    //
    // 四段。最下段の一番目に ⇧（英数）か頁を替へる鍵（記号、次の頁の名）を置く。終はりに ⌫。
    // 記号は一番目を右端に置き、右から左へ竝べる。英数は QWERTY のまま左から。

    private data class GridKey(val label: String, val rect: RectF, val kind: Int, val text: String)

    private fun gridRows(): List<List<String>> = when (men) {
        Men.EISU -> EISU_ROWS
        Men.KIGOU -> kigouMen.getOrNull(kigouPage)?.rows ?: emptyList()
        Men.KANA -> emptyList()
    }

    private fun gridKeys(): List<GridKey> {
        val rows = gridRows()
        if (rows.isEmpty()) return emptyList()
        val top = barH
        val rowH = (height - barH - funcH) / rows.size
        val out = ArrayList<GridKey>()
        rows.forEachIndexed { r, row ->
            // 最後の段は、頭に頁の鍵（英數なら ⇧ と 數字）、終はりに ⌫。數の列が上の段と揃ふ
            val last = r == rows.size - 1
            val lead = if (!last) 0 else if (men == Men.EISU) 2 else 1
            val kazu = row.size + lead + (if (last) 1 else 0)
            val w = width.toFloat() / kazu
            fun rect(n: Int): RectF {
                val i = if (men == Men.KIGOU) kazu - 1 - n else n
                return RectF(i * w + 3f, top + r * rowH + 3f, (i + 1) * w - 3f, top + (r + 1) * rowH - 3f)
            }
            if (last) {
                if (men == Men.EISU) {
                    out.add(GridKey(if (shift) "⇪" else "⇧", rect(0), KIND_SHIFT, ""))
                    out.add(GridKey("數字", rect(1), KIND_SUUJI, ""))
                } else {
                    val next = kigouMen.getOrNull((kigouPage + 1) % kigouMen.size.coerceAtLeast(1))
                    out.add(GridKey(next?.name ?: "", rect(0), KIND_PAGE, ""))
                }
            }
            row.forEachIndexed { i, ch ->
                val t = if (men == Men.EISU && shift) ch.uppercase() else ch
                out.add(GridKey(t, rect(i + lead), KIND_CHAR, t))
            }
            if (last) out.add(GridKey("⌫", rect(kazu - 1), KIND_ERASE, ""))
        }
        return out
    }

    private fun drawGrid(canvas: Canvas) {
        for (k in gridKeys()) {
            keyPaint.color = when {
                gridPress?.rect == k.rect -> slipFace
                k.kind != KIND_CHAR -> iro.hiru?.fuchi ?: Color.rgb(0xF0, 0xEA, 0xDC)
                else -> keyFace
            }
            canvas.drawRoundRect(k.rect, 8f, 8f, keyPaint)
            keyPaint.color = keyEdge
            canvas.drawRoundRect(k.rect, 8f, 8f, Paint(keyPaint).apply {
                style = Paint.Style.STROKE
                strokeWidth = 1.5f
            })
            gridPaint.textSize = minOf(k.rect.height() * 0.46f, k.rect.width() * 0.62f)
            if (k.label.length > 1) gridPaint.textSize *= 0.8f
            drawFuda(canvas, k.label, k.rect.centerX(), k.rect.centerY(), gridPaint, k.rect.height())
        }
    }

    private fun gridKeyAt(x: Float, y: Float): GridKey? =
        gridKeys().firstOrNull { it.rect.contains(x, y) }

    private fun pressGrid(k: GridKey) {
        when (k.kind) {
            KIND_SHIFT -> shift = !shift
            KIND_ERASE -> onDelete?.invoke()
            KIND_SUUJI -> {
                switchMen(Men.KIGOU)
                kigouPage = kigouMen.indexOfFirst { m -> m.rows.any { "1" in it } }.coerceAtLeast(0)
            }
            KIND_PAGE -> if (kigouMen.isNotEmpty()) kigouPage = (kigouPage + 1) % kigouMen.size
            else -> {
                onSymbol?.invoke(k.text)
                shift = false
            }
        }
        invalidate()
    }

    private fun drawFunctionRow(canvas: Canvas) {
        val keys = functionKeys()
        for (k in keys) {
            // 情緒の色が立つてゐる間は、確定（右端）だけを差し色で塗る
            val some = iro.hiru
            val kakutei = some != null && k === keys.last()
            keyPaint.color = if (kakutei) accent else if (some != null) slipFace else keyFace
            canvas.drawRoundRect(k.rect, 10f, 10f, keyPaint)
            keyPaint.color = keyEdge
            canvas.drawRoundRect(k.rect, 10f, 10f, Paint(keyPaint).apply {
                style = Paint.Style.STROKE
                strokeWidth = 1.5f
            })
            fringePaint.color = if (kakutei) some!!.sashiMoji else sumi
            fringePaint.textAlign = Paint.Align.CENTER
            fringePaint.textSize = barH * 0.30f
            drawFuda(canvas, k.label, k.rect.centerX(), k.rect.centerY(), fringePaint, k.rect.height())
        }
        fringePaint.textSize = barH * 0.30f
    }

    // ── 触る ──────────────────────────────────────────────
    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                val x = event.x
                val y = event.y

                if (y >= height - funcH) {
                    val k = functionKeys().firstOrNull { it.rect.contains(x, y) }
                    // 次の一打で由来の欄は閉ぢる（殻も描き直しで閉ぢるが、ここでも閉ぢておく）
                    if (k != null && yurai != null) yurai = null
                    k?.action?.invoke()
                    return true
                }
                if (y < barH) {
                    candPress = candidateAt(x, y)
                    candLongFired = false
                    startX = x
                    startY = y
                    if (candPress >= 0) {
                        postDelayed(longPress, LONG_PRESS_MS)
                        invalidate()
                    }
                    return true
                }
                if (yurai != null) {
                    // 由来の欄 — 「閉ぢる」か、出典を縦に滑らせるか
                    if (closeRect().contains(x, y)) {
                        closePressed = true
                        invalidate()
                    } else if (forgetRect()?.contains(x, y) == true) {
                        oboePressed = 1
                        invalidate()
                    } else if (clearRect()?.contains(x, y) == true) {
                        oboePressed = 2
                        invalidate()
                    } else {
                        panelDrag = true
                        panelLastY = y
                    }
                    return true
                }
                if (men != Men.KANA) {
                    gridPress = gridKeyAt(x, y)
                    invalidate()
                    return true
                }
                if (x < fnW) {
                    val k = kanaColumnKeys().firstOrNull { it.rect.contains(x, y) } ?: return true
                    val g = k.gyo
                    if (g == null) {
                        k.action()
                        return true
                    }
                    // 踊り字の鍵 — 行の鍵と同じく、星をなぞつて ゝ・ヽ・〳〵 を選ぶ
                    fude(g, x, y)
                    return true
                }
                val col = if (x - fnW < colW) 0 else 1
                val row = ((y - barH) / keyH).toInt().coerceIn(0, 4)
                val line = if (col == 0) layoutTable.second else layoutTable.first
                fude(line.getOrNull(row) ?: return true, x, y)
                return true
            }

            MotionEvent.ACTION_MOVE -> {
                if (candPress >= 0) {
                    // 指が流れたら長押しも選びも取りやめる（候補の上で横に滑らせただけ）
                    if (!candLongFired &&
                        (abs(event.x - startX) > touchSlop || abs(event.y - startY) > touchSlop)
                    ) {
                        removeCallbacks(longPress)
                        candPress = -1
                        invalidate()
                    }
                    return true
                }
                if (panelDrag) {
                    yuraiScroll = (yuraiScroll - (event.y - panelLastY)).coerceIn(0f, yuraiMaxScroll)
                    panelLastY = event.y
                    invalidate()
                    return true
                }
                if (pressed == null) return true
                nazoru(event)
                invalidate()
                return true
            }

            MotionEvent.ACTION_UP -> {
                if (candPress >= 0) {
                    removeCallbacks(longPress)
                    val item = bar().getOrNull(candPress)?.item
                    candPress = -1
                    invalidate()
                    // 長押しで由来を出した後は選ばない。短く触れたなら今までどほり選ぶ
                    if (!candLongFired && item != null) {
                        when (item.kind) {
                            BarItem.Kind.CANDIDATE -> onChooseCandidate?.invoke(item.index)
                            BarItem.Kind.DAIAN -> onDaian?.invoke(item.index)
                            BarItem.Kind.REVERT -> onRevertDaian?.invoke()
                        }
                    }
                    candLongFired = false
                    return true
                }
                if (closePressed) {
                    closePressed = false
                    if (closeRect().contains(event.x, event.y)) yurai = null else invalidate()
                    return true
                }
                if (oboePressed != 0) {
                    val which = oboePressed
                    oboePressed = 0
                    when {
                        which == 1 && forgetRect()?.contains(event.x, event.y) == true ->
                            onForgetYurai?.invoke()
                        which == 2 && clearRect()?.contains(event.x, event.y) == true -> {
                            if (clearArmed) {
                                clearArmed = false
                                onClearOboe?.invoke()
                            } else {
                                clearArmed = true
                            }
                        }
                    }
                    invalidate()
                    return true
                }
                if (panelDrag) {
                    panelDrag = false
                    return true
                }
                val g = gridPress
                if (g != null) {
                    gridPress = null
                    // 押した鍵の上で離した時だけ打つ（滑らせて外したら打たない）
                    if (gridKeyAt(event.x, event.y)?.rect == g.rect) pressGrid(g) else invalidate()
                    return true
                }
                val gyo = pressed ?: return true
                nazoru(event)
                pressed = null
                invalidate()
                val kana = gyo.seion[hoshi and 7] ?: return true
                lastKey = gyo.name
                onKana?.invoke(kana)
                return true
            }

            MotionEvent.ACTION_CANCEL -> {
                removeCallbacks(longPress)
                candPress = -1
                candLongFired = false
                closePressed = false
                oboePressed = 0
                panelDrag = false
                gridPress = null
                pressed = null
                invalidate()
                return true
            }
        }
        return super.onTouchEvent(event)
    }

    /// 作業帯の (x, y) にある並び（[bar]）の番号。無ければ -1。並べ方は [drawBar] と同じ。
    private fun candidateAt(x: Float, y: Float): Int {
        if (y < barH * 0.55f || y >= barH) return -1
        return ConversionBar.hit(
            bar().mapIndexed { n, s -> ConversionBar.Slot(n, s.left, s.right) }, x - 16f
        )
    }

    private companion object {
        // 金の星（web・iPhone と同じ色と形）
        const val KON = 0xFF141B2D.toInt()
        const val HI = 0xFFA3232C.toInt()
        const val KIN = 0xFFE3B341.toInt()
        const val ATO = 0xFFFFF4CF.toInt()

        /// あ・い・う・え・お の角（右が 0 度、上が 90 度）。
        val KADO = doubleArrayOf(-54.0, 90.0, 162.0, 234.0, 18.0)

        /// 一筆書きの順（右下 → 上 → 左下 → 右 → 左）。
        val SEN = intArrayOf(0, 1, 3, 4, 2)

        /// 札を縱に立てる字と、右上へ寄せる字。英字と半角は横のままで正しいので入れない。
        const val MAWASU = "ー〜―…‥「」『』（）〔〕【】〈〉《》［］｛｝"
        const val YOSERU = "、。，"

        /// 長押しと見なすまでの時間。iOS の殻（`onLongPressGesture(minimumDuration: 0.45)`）に揃へる。
        const val LONG_PRESS_MS = 450L

        /// 無地の時の筆脈（黒の二割）
        const val USUI_HITSU = 0x33000000
        const val KIND_CHAR = 0
        const val KIND_SHIFT = 1
        const val KIND_PAGE = 2
        const val KIND_ERASE = 3
        const val KIND_SUUJI = 4

        /// 英数の面の並び（QWERTY。iOS の殻と同じ）。數字は算用數字の頁に在り、最後の段は機能の鍵だけ。
        val EISU_ROWS = listOf(
            listOf("q", "w", "e", "r", "t", "y", "u", "i", "o", "p"),
            listOf("a", "s", "d", "f", "g", "h", "j", "k", "l", "-"),
            listOf("z", "x", "c", "v", "b", "n", "m", ",", ".", "?"),
            emptyList(),
        )
    }
}
