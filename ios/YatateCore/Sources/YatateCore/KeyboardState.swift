// 硝子の鍵盤（iOS のキーボード拡張）の状態 — 打鍵を核（Henkan）へ渡し、返つた指示を描く値へ写す。
//
// 拡張の画面（ios/YatateKeyboard/FutakudariView.swift）から**ここへ出した**のは、試験のため。
// 拡張の中に置くと `swift test` から触れず、「鍵を押したら核の何が呼ばれ、欄に何が送られるか」を
// 実機でしか確かめられなかつた（1.0 (6) で文節の鍵が無いまま出た）。ここなら macOS の CI で、
// 画面と同じ道（tap → convert → focusNext → choose → shrink/grow → commit）を通して縛れる
// （Tests/YatateCoreTests/KeyboardStateTests.swift）。

import Combine
import Foundation

/// 鍵盤の面 — 仮名（二行配列）・英数・記号。
public enum Men: Sendable {
    case kana, eisu, kigou

    /// 面を替へる鍵に書く名。
    public var label: String {
        switch self {
        case .kana: return "かな"
        case .eisu: return "英數"
        case .kigou: return "記號"
        }
    }

    /// 主の切り替への先 — かなと記號だけを行き來する（英數からは、かなへ戾る）。
    public var next: Men { self == .kana ? .kigou : .kana }

    /// 脇の切り替への先 — 英數は、記號の面から出し入れする。かなの面には脇の鍵を置かない。
    public var waki: Men? {
        switch self {
        case .kana: return nil
        case .eisu: return .kigou
        case .kigou: return .eisu
        }
    }
}

public final class KeyboardState: ObservableObject {
    public init() {}

    /// 仮名と変換を通した状態機械。**頭脳はここに無く、核に在る。**
    private let henkan = Henkan()

    @Published public var preedit = ""
    @Published public var converting = false
    @Published public var candidates: [String] = []
    @Published public var chosen = 0
    @Published public var needsGlobe = false
    @Published public var field: ActionField = Kehai.field(after: "")
    @Published public var lastKey: KeyID? = nil
    /// 入力欄が求める改行キーの名（「検索」「送信」など。既定は「改行」）。
    @Published public var returnName = "改行"
    /// いまの面。
    @Published public var men: Men = .kana
    /// 英数の面の大文字（一打で降りる）。
    @Published public var shift = false
    /// 記号の面の頁（`Kigou.men` の番号）。記号の面へ入るたびに一頁目（約物）から。
    @Published public var kigouPage = 0
    /// 注目してゐる文節が、未確定文字列の何文字目から何文字か（作業帯で印を付ける）。
    @Published public var focusStart = 0
    @Published public var focusLength = 0
    /// 文節が二つ以上あるか（文節を移す・伸び縮みさせる鍵を出すか）。
    @Published public var multiSegment = false
    /// 直前の確定を取り消せるか。
    @Published public var canUndo = false
    /// 打つてゐる間の候補（変換を押す前から並ぶ。押せばその形で確定する）。
    @Published public var suggestions: [String] = []
    /// 長押しした候補を**覚えてゐるか**（由来の欄に「この語を忘れる」を出す）。
    @Published public var yuraiLearned = false
    /// 覚えてゐる対の数（由来の欄の「覚えを全部消す」に添へる）。
    @Published public var oboeCount = 0
    /// 「覚えを全部消す」を一度押した（もう一度押すと消す）。
    @Published public var clearArmed = false
    /// **綴りの代案**（歴史的仮名遣ひの綴り・漢字は含まない）。普通の候補とは別に、列の頭に見せる。
    /// 押すと確定せずに読みを差し替へて変換し直す（`pickDaian`）。
    @Published public var daian: [String] = []
    /// 綴りを差し替へた後の「元の綴りへ戻す」鍵の名（差し替へる前の読み）。`nil` なら出さない。
    @Published public var revertLabel: String? = nil
    /// 長押しした候補の由来（ふりがなと出典）。`nil` なら見せてゐない。
    @Published public var yurai: Yurai? = nil

