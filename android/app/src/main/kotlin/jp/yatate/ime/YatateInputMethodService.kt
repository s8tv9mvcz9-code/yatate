package jp.yatate.ime

import android.inputmethodservice.InputMethodService
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import java.io.File

// 矢立 — Android の殻（`InputMethodService`）。
//
// **ここは薄い。** 打鍵の意味も変換も旧字も決めるのは核（Rust）で、
// この class が引き受けるのは Android の作法だけ——`InputConnection` へ
// 未確定文字列を置き、確定文字列を挿し込む。
//
// TSF の composition・IMKit の marked text・Android の composing text は
// **呼び名が違ふだけで同じもの**である（core/src/session.rs）。
//
// ## 外付け鍵盤も受ける
//
// Android は iOS のキーボード拡張と違ひ、**ハードキーを受け取れる**
// （`onKeyDown`）。ゆゑに硝子の二行配列と原器の物理鍵盤の両方が、
// 同じ一つの核へ入る。

class YatateInputMethodService : InputMethodService() {

    private var session: Core.Session? = null
    private var board: FutakudariView? = null

    /// 矢立が自分で書いた今の段落（情緒の色を量るためだけ。欄の文は読まない）。
    private val kakitome = Kakitome()

    /// 由来の欄で見てゐる候補の番号（変換中の候補を長押ししたとき）。
    private var yuraiIndex = -1

    /// 覚え（選び直した変換・読みと字だけ）を仕舞ふファイル。アプリの内部の領域だけに置き、
    /// 外へは送らない。自動バックアップに載らない `noBackupFilesDir` に置く（アプリも
    /// AndroidManifest で `allowBackup="false"`）。機種を替へると覚えは引き継がれない。
    private val oboeFile: File get() = File(noBackupFilesDir, "oboe.tsv")

    override fun onCreate() {
        super.onCreate()
        session = Core.Session().also { s ->
            runCatching { oboeFile.readText() }.getOrNull()?.let { s.loadOboe(it) }
        }
    }

    override fun onDestroy() {
        session?.close()
        session = null
        super.onDestroy()
    }

    override fun onCreateInputView(): View {
        val v = FutakudariView(this)
        v.onKana = { kana -> session?.let { apply(it.kana(kana)) } }
        v.onConvert = { op(Op.CONVERT) }
        v.onCommit = { op(Op.COMMIT) }
        v.onDelete = { deleteOrBackspace() }
        v.onNigori = { op(Op.NIGORI) }
        v.onNextCandidate = { op(Op.NEXT_CAND) }
        v.onChooseCandidate = { i -> session?.let { apply(it.choose(i)) } }
        // 綴りの代案 — 確定せずに注目文節の読みを差し替へ、変換し直す。戻す鍵で元の読みへ
        v.onDaian = { i -> session?.let { s -> s.daian.getOrNull(i)?.let { apply(s.swapYomi(it)) } } }
        v.onRevertDaian = { op(Op.REVERT_YOMI) }
        // 候補の長押し — その候補の由来（ふりがなと出典）を鍵の場所に出す。選びはしない
        v.onCandidateDetail = { i ->
            v.yurai = session?.candidateYurai(i)
            yuraiIndex = i
            v.yuraiLearned = session?.isLearned(i) == true
        }
        // 覚え — 長押しした語を忘れる／全部消す（二度押しは鍵盤の側で見る）
        v.onForgetYurai = { session?.let { s -> if (yuraiIndex >= 0) apply(s.forget(yuraiIndex)) } }
        v.onClearOboe = {
            session?.clearOboe()
            saveOboe()
            v.yurai = null
            redraw()
        }
        v.onSymbol = { text -> symbol(text) }
        v.onSpace = { hankaku -> direct(if (hankaku) " " else "　") }
        // 改行は入力欄の動作（検索・送信）があればそれになる（InputMethodService.sendKeyChar）
        v.onEnter = {
            sendKeyChar('\n')
            kakitome.kaku("\n")
            redraw()
        }
        board = v
        redraw()
        return v
    }

    /// 横に倒しても、欄を写した全画面の編集面には替へない。鍵盤は画面の六割までなので元の欄が見える。
    /// （全画面の編集面は、欄の文を Android から取り寄せて写す。矢立は他のアプリの文を取り寄せない。）
    override fun onEvaluateFullscreenMode(): Boolean = false

    /// 入力欄が替はつた。抱へてゐた未確定は持ち越さない。
    override fun onStartInput(info: EditorInfo?, restarting: Boolean) {
        super.onStartInput(info, restarting)
        session?.reset()
        // パスワード欄・「個人の学習をしないで」と頼まれた欄では覚えない（使ひもしない）
        val oboeru = info == null || mayLearn(info.inputType, info.imeOptions)
        session?.setLearning(oboeru)
        kakitome.aratameru(ireru = oboeru)
        currentInputConnection?.finishComposingText()
        redraw()
    }

    override fun onFinishInput() {
        session?.reset()
        currentInputConnection?.finishComposingText()
        super.onFinishInput()
    }

    // ── 外付け鍵盤（原器）──────────────────────────────────
    //
    // 硝子と違ひ、こちらは**原器の鍵の文字**を核へ渡す。
    // 位置で引くべきだが、Android の `KeyEvent` は配列を通した後の
    // `unicodeChar` しか素直には出さないので、まづは文字で引く
    // （物理配列の取り違への検出は M8-b へ送る。README に書いてある）。
    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        val s = session ?: return super.onKeyDown(keyCode, event)

