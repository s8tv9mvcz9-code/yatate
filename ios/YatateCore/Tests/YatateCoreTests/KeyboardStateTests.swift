// 硝子の鍵盤の状態（KeyboardState）— 画面の鍵と同じ道を通して、核の何が呼ばれ、
// 入力欄に何が送られるかを縛る。
//
// 1.0 (6) では文節を移す鍵も区切りを動かす鍵も無く、変換すると先頭の文節しか選べなかつた。
// 鍵の配線は拡張の画面に在り、`swift test` から触れなかつたので、状態をここ（YatateCore）へ
// 出して試験する。期待値は**同じ操作を素の Henkan に施した結果**で、語の並びは書かない
// （辞書が育つても壊れない試験にするため）。

import XCTest

@testable import YatateCore

final class KeyboardStateTests: XCTestCase {
    /// 入力欄の代はり — 送られた文・消された字数・印付きの未確定を記録する。
    final class Field {
        var text = ""
        var marked = ""
        var inserts: [String] = []
        var markedCalls: [String] = []

        func attach(_ s: KeyboardState) {
            s.onInsert = { t in
                self.marked = ""  // 印付きの文は確定文で置き換はる
                self.text += t
                self.inserts.append(t)
            }
            s.onMarked = { p in
                self.marked = p
                self.markedCalls.append(p)
            }
            s.onDeleteBackward = {
                if !self.text.isEmpty { self.text.removeLast() }
            }
            s.contextBefore = { self.text }
        }
    }

    private let yomi = "けふはよきてんきなり"

    private func typed() -> (KeyboardState, Field) {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        for ch in yomi { s.tap(String(ch), from: .gyo("あ")) }
        return (s, f)
    }

    func testTypingShowsMarkedTextInTheField() {
        let (s, f) = typed()
        XCTAssertEqual(s.preedit, yomi)
        XCTAssertEqual(f.marked, yomi, "未確定が欄にも印付きで出る")
        XCTAssertEqual(f.text, "", "確定までは欄へ送らない")
    }

    func testNigoriKeyCyclesOnlyTheLastKanaBeforeConversion() {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        s.nigori()
        XCTAssertEqual(f.marked, "", "打ちかけが無ければ何もしない")
        s.tap("は", from: .gyo("は"))
        for k in ["ば", "ぱ", "は"] {
            s.nigori()
            XCTAssertEqual(f.marked, k)
        }
    }

    func testStarStrokesChooseTheDan() {
        func dan(_ kado: [(Double, Double)]) -> Int {
            var h = Hoshi()
            var (x, y) = (0.0, 0.0)
            for (tx, ty) in kado {
                for i in 1...20 {
                    h.susumu(dx: x + (tx - x) * Double(i) / 20, dy: y + (ty - y) * Double(i) / 20)
                }
                (x, y) = (tx, ty)
            }
            return h.dan
        }
        XCTAssertEqual(dan([]), 0)
        XCTAssertEqual(dan([(-31, -94)]), 1)
        XCTAssertEqual(dan([(-80, -58)]), 2)
        XCTAssertEqual(dan([(-31, -94), (-61, 0)]), 3)
        XCTAssertEqual(dan([(-80, -58), (19, -58)]), 4)
    }

    func testKeyLabelsStandUpright() {
        XCTAssertEqual(Tategaki.fuda("ー")?.placement, .rotated)
        XCTAssertEqual(Tategaki.fuda("。")?.text, "\u{FE12}")
        for k in ["ん", "あ", "-", "(", "英數"] { XCTAssertNil(Tategaki.fuda(k), k) }
    }