    /// 入力欄へ文字を送る（未確定の印が付いてゐれば、それと**置き換へて**確定する）。
    public var onInsert: (String) -> Void = { _ in }
    public var onDeleteBackward: () -> Void = {}
    public var onGlobe: () -> Void = {}
    /// 未確定文字列を入力欄に印付きで出す（空なら印を外す）。
    public var onMarked: (String) -> Void = { _ in }
    /// 入力欄のカーソルより前の文（取り消しの前に、確定した文がそこに在るかを確かめる）。
    public var contextBefore: () -> String? = { nil }

    /// 遠くの変換器（T2）。**既定は無し**＝端末の中だけで変換する。
    public var kouai: (any KouaiProvider)? = nil
    /// 打ち手が設定で校合を入れたか（既定は切）。
    public var kouaiSettings = KouaiSettings()
    /// フルアクセスが許されてゐるか（拡張の `hasFullAccess`）。許されなければ問ひ合はせない。
    public var hasFullAccess: () -> Bool = { false }
    private var kouaiTask: Task<Void, Never>?

    /// 入力欄に印付きで出してゐる未確定文字列。
    private var shownMarked = ""
    /// 直前の確定（取り消し用）— 確定した文と、その読み。
    private var lastCommit: (text: String, yomi: String)? = nil
    /// 直前の文語化（取り消し用）— 書き直す前の文と、書き直した文。
    private var lastBungoka: (original: String, rewritten: String)? = nil
    /// **矢立が自分で書いた**今の段落（最後の改行より後ろ）。「文語」はここだけを書き直す。
    ///
    /// 入力欄の文を読んで書き直すのではなく、自前の記録を書き直す——他の鍵盤で打つた文や、
    /// 元から欄に在つた文には触らない。欄の前の文を見るのは、記録した文がカーソルの直前に
    /// **そのまま在るか**を確かめるためだけ（取消と同じ。在らなければ何もしない）。
    private var written = "" {
        didSet { canBungoka = !written.isEmpty }
    }
    /// 「文語」で書き直せる文が在るか（矢立が書いた段落が空でないか）。
    @Published public private(set) var canBungoka = false
    /// 書いてゐる文の情緒の色（core/src/iro.rs）。画面はこれで染まる。
    ///
    /// 量るのは**矢立が自分で書いた**今の段落（`written`）と打ちかけだけ。入力欄の文は読まない
    /// ——`contextBefore` を色のために呼ぶこともしない（docs/privacy.md）。
    @Published public private(set) var iro: Iro = .muji
    /// 記録の上限（字）。文語化は文の尻を見るので、古い頭は落としてよい。
    static let writtenLimit = 400
    /// 打つてゐる間の候補を作るための、もう一つの核。本物の状態には触れない。
    /// 覚えは本物と同じものを渡しておく（打つてゐる間の候補にも覚えが効くやうに）。
    private let scout = Henkan()
    /// 覚えの置き場（拡張の自前の入れ物）。`nil` なら仕舞はない。
    public var oboeStore: (any OboeStore)? = nil
    /// 由来の欄で見てゐる候補の番号（変換中の候補を長押ししたときだけ）。
    private var yuraiCandidate: Int? = nil
    /// `suggestions` の一つを押した時の手。
    private enum Pick: Equatable {
        /// 変換して、先頭文節でこの番号の候補を選んで確定する（nil は仮名のまま確定）。
        case candidate(Int?)
        /// 文の補完 — この表記を確定する（打つてゐる読みは捨てる）。
        case yosoku(Yosoku)
    }
    /// `suggestions` の各々を確定する手。
    private var suggestionPicks: [Pick] = []
    /// `daian` の各々 — 何番目の文節の読みを、どの綴りへ差し替へるか。
    private var daianPicks: [(segment: Int, spelling: String)] = []
    /// 打つてゐる間（仮名の段）の綴りの代案。`makeSuggestions` が scout で作る。
    private var kanaDaian: [(segment: Int, spelling: String)] = []
    /// 打つてゐる間の候補の数の上限。
    public static let maxSuggestions = 8
    /// 候補の列に混ぜる文の補完の数（打つてゐる間・確定した直後とも）。
    public static let maxYosoku = 4

    public var isEmpty: Bool { preedit.isEmpty }