        if (s.isComposing) {
            when (keyCode) {
                KeyEvent.KEYCODE_SPACE -> { op(Op.CONVERT); return true }
                KeyEvent.KEYCODE_ENTER -> { op(Op.COMMIT); return true }
                KeyEvent.KEYCODE_ESCAPE -> { op(Op.CANCEL); return true }
                KeyEvent.KEYCODE_DEL -> { op(Op.BACKSPACE); return true }
                // Shift+Delete（前方削除）は選んでゐる語を覚えから忘れる
                KeyEvent.KEYCODE_FORWARD_DEL ->
                    if (event.isShiftPressed) { op(Op.FORGET_CHOSEN); return true }
                KeyEvent.KEYCODE_DPAD_LEFT ->
                    { op(if (event.isShiftPressed) Op.SHRINK else Op.FOCUS_PREV); return true }
                KeyEvent.KEYCODE_DPAD_RIGHT ->
                    { op(if (event.isShiftPressed) Op.GROW else Op.FOCUS_NEXT); return true }
                // Shift+↓ は綴りの代案を送る（確定せずに読みを差し替へる）、Shift+↑ は元の綴りへ
                KeyEvent.KEYCODE_DPAD_DOWN ->
                    { op(if (event.isShiftPressed) Op.CYCLE_TSUZURI else Op.NEXT_CAND); return true }
                KeyEvent.KEYCODE_DPAD_UP ->
                    { op(if (event.isShiftPressed) Op.REVERT_YOMI else Op.PREV_CAND); return true }
            }
        }

        // Ctrl / Alt が押されてゐれば手を出さない（短絡キーを奪はない）
        if (event.isCtrlPressed || event.isAltPressed) {
            return super.onKeyDown(keyCode, event)
        }
        val ch = event.unicodeChar.toChar()
        if (ch.code == 0) return super.onKeyDown(keyCode, event)

        val act = s.key(ch)
        if (act == Act.PASSTHROUGH) return super.onKeyDown(keyCode, event)
        apply(act)
        return true
    }

    // ── 核の指示を画面へ移す ──────────────────────────────
    private fun op(o: Int) {
        session?.let { apply(it.op(o)) }
    }

    /// 英数・記号の面の一打。仮名の踊り字（ゝ ゞ 〳〵 …）は打ちかけの読みへ積む
    /// （「こ ゝ ろ」→ 心。核の core/src/odoriji.rs）。ほかは未確定を確定してから欄へ送る。
    private fun symbol(text: String) {
        val s = session ?: return
        if (s.isComposing && text in KANA_ODORIJI) {
            apply(s.kana(text))
            return
        }
        direct(text)
    }

    /// 未確定があれば確定してから、字を欄へそのまま送る。
    private fun direct(text: String) {
        val s = session ?: return
        if (s.isComposing) op(Op.COMMIT)
        currentInputConnection?.commitText(text, 1)
        kakitome.kaku(text)
        redraw()
    }

    /// 未確定が無いときの削除は、アプリの一字消しへ返す。
    private fun deleteOrBackspace() {
        val s = session ?: return
        if (s.isComposing) {
            op(Op.BACKSPACE)
        } else {
            currentInputConnection?.deleteSurroundingText(1, 0)
            kakitome.kesu()
            redraw()
        }
    }

    private fun apply(act: Int) {
        val s = session ?: return
        val ic = currentInputConnection ?: return
        when (act) {
            Act.UPDATE -> ic.setComposingText(s.preedit, 1)
            Act.SWALLOW -> Unit
            Act.PASSTHROUGH -> Unit
            Act.COMMIT -> {
                val kaita = s.committed
                ic.setComposingText(kaita, 1)
                ic.finishComposingText()
                kakitome.kaku(kaita)
            }
            // 確定した上で、続けて新しい未確定が立つてゐる
            Act.COMMIT_THEN_UPDATE -> {
                val kaita = s.committed
                ic.setComposingText(kaita, 1)
                ic.finishComposingText()
                kakitome.kaku(kaita)
                ic.setComposingText(s.preedit, 1)
            }
            Act.CANCEL -> {
                ic.setComposingText("", 1)
                ic.finishComposingText()
            }
        }
        redraw()
    }

    /// 覚えが変はつてゐれば仕舞ひ直す（書けなければ諦める。打鍵は止めない）。
    private fun saveOboe() {
        val s = session ?: return
        if (!s.takeOboeDirty()) return
        runCatching { oboeFile.writeText(s.oboeTsv) }
    }

    private fun redraw() {
        val s = session ?: return
        saveOboe()
        board?.let {
            // 核は候補を新字體で持つ。見える所は、確定した時の正字を先に見せる
            it.preedit = Core.seiji(s.preedit)
            it.focusRange = s.focusRange
            it.candidates = s.candidates.map(Core::seiji)
            it.chosenCandidate = s.chosen
            it.kehai = s.kehai
            it.daian = s.daian
            it.swappedFrom = s.swappedFrom
            // 打てば由来の欄は閉ぢる（見てゐた候補はもう無いかもしれない）
            it.yurai = null
            it.iro = Core.iro(kakitome.text, s.preedit, henkanChu = s.candidates.isNotEmpty())
            it.yuraiLearned = false
            it.oboeCount = s.oboeCount
            yuraiIndex = -1
        }
    }

    private companion object {
        /// 読みへ積む踊り字（國語の規則表の「踊り字」のうち仮名を繰り返すもの。iOS の殻と同じ）。
        val KANA_ODORIJI = setOf("ゝ", "ゞ", "ヽ", "ヾ", "〳〵", "〴〵")
    }
}