    func testSecondSegmentCanBeFocusedAndChosen() throws {
        let (s, f) = typed()
        let ref = Henkan()
        ref.insertKana(yomi)

        s.convert()
        ref.convert()
        XCTAssertTrue(s.converting)
        XCTAssertGreaterThan(ref.segments.count, 1, "試験の前提: 文節が二つ以上")
        XCTAssertTrue(s.multiSegment, "◀▶ が出る条件")
        XCTAssertEqual(s.focusStart, 0)

        // ▶ — 二文節目へ
        s.focusNext()
        ref.focusNext()
        XCTAssertEqual(ref.focus, 1)
        XCTAssertEqual(s.focusStart, ref.focusRange.start, "注目が二文節目へ移る")
        XCTAssertGreaterThan(s.focusStart, 0)
        XCTAssertEqual(s.candidates, ref.candidates.map(\.surface), "二文節目の候補が並ぶ")

        // 二文節目の別の候補を選ぶ
        let other = try XCTUnwrap(
            s.candidates.indices.first { s.candidates[$0] != s.candidates[s.chosen] },
            "二文節目に別の候補が無い")
        let before = s.preedit
        s.choose(other)
        ref.choose(other)
        XCTAssertEqual(s.chosen, other)
        XCTAssertEqual(s.preedit, ref.preedit)
        XCTAssertNotEqual(s.preedit, before, "選んだ候補が未確定に出る")
        XCTAssertEqual(f.marked, s.preedit, "欄の印付きの文も替はる")
        XCTAssertTrue(
            s.preedit.hasPrefix(ref.segments[0].surface), "一文節目はそのまま")

        // ◀ — 一文節目へ戻れる
        s.focusPrev()
        XCTAssertEqual(s.focusStart, 0)

        // 確定 — 選んだ形で、旧字が定まつて欄へ
        s.commit()
        XCTAssertEqual(f.inserts.last, ref.commit().committed)
        XCTAssertEqual(f.marked, "")
        XCTAssertTrue(s.isEmpty)
    }

    func testShrinkAndGrowMoveTheBoundary() {
        let (s, f) = typed()
        let ref = Henkan()
        ref.insertKana(yomi)
        s.convert()
        ref.convert()
        let firstYomi = ref.segments[0].yomi

        // 縮 — 一文節目が一字短くなり、溢れた字は次の文節へ
        s.shrinkFocus()
        ref.shrinkFocus()
        XCTAssertEqual(ref.segments[0].yomi.count, firstYomi.count - 1)
        XCTAssertEqual(ref.segments.map(\.yomi).joined(), yomi, "読みは失はれない")
        XCTAssertEqual(s.preedit, ref.preedit)
        XCTAssertEqual(s.focusLength, ref.focusRange.length)
        XCTAssertEqual(s.candidates, ref.candidates.map(\.surface), "縮めた文節の候補")

        // 伸 — 元の長さへ
        s.growFocus()
        ref.growFocus()
        XCTAssertEqual(ref.segments[0].yomi, firstYomi)
        XCTAssertEqual(s.preedit, ref.preedit)

        // 二文節目でも区切りを動かせる
        s.focusNext()
        ref.focusNext()
        s.growFocus()
        ref.growFocus()
        XCTAssertEqual(s.preedit, ref.preedit)
        XCTAssertEqual(s.focusStart, ref.focusRange.start)
        XCTAssertEqual(s.focusLength, ref.focusRange.length)
        XCTAssertEqual(f.marked, s.preedit, "区切りを動かしても欄の印付きの文が追ふ")
    }

    func testUndoCommitRestoresTheReading() {
        let (s, f) = typed()
        s.convert()
        s.commit()
        let committed = f.text
        XCTAssertFalse(committed.isEmpty)
        XCTAssertTrue(s.canUndo, "確定の直後は取り消せる")

        s.undoCommit()
        XCTAssertEqual(f.text, "", "確定した文が欄から消える")
        XCTAssertTrue(s.converting, "読みへ戻して変換し直す")
        XCTAssertEqual(f.marked, s.preedit)
        XCTAssertFalse(s.canUndo)
    }