    public func tap(_ kana: String, from key: KeyID) {
        lastKey = key
        run { $0.insertKana(kana) }
    }

    /// 「゛」の鍵 — 直前の打ちかけの字を か→が、は→ば→ぱ、つ→づ→っ、や→ゃ と巡らせる。
    /// 打ちかけが無い時と變換中は、何もしない。
    public func nigori() {
        run { $0.nigori() }
    }

    /// 改行キー — 未確定があれば**確定**、無ければ入力欄へ改行を送る
    /// （検索欄・送信欄では、改行がその欄の動作＝検索・送信になる）。
    public func returnKey() {
        if henkan.isComposing {
            commit()
        } else {
            insertDirect("\n")
        }
    }

    /// 空白キー — 未確定があれば**変換**（変換中なら次の候補へ）、無ければ空白を
    /// そのまま入力欄へ送る（仮名の面は全角、英数の面は半角）。
    public func space() {
        if henkan.isComposing {
            convert()
        } else {
            insertDirect(men == .eisu ? " " : "　")
        }
    }

    /// 英数・記号の面の一打。未確定があれば先に確定してから、字を入力欄へ直に送る。
    public func typeChar(_ text: String) {
        // 仮名の踊り字は打ちかけの読みへ積む（こ ゝ ろ → 心・いろ 〳〵 → 色々）。読みが無ければそのまま書く
        if henkan.isComposing && Self.kanaOdoriji.contains(text) {
            run { $0.insertKana(text) }
            shift = false
            return
        }
        insertDirect(shift ? text.uppercased() : text)
        shift = false
    }

    /// 読みへ積む踊り字（國語の規則表の「踊り字」のうち仮名を繰り返すもの）。
    static let kanaOdoriji: Set<String> = ["ゝ", "ゞ", "ヽ", "ヾ", "〳〵", "〴〵"]

    public func switchMen(to saki: Men? = nil) {
        men = saki ?? men.next
        shift = false
        kigouPage = 0
    }

    /// 英數の面から、半角の算用數字の頁へ（數字は縱に組むので QWERTY の上には竝べない）。
    public func openSuuji() {
        switchMen(to: .kigou)
        kigouPage = Kigou.men.firstIndex { $0.rows.contains { $0.contains("1") } } ?? 0
    }

    /// 記号の面のいまの頁の段。
    public var kigouRows: [[String]] {
        let all = Kigou.men
        guard !all.isEmpty else { return [] }
        return all[min(max(kigouPage, 0), all.count - 1)].rows
    }

    /// 記号の面の頁を替へる鍵に書く名（**次に**出る頁）。
    public var nextKigouLabel: String {
        let all = Kigou.men
        guard !all.isEmpty else { return "" }
        return all[(kigouPage + 1) % all.count].name
    }

    /// 記号の面の次の頁へ（最後の頁の次は一頁目）。
    public func nextKigouPage() {
        let n = Kigou.men.count
        guard n > 0 else { return }
        kigouPage = (kigouPage + 1) % n
    }

    private func insertDirect(_ text: String) {
        if henkan.isComposing { commit() }
        forgetCommit()
        send(text)
        redraw()
    }

    public func delete() {
        guard henkan.isComposing else {
            forgetCommit()
            onDeleteBackward()
            unnoteWritten(1)
            redraw()
            return
        }
        run { $0.backspace() }
    }

    /// 入力欄の文が外から変はつた（カーソルを動かした等）— 確定した直後の続きを出し直す。
    public func contextChanged() {
        guard !henkan.isComposing else { return }
        redraw()
    }

    /// 入力欄へ文を送り、矢立が書いた段落の記録へ足す。
    private func send(_ text: String) {
        onInsert(text)
        noteWritten(text)
    }

    /// 補完が読む文脈 — **矢立が自分で書いた**今の段落（`written`）。
    ///
    /// 入力欄の文（`contextBefore`）は読まない。他の鍵盤で打つた文や元から欄に在つた文を
    /// 補完の材料にしないため（「文語」と同じ境界・docs/privacy.md）。
    /// 記録した文がカーソルの直前にそのまま在る時だけ使ふ（カーソルを動かしてゐれば文脈にしない）。
    private func context() -> String {
        guard !written.isEmpty, contextBefore()?.hasSuffix(written) == true else { return "" }
        return written
    }