    func testUndoDoesNothingWhenTheTextMoved() {
        let (s, f) = typed()
        s.convert()
        s.commit()
        f.text += "x"  // 打ち手が後から書き足した
        s.undoCommit()
        XCTAssertTrue(f.text.hasSuffix("x"), "別の文を消さない")
        XCTAssertTrue(s.isEmpty)
    }

    func testReturnAndSpace() {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        s.space()
        s.returnKey()
        XCTAssertEqual(f.text, "　\n", "未確定が無ければ全角空白と改行がそのまま欄へ")

        s.tap("か", from: .gyo("か"))
        s.space()
        XCTAssertTrue(s.converting, "未確定があれば空白で変換")
        s.returnKey()
        XCTAssertTrue(s.isEmpty, "改行で確定")
        XCTAssertFalse(f.text.hasSuffix("\n"), "確定した時は改行を足さない")
    }

    func testEisuCommitsPendingThenTypes() {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        s.tap("か", from: .gyo("か"))
        s.switchMen()
        XCTAssertEqual(s.men, .kigou, "かなの次は記號")
        s.switchMen(to: s.men.waki)
        XCTAssertEqual(s.men, .eisu)
        s.shift = true
        s.typeChar("a")
        XCTAssertEqual(f.text, "かA", "未確定を確定してから、⇧ の一字だけ大文字")
        s.typeChar("b")
        XCTAssertEqual(f.text, "かAb")
        s.space()
        XCTAssertEqual(f.text, "かAb ", "英数の面の空白は半角")
    }

    func testOdorijiGoesIntoTheReading() {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        s.tap("こ", from: .gyo("か"))
        s.typeChar("ゝ")
        XCTAssertFalse(s.isEmpty, "仮名の踊り字は読みへ積む")
        s.tap("ろ", from: .gyo("ら"))
        s.space()
        s.returnKey()
        XCTAssertEqual(f.text, "心", "こゝろ を開いて変換する")
    }

    func testKigouPagesComeFromTheCore() {
        let men = Kigou.men
        XCTAssertEqual(men.map(\.name), ["約物", "記號", "數", "算用", "半角"])
        XCTAssertTrue(men.allSatisfy { $0.rows.count == 4 }, "どの頁も四段（鍵盤の高さを変へない）")
        let yakumono = men[0].rows.flatMap { $0 }
        for s in ["、", "。", "「", "」", "ゝ", "ゞ", "〳〵", "〴〵", "々", "〻"] {
            XCTAssertTrue(yakumono.contains(s), "一頁目に \(s)")
        }
    }

    func testKigouPageKeyCyclesAndResets() {
        let s = KeyboardState()
        s.switchMen()
        XCTAssertEqual(s.men, .kigou)
        XCTAssertEqual(s.kigouPage, 0, "記号の面は約物から")
        XCTAssertEqual(s.nextKigouLabel, "記號")
        XCTAssertEqual(s.kigouRows, Kigou.men[0].rows)
        for _ in 0..<Kigou.men.count - 1 { s.nextKigouPage() }
        XCTAssertEqual(s.nextKigouLabel, "約物", "最後の頁の次は一頁目")
        s.nextKigouPage()
        XCTAssertEqual(s.kigouPage, 0)
        s.nextKigouPage()
        s.switchMen()
        s.switchMen()
        XCTAssertEqual(s.men, .kigou)
        XCTAssertEqual(s.kigouPage, 0, "面を出入りすれば一頁目へ戻る")
    }

    func testMainKeyOnlySwapsKanaAndKigou() {
        XCTAssertEqual(Men.kana.next, .kigou)
        XCTAssertEqual(Men.kigou.next, .kana)
        XCTAssertEqual(Men.eisu.next, .kana)
        XCTAssertNil(Men.kana.waki, "かなの面に英數の鍵を出さない")
        XCTAssertEqual(Men.kigou.waki, .eisu)
        XCTAssertEqual(Men.eisu.waki, .kigou)
    }

    func testSuujiKeyOpensHalfWidthDigits() {
        let s = KeyboardState()
        s.switchMen(to: .eisu)
        s.openSuuji()
        XCTAssertEqual(s.men, .kigou)
        XCTAssertEqual(s.kigouRows.prefix(3).map { $0[0] }, ["1", "2", "3"], "一番目の列を上から下へ")
        XCTAssertEqual(s.men.waki, .eisu, "一押しで英數へ戾れる")
    }

    func testConversionOffersOdorijiSpellings() {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        for ch in "いろいろ" { s.tap(String(ch), from: .gyo("あ")) }
        s.space()
        XCTAssertTrue(s.candidates.contains("色〳〵"), "変換の後にも約物の書き方: \(s.candidates)")
        XCTAssertTrue(s.candidates.contains("いろ〳〵"))
        let i = try? XCTUnwrap(s.candidates.firstIndex(of: "色〳〵"))
        s.pickCandidate(i ?? 0)
        XCTAssertEqual(f.text, "色〳〵")
    }

    // ── 覚え（選び直した変換） ─────────────────────────────

    func testRechosenWordComesFirstNextTimeAndIsSaved() throws {
        let store = MemoryOboeStore()
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        s.oboeStore = store
        s.loadOboe()
        for ch in "きしや" { s.tap(String(ch), from: .gyo("か")) }
        let first = s.suggestions.first
        s.space()
        let other = try XCTUnwrap(s.candidates.firstIndex { $0 != first && $0 != "きしや" })
        let word = s.candidates[other]
        s.pickCandidate(other)
        XCTAssertEqual(f.inserts.last.map { $0.isEmpty }, false)
        XCTAssertTrue(store.saved.contains("きしや\t\(word)"), "読みと選んだ字だけを仕舞ふ: \(store.saved)")
        XCTAssertEqual(s.oboeCount, 1)

        for ch in "きしや" { s.tap(String(ch), from: .gyo("か")) }
        XCTAssertEqual(s.suggestions.first, word, "打つてゐる間の候補の頭にも覚えが効く")
        s.space()
        XCTAssertEqual(s.candidates.first, word, "変換の候補の頭に来る")

        // 別の拡張の起動（仕舞つた物から読み直す）
        let t = KeyboardState()
        t.oboeStore = store
        t.loadOboe()
        for ch in "きしや" { t.tap(String(ch), from: .gyo("か")) }
        XCTAssertEqual(t.suggestions.first, word)
    }

    func testLearnedWordCanBeForgottenAndAllCleared() throws {
        let store = MemoryOboeStore()
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        s.oboeStore = store
        s.loadOboe()
        for ch in "きしや" { s.tap(String(ch), from: .gyo("か")) }
        let first = s.suggestions.first
        s.space()
        let other = try XCTUnwrap(s.candidates.firstIndex { $0 != first && $0 != "きしや" })
        s.pickCandidate(other)
        for ch in "きしや" { s.tap(String(ch), from: .gyo("か")) }
        s.space()
        s.showYurai(candidate: 0)
        XCTAssertTrue(s.yuraiLearned, "覚えてゐる語には「忘れる」が出る")
        s.forgetYuraiCandidate()
        XCTAssertEqual(s.oboeCount, 0)
        XCTAssertFalse(store.saved.contains("きしや\t"), "仕舞つた物からも消える")

        s.commit()
        for ch in "かう" { s.tap(String(ch), from: .gyo("か")) }
        s.space()
        let kauDefault = s.candidates[s.chosen]
        let kau = try XCTUnwrap(s.candidates.firstIndex { $0 != kauDefault && $0 != "かう" })
        s.pickCandidate(kau)
        XCTAssertGreaterThan(s.oboeCount, 0)
        for ch in "かう" { s.tap(String(ch), from: .gyo("か")) }
        s.space()
        s.showYurai(candidate: 0)
        s.clearOboe()
        XCTAssertGreaterThan(s.oboeCount, 0, "一度目は構へるだけ")
        s.clearOboe()
        XCTAssertEqual(s.oboeCount, 0, "二度目で全部消す")
        XCTAssertFalse(store.saved.contains("かう\t"))
    }