    /// 変換 — 未変換なら文節へ分け、変換中なら次の候補へ（macOS・Windows の Space）。
    public func convert() {
        let wasConverting = henkan.phase == .henkan
        if !wasConverting { henkan.setContext(context()) }  // 同じ読みの語は、矢立が書いた文に在る方を
        run { $0.convert() }
        if !wasConverting && henkan.phase == .henkan { askKouai() }
    }

    // 文節 — 注目を移す・注目文節を伸び縮みさせる（macOS・Windows の ←→・Shift+←→）。
    public func focusPrev() { run { $0.focusPrev() } }
    public func focusNext() { run { $0.focusNext() } }
    public func shrinkFocus() { run { $0.shrinkFocus() } }
    public func growFocus() { run { $0.growFocus() } }

    /// 遠くの変換器へ問ひ合はせる（許されてゐれば）。答へは候補の末尾へ足すだけで、
    /// 打ち手を待たせない——端末の候補はもう出てゐる。失敗は黙つて捨てる。
    private func askKouai() {
        let yomi = henkan.yomi
        guard
            KouaiGate.shouldAsk(
                yomi: yomi, enabled: kouaiSettings.enabled,
                hasFullAccess: hasFullAccess(), hasProvider: kouai != nil),
            let kouai
        else { return }
        let request = KouaiRequest(text: yomi, segmentation: henkan.segments.map(\.yomi))
        kouaiTask?.cancel()
        kouaiTask = Task { [weak self] in
            guard let response = try? await kouai.convert(request), !Task.isCancelled else {
                return
            }
            await MainActor.run {
                guard let self else { return }
                // 読みが変はつてゐれば核が捨てる（Henkan.offer）
                if self.henkan.offer(yomi: yomi, segments: response.offered) > 0 {
                    self.redraw()
                }
            }
        }
    }

    /// 候補を番号で選ぶ（硝子には候補を指で突く道がある）。選ぶだけで確定はしない。
    public func choose(_ index: Int) {
        run { $0.choose(index) }
    }

    /// 候補の列で候補を**押した**時 — 選んで先へ進む（標準の鍵盤と同じ手数）。
    ///
    /// 最後の文節なら全体を確定し、まだ後ろに文節があれば次の文節へ注目を移す。
    public func pickCandidate(_ index: Int) {
        run { $0.choose(index) }
        guard henkan.phase == .henkan else { return }
        if henkan.focus + 1 >= henkan.segments.count {
            commit()
        } else {
            focusNext()
        }
    }

    /// 打つてゐる間・確定した直後の候補を押した時 — その形で確定する。
    public func pickSuggestion(_ index: Int) {
        guard henkan.phase == .kana, suggestionPicks.indices.contains(index) else { return }
        lastKey = nil
        switch suggestionPicks[index] {
        case .candidate(let pick):
            henkan.setContext(context())  // 候補の列を作つた scout と同じ文脈で変換する
            run { h in
                guard let pick else { return h.commit() }  // 仮名のまま
                guard h.convert() == .update else { return h.commit() }
                _ = h.choose(pick)
                return h.commit()
            }
        case .yosoku(let y):
            // 補完は打つた読みより先まで書くので、核の未確定は捨てて表記を直に送る
            // （印付きの未確定は送つた文で置き換はる）。旧字体は確定のここで定める。
            henkan.reset()
            let text = toKyuji(y.surface)
            send(text)
            shownMarked = ""
            lastCommit = (text, y.yomi)
            canUndo = true
            redraw()
        }
    }

    /// 綴りの代案を押した時 — **確定せず**、その文節の読みを差し替へて変換し直す。
    ///
    /// 打つてゐる間なら、まづ変換してからその文節へ注目を移して差し替へる。
    /// 変換中なら注目文節を差し替へる。どちらも変換中のまま、候補の列には新しい読みの候補が並ぶ。
    public func pickDaian(_ index: Int) {
        guard daianPicks.indices.contains(index) else { return }
        let pick = daianPicks[index]
        lastKey = nil
        if henkan.phase == .kana {
            henkan.setContext(context())  // 代案を作つた scout と同じ文脈で変換する
            run { h in
                guard h.convert() == .update else { return .swallow }
                for _ in 0..<pick.segment { h.focusNext() }
                return h.swapYomi(pick.spelling)
            }
        } else {
            run { $0.swapYomi(pick.spelling) }
        }
        if henkan.phase == .henkan { askKouai() }  // 読みが替はつたので問ひ直す（古い答へは核が捨てる）
    }