    func testSecretFieldNeitherLearnsNorShowsLearnedOrder() throws {
        let store = MemoryOboeStore()
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        s.oboeStore = store
        s.loadOboe()
        s.setLearning(false)
        for ch in "きしや" { s.tap(String(ch), from: .gyo("か")) }
        let first = s.suggestions.first
        s.space()
        let other = try XCTUnwrap(s.candidates.firstIndex { $0 != first && $0 != "きしや" })
        s.pickCandidate(other)
        XCTAssertEqual(s.oboeCount, 0, "秘密の欄では覚えない")
        XCTAssertEqual(store.saves, 0, "何も仕舞はない")
    }

    // ── 綴りの代案（こんごう → こむがう → 金剛） ─────────────────

    func testSpellingAlternativeSwapsTheReadingWithoutCommitting() throws {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        for ch in "こんごう" { s.tap(String(ch), from: .gyo("か")) }
        let i = try XCTUnwrap(s.daian.firstIndex(of: "こむがう"), "打つてゐる間から代案が出る: \(s.daian)")
        XCTAssertFalse(s.suggestions.contains("こむがう"), "代案は普通の候補に混ぜない")

        s.pickDaian(i)
        XCTAssertEqual(f.inserts, [], "代案を押しても確定しない")
        XCTAssertTrue(s.converting, "差し替へた読みで変換し直してゐる")
        let ref = Henkan()
        ref.insertKana("こむがう")
        ref.convert()
        XCTAssertEqual(s.preedit, ref.preedit, "差し替へた読みの既定の形")
        XCTAssertEqual(f.marked, ref.preedit, "欄の印付きの未確定も替はる")
        XCTAssertEqual(s.revertLabel, "こんごう", "元の綴りへ戻す鍵が出る")
        XCTAssertEqual(s.daian, [], "もう歴史的仮名遣ひ")

        s.revertDaian()
        XCTAssertTrue(s.converting, "戻しても変換中のまま")
        XCTAssertNil(s.revertLabel)
        XCTAssertTrue(s.daian.contains("こむがう"))
        let back = Henkan()
        back.insertKana("こんごう")
        back.convert()
        XCTAssertEqual(s.preedit, back.preedit, "元の読みの姿へ戻る")
        XCTAssertEqual(f.inserts, [])
    }

    func testSpellingAlternativeCrossesASplitInsideTheWord() throws {
        // 区切りが語の途中に入つても（がっ｜こう）、繋いだ読みの代案（がくかう）が出る
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        for ch in "がっこう" { s.tap(String(ch), from: .gyo("か")) }
        let i = try XCTUnwrap(s.daian.firstIndex(of: "がくかう"), "\(s.daian)")
        s.pickDaian(i)
        XCTAssertEqual(f.inserts, [], "確定しない")
        XCTAssertEqual(s.revertLabel, "がっこう")
        XCTAssertTrue(
            s.candidates.contains { toKyuji($0) == "學校" }, "がくかう で 學校 に届く: \(s.candidates)")
    }

    func testSpellingAlternativeNeverTouchesCommittedText() throws {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        for ch in "こんごう" { s.tap(String(ch), from: .gyo("か")) }
        s.pickDaian(try XCTUnwrap(s.daian.firstIndex(of: "こむがう")))
        s.commit()
        let written = f.text
        XCTAssertEqual(written, Henkan().commitOf("こむがう"))
        XCTAssertNil(s.revertLabel, "確定した後は戻す鍵が無い")
        s.revertDaian()
        s.pickDaian(0)
        XCTAssertEqual(f.text, written, "確定した文は動かない")
        XCTAssertEqual(f.inserts.count, 1)
    }

    func testOdorijiWithoutReadingIsTypedAsIs() {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        s.typeChar("ゝ")
        XCTAssertEqual(f.text, "ゝ")
    }

    func testLeavingTheFieldDropsThePreeditWithoutTouchingTheNewField() {
        let (s, f) = typed()
        let calls = f.markedCalls.count
        s.documentChanged()
        XCTAssertTrue(s.isEmpty)
        XCTAssertEqual(f.markedCalls.count, calls, "新しい欄へは何も送らない")
        XCTAssertEqual(f.inserts, [])
    }

    // ── 使ひ勝手（標準の鍵盤に倣ふ） ─────────────────────────

    func testSuggestionsAppearWhileTypingAndCommitInOneTap() throws {
        let (s, f) = typed()
        let ref = Henkan()
        ref.insertKana(yomi)
        ref.convert()
        XCTAssertFalse(s.converting, "変換を押してゐない")
        XCTAssertEqual(s.suggestions.first, ref.preedit, "先頭は変換した時の既定の形")
        XCTAssertEqual(s.suggestions.last, yomi, "末尾は仮名のまま")
        XCTAssertLessThanOrEqual(s.suggestions.count, KeyboardState.maxSuggestions + 1)

        s.pickSuggestion(0)
        XCTAssertEqual(f.inserts.last, ref.commit().committed, "一度押せば確定する（旧字も定まる）")
        XCTAssertTrue(s.isEmpty)
        XCTAssertFalse(s.suggestions.contains(yomi), "確定すれば打つてゐた読みの候補は消える")
        XCTAssertEqual(
            s.suggestions,
            Hokan.yosoku(context: f.text, yomi: "", limit: KeyboardState.maxYosoku).map(\.surface),
            "確定した後は、確定した文の続き（文の補完）が並ぶ")
        XCTAssertTrue(s.canUndo, "押して確定したものも取り消せる")
    }

    // ── 文の補完 ─────────────────────────────────────────────

    func testCompletionExtendsTheWordBeingTyped() throws {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        for ch in "かんがへ" { s.tap(String(ch), from: .gyo("か")) }
        let i = try XCTUnwrap(s.suggestions.firstIndex(of: "考へる"), "\(s.suggestions)")
        XCTAssertEqual(s.suggestions.last, "かんがへ", "末尾は仮名のまま")
        s.pickSuggestion(i)
        XCTAssertEqual(f.inserts.last, "考へる", "打つた読みより先まで一度で書く")
        XCTAssertEqual(f.marked, "", "印付きの未確定は残らない")
        XCTAssertTrue(s.isEmpty)
        XCTAssertTrue(s.canUndo)
        s.undoCommit()
        XCTAssertEqual(f.text, "", "取り消せば欄から消える")
        XCTAssertEqual(s.preedit.isEmpty, false, "読みへ戻して変換し直す")
    }

    func testContinuationFollowsWhatYatateWrote() throws {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        for ch in "くうきは" { s.tap(String(ch), from: .gyo("か")) }
        s.convert()
        s.commit()
        let written = f.text
        XCTAssertFalse(written.isEmpty)
        let want = Hokan.yosoku(context: written, yomi: "", limit: KeyboardState.maxYosoku)
        XCTAssertEqual(s.suggestions, want.map(\.surface), "確定した直後は続きが並ぶ")
        guard let first = want.first else { return }
        s.pickSuggestion(0)
        XCTAssertEqual(f.text, written + toKyuji(first.surface), "押せば続きを書く")
        XCTAssertTrue(s.isEmpty)
    }