    /// 綴りの差し替へを取り消し、元の読みへ戻す（変換中のまま）。
    public func revertDaian() {
        lastKey = nil
        run { $0.revertYomi() }
        if henkan.phase == .henkan { askKouai() }
    }

    /// 変換中の候補（注目文節の `index` 番）を**長押しした**時 — その候補の由来を見せる。選びはしない。
    public func showYurai(candidate index: Int) {
        guard henkan.phase == .henkan else { return }
        let cands = henkan.candidates
        let segs = henkan.segments
        guard cands.indices.contains(index), segs.indices.contains(henkan.focus) else { return }
        yurai = Yurai.shiraberu(yomi: segs[henkan.focus].yomi, surface: cands[index].surface)
        yuraiCandidate = index
        yuraiLearned = henkan.isLearned(candidate: index)
        clearArmed = false
    }

    /// 打つてゐる間・確定した直後の候補を長押しした時 — その候補の由来を見せる。
    public func showYurai(suggestion index: Int) {
        guard henkan.phase == .kana, suggestions.indices.contains(index),
            suggestionPicks.indices.contains(index)
        else { return }
        switch suggestionPicks[index] {
        case .yosoku(let y):
            yurai = Yurai.shiraberu(yomi: y.yomi, surface: y.surface)
        case .candidate:
            yurai = Yurai.shiraberu(yomi: henkan.yomi, surface: suggestions[index])
        }
    }

    /// 由来の欄を閉ぢる。
    public func closeYurai() {
        yurai = nil
        yuraiCandidate = nil
        yuraiLearned = false
        clearArmed = false
    }

    // MARK: - 覚え（打ち手が選び直した変換）

    /// 仕舞つておいた覚えを読む（拡張が起きたときに一度）。
    public func loadOboe() {
        let tsv = oboeStore?.load() ?? ""
        henkan.loadOboe(tsv)
        scout.loadOboe(tsv)
        oboeCount = henkan.oboeCount
    }

    /// この欄で覚えるか。パスワード欄・ワンタイムコード欄などでは `false` にする
    /// （覚えず、覚えた並びを見せもしない）。
    public func setLearning(_ on: Bool) {
        henkan.setLearning(on)
        scout.setLearning(on)
    }

    /// 由来の欄で見てゐる候補を覚えから忘れる。
    public func forgetYuraiCandidate() {
        guard let i = yuraiCandidate else { return }
        run { $0.forget(candidate: i) }
    }

    /// 覚えを全部消す。一度目は構へるだけ、二度目で消す（指が触れただけで消えないやうに）。
    public func clearOboe() {
        guard clearArmed else {
            clearArmed = true
            return
        }
        henkan.clearOboe()
        saveOboeIfNeeded()
        clearArmed = false
        closeYurai()
    }

    /// 覚えが変はつてゐれば仕舞ひ直し、打つてゐる間の核にも渡す。
    private func saveOboeIfNeeded() {
        guard henkan.takeOboeDirty() else { return }
        let tsv = henkan.oboeTSV
        scout.loadOboe(tsv)
        oboeStore?.save(tsv)
        oboeCount = henkan.oboeCount
    }

    /// 仮名の段の読みから、打つてゐる間の候補を作る。
    ///
    /// もう一つの核で同じ読みを変換し、先頭文節の候補ごとに「その候補＋後ろの文節の既定」を
    /// 並べる（文節が一つなら候補そのもの）。先頭は変換を押した時の既定の形、あとは核の
    /// 費用順、末尾に仮名のままを置く。
    ///
    /// 文の補完（打ちかけの語を伸ばした形）は既定の形のすぐ後ろに `maxYosoku` 本まで混ぜる。
    /// 読みが空（確定した直後）なら、確定した文の続きだけを並べる。
    private func makeSuggestions() -> ([String], [Pick]) {
        kanaDaian = []
        guard henkan.phase == .kana else { return ([], []) }
        let yomi = henkan.yomi
        guard !yomi.isEmpty else {
            let next = Hokan.yosoku(context: context(), yomi: "", limit: Self.maxYosoku)
            return (next.map(\.surface), next.map { .yosoku($0) })
        }
        scout.reset()
        scout.setContext(context())
        scout.insertKana(yomi)
        var conv: [(String, Int)] = []
        if scout.convert() == .update {
            let segs = scout.segments
            let rest = segs.dropFirst().map(\.surface).joined()
            let cands = scout.candidates
            // 既定（核が格子で選んだ形）を先頭に、あとは費用の順
            let order = [scout.chosen] + cands.indices.filter { $0 != scout.chosen }
            for i in order where cands.indices.contains(i) {
                let w = cands[i].surface + rest
                if !conv.contains(where: { $0.0 == w }) { conv.append((w, i)) }
                if conv.count >= Self.maxSuggestions { break }
            }
            // 綴りの代案 — 文節ごとに注目を移して集める（候補を読んだ後なので先頭の候補は崩れない）
            for j in segs.indices {
                if j > 0 { scout.focusNext() }
                for d in scout.daian where !kanaDaian.contains(where: { $0.spelling == d }) {
                    kanaDaian.append((j, d))
                }
            }
        }
        scout.reset()
        var words: [String] = []
        var picks: [Pick] = []
        func add(_ w: String, _ p: Pick) {
            guard !words.contains(w), words.count < Self.maxSuggestions else { return }
            words.append(w)
            picks.append(p)
        }
        if let first = conv.first { add(first.0, .candidate(first.1)) }
        for y in Hokan.yosoku(context: context(), yomi: yomi, limit: Self.maxYosoku) {
            add(y.surface, .yosoku(y))
        }
        for c in conv.dropFirst() { add(c.0, .candidate(c.1)) }
        // 仮名のままは必ず末尾に置く（核の候補では後ろに片仮名の控へ・記号が立つことがあるので、ここで寄せる）。
        // 仮名のままの候補は仮名の確定で済ませる
        if let i = words.firstIndex(of: yomi) {
            words.remove(at: i)
            picks.remove(at: i)
        }
        words.append(yomi)
        picks.append(.candidate(nil))
        return (words, picks)
    }

    public func commit() {
        guard henkan.isComposing else { return }
        lastKey = nil
        run { $0.commit() }
    }

    /// 文語 — 矢立が書いた今の段落を文語体へ書き直す（作文。core/src/sakubun.rs）。
    ///
    /// 未確定があれば先に確定してから書き直す。書き直すのは**矢立が自分で書いた文だけ**で、
    /// それがカーソルの直前にそのまま在る時に限る。何も変はらなければ欄に触らない。
    /// 書き直した直後なら「取消」で元の文へ戻せる。
    public func bungokaBeforeCursor() {
        if henkan.isComposing { commit() }
        let target = written
        guard !target.isEmpty, let before = contextBefore(), before.hasSuffix(target) else {
            return
        }
        let r = bungoka(target)
        guard r.changed, r.text != target else { return }
        for _ in 0..<target.count { onDeleteBackward() }
        onInsert(r.text)
        lastCommit = nil
        lastBungoka = (target, r.text)
        written = r.text
        canUndo = true
        redraw()
    }

    /// 欄へ送つた文を、矢立が書いた段落の記録へ足す（改行で段落を改める）。
    private func noteWritten(_ text: String) {
        written += text
        if let nl = written.lastIndex(of: "\n") {
            written = String(written[written.index(after: nl)...])
        }
        if written.count > Self.writtenLimit {
            written = String(written.suffix(Self.writtenLimit))
        }
    }

    /// 欄から消した字数だけ、記録の尻も削る。
    private func unnoteWritten(_ count: Int) {
        written = String(written.dropLast(count))
    }