    func testLongPressShowsFuriganaAndSources() throws {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        for ch in "こむがう" { s.tap(String(ch), from: .gyo("か")) }
        let i = try XCTUnwrap(s.suggestions.firstIndex(of: "金剛"), "\(s.suggestions)")
        s.showYurai(suggestion: i)
        let y = try XCTUnwrap(s.yurai)
        XCTAssertEqual(y.rubi, [Rubi(moji: "金", yomi: "こむ"), Rubi(moji: "剛", yomi: "がう")])
        XCTAssertTrue(y.shutten.contains { $0.kind == "jion" }, "字音の規則が出典に出る")
        XCTAssertEqual(f.text, "", "長押しは確定しない")
        s.tap("あ", from: .gyo("あ"))
        XCTAssertNil(s.yurai, "打てば閉ぢる")
        s.convert()
        s.showYurai(candidate: s.chosen)
        XCTAssertNotNil(s.yurai, "変換中の候補も長押しで見られる")
        s.closeYurai()
        XCTAssertNil(s.yurai)
    }

    func testHomophoneFollowsWhatYatateWroteBefore() throws {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        for ch in "へんくわん" { s.tap(String(ch), from: .gyo("は")) }
        s.convert()
        XCTAssertEqual(s.candidates[s.chosen], "変換", "文脈が無ければ普段の頻度で")
        let i = try XCTUnwrap(s.candidates.firstIndex(of: "返還"), "\(s.candidates)")
        s.choose(i)
        s.commit()
        XCTAssertEqual(f.text, "返還")
        for ch in "へんくわん" { s.tap(String(ch), from: .gyo("は")) }
        s.convert()
        XCTAssertEqual(s.candidates[s.chosen], "返還", "前に書いた同じ語を選ぶ")
    }

    func testYuraiOfAKyujiCandidate() throws {
        let y = try XCTUnwrap(Yurai.shiraberu(yomi: "がくかう", surface: "学校"))
        XCTAssertEqual(y.surface, "學校")
        XCTAssertTrue(y.shutten.contains { $0.kind == "kyuji" && $0.naiyou == "学→學" })
        XCTAssertNil(Yurai.shiraberu(yomi: "", surface: ""))
    }

    func testContinuationDoesNotReadTextYatateDidNotWrite() {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        f.text = "空氣は"  // 他の鍵盤で打つた文・元から欄に在つた文
        s.contextChanged()
        XCTAssertEqual(s.suggestions, [], "矢立が書いてゐない文は補完の材料にしない")
    }

    func testNoContinuationAfterASentenceEnds() {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        for ch in "あめがふる" { s.tap(String(ch), from: .gyo("あ")) }
        s.commit()
        s.typeChar("。")
        XCTAssertEqual(f.text.last, "。")
        XCTAssertEqual(s.suggestions, [], "句点の後は続きを出さない")
    }

    func testOtherSuggestionChoosesTheFirstSegmentCandidate() throws {
        let (s, f) = typed()
        XCTAssertGreaterThan(s.suggestions.count, 2, "試験の前提: 先頭文節に別の候補がある")
        let want = s.suggestions[1]
        s.pickSuggestion(1)
        let got = try XCTUnwrap(f.inserts.last)
        XCTAssertEqual(got.count, want.count, "選んだ形で確定する")
    }

    func testKanaSuggestionCommitsTheKanaAsTyped() {
        let (s, f) = typed()
        s.pickSuggestion(s.suggestions.count - 1)
        XCTAssertEqual(f.inserts.last, yomi)
    }

    func testPickingACandidateAdvancesThenCommits() {
        let (s, f) = typed()
        let ref = Henkan()
        ref.insertKana(yomi)
        s.convert()
        ref.convert()
        let n = ref.segments.count
        XCTAssertGreaterThan(n, 1)
        // 先頭の文節で候補を押す → 次の文節へ（まだ確定しない）
        s.pickCandidate(s.chosen)
        XCTAssertTrue(s.converting)
        ref.focusNext()
        XCTAssertEqual(s.focusStart, ref.focusRange.start, "次の文節へ進む")
        XCTAssertEqual(f.inserts, [])
        // 最後の文節まで押し進めると確定する
        for _ in 1..<n { s.pickCandidate(s.chosen) }
        XCTAssertTrue(s.isEmpty, "最後の文節で押せば確定")
        XCTAssertEqual(f.inserts.last, ref.commit().committed)
    }

    func testCandidateRowNeverEmptiesWhileComposing() {
        let (s, _) = typed()
        XCTAssertFalse(s.suggestions.isEmpty, "仮名の段でも候補の列が埋まる")
        s.convert()
        XCTAssertFalse(s.candidates.isEmpty, "変換中は注目文節の候補")
    }

    // 文語 — 矢立が書いた段落を文語へ書き直し、取消で戻せる
    private func typeAndCommit(_ s: KeyboardState, _ kana: String) {
        for ch in kana { s.tap(String(ch), from: .gyo("あ")) }
        s.convert()
        s.commit()
    }

    func testBungokaRewritesWhatYatateWroteAndCanBeUndone() throws {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        f.text = "前から在つた文です。"
        typeAndCommit(s, "きょうはいいてんきです")
        let written = String(f.text.dropFirst("前から在つた文です。".count))
        XCTAssertFalse(written.isEmpty)
        s.bungokaBeforeCursor()
        let want = bungoka(written).text
        XCTAssertNotEqual(want, written, "試験の前提: 書いた文が文語化で変はる")
        XCTAssertEqual(f.text, "前から在つた文です。" + want, "矢立が書いた所だけを書き直す")
        XCTAssertTrue(s.canUndo)
        s.undoCommit()
        XCTAssertEqual(f.text, "前から在つた文です。" + written)
        XCTAssertFalse(s.canUndo)
    }

    func testBungokaDoesNotTouchTextYatateDidNotWrite() {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        f.text = "今日はいい天気です。"
        s.bungokaBeforeCursor()
        XCTAssertEqual(f.text, "今日はいい天気です。")
        XCTAssertEqual(f.inserts, [], "元から欄に在つた文には触らない")
        XCTAssertFalse(s.canUndo)
    }

    func testBungokaStopsWhenTheFieldChangedBehindIt() {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        typeAndCommit(s, "きょうはいいてんきです")
        f.text += "（他の鍵盤で足した字）"
        let before = f.text
        s.bungokaBeforeCursor()
        XCTAssertEqual(f.text, before, "記録した文がカーソルの直前に無ければ何もしない")
    }

    // MARK: - 情緒の色

    /// 打つてゐる間から色が差し、確定しても残り、欄が替はれば消える。
    func testIroFollowsWhatYatateWrote() {
        let s = KeyboardState()
        let f = Field()
        f.attach(s)
        XCTAssertNil(s.iro.zome(.light), "何も書いてゐなければ無地")
        for ch in "かなしきなみだ" { s.tap(String(ch), from: .gyo("か")) }
        XCTAssertEqual(s.iro.mei, "藍鼠", "仮名のうちから色が差す")
        XCTAssertNotNil(s.iro.zome(.light))
        XCTAssertNotNil(s.iro.zome(.dark))
        s.convert()
        s.commit()
        XCTAssertEqual(s.iro.mei, "藍鼠")
        XCTAssertEqual(s.iro, Iro.hakaru(kakareta: f.text), "核に直に量らせた色と同じ")
        s.documentChanged()
        XCTAssertNil(s.iro.zome(.light), "欄が替はれば無地へ戻る")
    }

    /// 元から欄に在つた文では染まらず、色のために欄の文を読みもしない（docs/privacy.md）。
    func testIroNeverReadsTheField() {
        let s = KeyboardState()
        s.contextBefore = { "悲しき涙の秋雨" }
        s.contextChanged()
        XCTAssertNil(s.iro.zome(.light))
    }
}

extension Henkan {
    /// 読みを変換して既定の形で確定した文（試験の期待値を素の核から作る）。
    fileprivate func commitOf(_ yomi: String) -> String? {
        reset()
        insertKana(yomi)
        convert()
        return commit().committed
    }
}