    /// 直前の確定を取り消し、読みへ戻して変換し直す。
    ///
    /// 確定した文がカーソルの直前に**そのまま在る時だけ**消す（打ち手が後から書き足したり
    /// カーソルを動かしたりしてゐれば、別の文を消してしまふので何もしない）。
    public func undoCommit() {
        // 直前が文語化なら、書き直した文を元の文へ戻す（同じく、そのまま在る時だけ）
        if let b = lastBungoka {
            forgetCommit()
            guard !henkan.isComposing, let before = contextBefore(),
                before.hasSuffix(b.rewritten)
            else { return }
            for _ in 0..<b.rewritten.count { onDeleteBackward() }
            onInsert(b.original)
            written = b.original
            redraw()
            return
        }
        guard let last = lastCommit, !henkan.isComposing else { return }
        forgetCommit()
        // 消してよいかは入力欄そのもので確かめる（補完の文脈のやうに送つた文を足して読まない
        // ——足すと、打ち手が後から書き足した時に別の文を消してしまふ）
        guard let before = contextBefore(), before.hasSuffix(last.text) else { return }
        for _ in 0..<last.text.count { onDeleteBackward() }
        unnoteWritten(last.text.count)
        henkan.reset()
        henkan.setContext(context())
        _ = henkan.insertKana(last.yomi)
        _ = henkan.convert()
        redraw()
    }

    /// 入力欄が替はつた（別の欄へ移つた・鍵盤が隠れた）。
    ///
    /// 未確定は**捨てる**。印付きで出してゐた文は、欄を離れた時点で OS が印を外して
    /// 仮名のまま欄に残してゐるので、打つた字は失はれない。新しい欄へは何も送らない。
    public func documentChanged() {
        guard
            henkan.isComposing || !shownMarked.isEmpty || lastCommit != nil
                || lastBungoka != nil || !written.isEmpty
        else {
            redraw()  // 前の欄の続きの候補を消す
            return
        }
        henkan.reset()
        shownMarked = ""
        forgetCommit()
        written = ""
        lastKey = nil
        redraw()
    }

    private func forgetCommit() {
        lastCommit = nil
        lastBungoka = nil
        canUndo = false
    }

    /// 核へ一手を渡し、返つた指示のとほりに描く。**判断はここでしない。**
    private func run(_ op: (Henkan) -> Act) {
        let yomi = henkan.yomi
        let act = op(henkan)
        if let text = act.committed, !text.isEmpty {
            send(text)
            shownMarked = ""
            if henkan.isComposing {
                // 確定と同時に次の未確定が立つた（変換中に仮名を打つた）— 取り消しは出さない
                forgetCommit()
            } else {
                lastCommit = (text, yomi)
                lastBungoka = nil
                canUndo = true
            }
        } else if henkan.isComposing {
            forgetCommit()
        }
        redraw()
    }

    /// 今の文の色。仮名を打つてゐる間は、候補の頭に見えてゐる変換した形で量る
    /// （核の `iro::hakaru_bun` と同じ決め。もう変換してあるので二度は変換しない）。
    private func measureIro() -> Iro {
        var uchikake = ""
        if converting {
            uchikake = preedit
        } else if preedit.count >= 2, let first = suggestions.first {
            uchikake = first
        }
        return Iro.hakaru(kakareta: written, uchikake: uchikake, henkanChu: true)
    }

    private func redraw() {
        saveOboeIfNeeded()
        closeYurai()  // 打てば由来の欄は閉ぢる（見てゐた候補はもう無いかもしれない）
        preedit = henkan.preedit
        converting = henkan.phase == .henkan
        candidates = henkan.candidates.map(\.surface)
        chosen = henkan.chosen
        field = henkan.field
        let range = henkan.focusRange
        focusStart = range.start
        focusLength = range.length
        multiSegment = henkan.segments.count > 1
        (suggestions, suggestionPicks) = makeSuggestions()
        if henkan.phase == .henkan {
            daianPicks = henkan.daian.map { (henkan.focus, $0) }
            revertLabel = henkan.swappedFrom
        } else {
            daianPicks = kanaDaian
            revertLabel = nil
        }
        daian = daianPicks.map(\.spelling)
        if preedit != shownMarked {
            onMarked(preedit)
            shownMarked = preedit
        }
        let now = measureIro()
        if now != iro { iro = now }
    }
}
