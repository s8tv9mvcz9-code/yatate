// 変換の状態機械 — 仮名を積む段と、文節を選び直す段（core/src/henkan.rs）。
//
// ```text
//   Kana 段                          Henkan 段
//   ───────                          ─────────
//   原器の打鍵 → 仮名が積まれる       Space   → 次の候補へ
//   Space  → 変換して Henkan へ ───→  ←/→    → 注目する文節を移す
//   Enter  → 仮名のまま確定           Shift+←/→ → 注目文節を縮める/伸ばす
//   Esc    → 捨てる                   Enter   → 選んだ形で確定（旧字が定まる）
//                                    Esc/BS  → 変換を解いて Kana 段へ戻る
//                          ←───────  原器の鍵 → 確定して、続けて新しい未確定を立てる
// ```
//
// **旧字体が定まるのは確定の瞬間だけ**である。辞書は新字体で持つてゐるので、
// 候補を並べてゐる間の表記も新字体のままでよい（同じ知識を二か所に置かない）。
//
// ## 四枚目の手写しを作らない
//
// 段の管理・格子探索・費用計算は核に約 1,500 行ある。これを Swift へ写せば
// web・Windows・macOS・iOS で四枚の地図を持つことになり、このリポジトリが
// 繰り返し学んだ事故をそのまま踏む。ゆゑに殻は核を**駆動するだけ**である。

import YatateFFI

/// いまどの段に居るか。
public enum Phase: Sendable {
    /// 仮名を積んでゐる（未変換）。
    case kana
    /// 変換して文節を選び直してゐる。
    case henkan
}

/// 殻への指示。[`KeyAction`] を変換の段まで広げたもの。
public enum Act: Equatable, Sendable {
    /// 未確定文字列が変はつた（殻は描き直す）。
    case update
    /// 食つたが見た目は変はらない。
    case swallow
    /// 矢立の鍵ではない。殻は OS へ素通しする。
    case passthrough
    /// 確定した文字列。殻はこれを挿し込み、未確定を閉ぢる。
    case commit(String)
    /// 確定した上で、**続けて新しい未確定が立つてゐる**（変換中に原器の鍵が来た）。
    case commitThenUpdate(String)
    /// 捨てて閉ぢる。
    case cancel

    /// 確定した文字列があれば取り出す（殻が挿し込むもの）。
    public var committed: String? {
        switch self {
        case .commit(let t), .commitThenUpdate(let t): return t
        default: return nil
        }
    }
}

/// 一つの候補（この文節をどう書くか）。
public struct Candidate: Equatable, Sendable {
    /// 表記。**新字体のまま**であり、旧字体は確定のとき核が定める。
    public let surface: String
    /// 費用（小さいほど確からしい）。
    public let cost: Int
    /// 辞書に有る語から出た候補か（仮名のままの控へは false）。
    public let inJisho: Bool
}

/// 一つの文節。
public struct Segment: Equatable, Sendable {
    /// この文節の読み（仮名）。
    public let yomi: String
    /// いま選ばれてゐる候補の番号。
    public let chosen: Int
    /// いま選ばれてゐる表記。
    public let surface: String
}

/// 仮名と変換を通した入力の状態機械。入力欄ごとに 1 つ持つ。
public final class Henkan {
    private let handle = yatate_henkan_new()

    public init() { _ = Hyou.ireta }

    deinit { yatate_henkan_free(handle) }

    // MARK: - いまの姿

    public var phase: Phase {
        yatate_henkan_phase(handle) == YATATE_PHASE_HENKAN ? .henkan : .kana
    }

    /// 未確定文字列を抱へてゐるか。
    public var isComposing: Bool { yatate_henkan_is_composing(handle) != 0 }

    /// 前置シフトが立つてゐるか（殻が面の表示を替へる手掛かり）。
    public var isShifted: Bool { yatate_henkan_is_shifted(handle) != 0 }

    /// 画面に出す未確定文字列。Kana 段では仮名、Henkan 段では**新字体の表記**。
    public var preedit: String { coreText(yatate_henkan_preedit(handle)) }

    /// いま抱へてゐる読み（段に依らず仮名）。
    public var yomi: String { coreText(yatate_henkan_yomi(handle)) }

    /// 墨の氣配 — 次の一打の分布。変換中は立たない。
    public var field: ActionField { Kehai.parse(coreText(yatate_henkan_kehai(handle))) }

    /// 注目してゐる文節の番号。
    public var focus: Int { Int(yatate_henkan_focus(handle)) }

    /// 注目してゐる文節で選ばれてゐる候補の番号。
    public var chosen: Int { Int(yatate_henkan_chosen(handle)) }

    /// 注目してゐる文節の候補（Kana 段では空）。
    public var candidates: [Candidate] {
        coreRows(coreText(yatate_henkan_candidates(handle))).compactMap { row in
            guard row.count == 3, let cost = Int(row[1]) else { return nil }
            return Candidate(surface: row[0], cost: cost, inJisho: row[2] == "1")
        }
    }

    // MARK: - 覚え（打ち手が選び直した変換・core/src/oboe.rs）

    /// 覚えを仕舞ふ形で。殻は**自分の入れ物にだけ**書く（外へは送らない）。
    public var oboeTSV: String { coreText(yatate_henkan_oboe_tsv(handle)) }

    /// 覚えてゐる対の数。
    public var oboeCount: Int { Int(yatate_henkan_oboe_count(handle)) }

    /// 仕舞つておいた覚えを渡す。
    public func loadOboe(_ tsv: String) {
        tsv.withCore { yatate_henkan_load_oboe(handle, $0) }
    }

    /// 覚えが変はつたか（読むと降りる）。立つてゐたら仕舞ひ直す。
    public func takeOboeDirty() -> Bool { yatate_henkan_take_oboe_dirty(handle) != 0 }

    /// この欄で覚えるか（パスワード欄などでは `false`——覚えず、覚えを使ひもしない）。
    public func setLearning(_ on: Bool) { yatate_henkan_set_learning(handle, on ? 1 : 0) }

    /// 注目文節の `index` 番の候補を覚えてゐるか。
    public func isLearned(candidate index: Int) -> Bool {
        index >= 0 && yatate_henkan_candidate_is_learned(handle, index) != 0
    }

    /// 注目文節の `index` 番の候補を覚えから忘れる。
    @discardableResult
    public func forget(candidate index: Int) -> Act {
        guard index >= 0 else { return .swallow }
        return act(yatate_henkan_forget_candidate(handle, index))
    }

    /// 注目文節で選んでゐる表記を覚えから忘れる（物理鍵盤の Shift+Delete）。
    @discardableResult
    public func forgetChosen() -> Act { act(yatate_henkan_forget_chosen(handle)) }

    /// 覚えを全部忘れる。
    public func clearOboe() { yatate_henkan_clear_oboe(handle) }

    /// 注目文節の**綴りの代案**（歴史的仮名遣ひの綴り。漢字は含まない・core/src/tsuzuri.rs）。
    /// 普通の候補とは別に見せる。選んだら `swapYomi` へ渡す（確定はしない）。
    public var daian: [String] {
        coreText(yatate_henkan_daian(handle)).split(separator: "\n").map(String.init)
    }

    /// 綴りの代案で差し替へた読みを戻せるか。
    public var canRevert: Bool { yatate_henkan_can_revert(handle) != 0 }

    /// 直前の差し替へで替へられた元の綴り（戻る鍵の名に使ふ）。戻せないなら `nil`。
    public var swappedFrom: String? {
        let s = coreText(yatate_henkan_swapped_from(handle))
        return s.isEmpty ? nil : s
    }

    /// 変換中の文節（Kana 段では空）。
    public var segments: [Segment] {
        coreRows(coreText(yatate_henkan_segments(handle))).compactMap { row in
            guard row.count == 3, let chosen = Int(row[1]) else { return nil }
            return Segment(yomi: row[0], chosen: chosen, surface: row[2])
        }
    }

    /// 注目文節が未確定文字列の何**文字目**（Unicode スカラ）から何文字か。
    /// **下線を引き分ける**ために殻が使ふ（IMKit の marked text・TSF の表示属性）。
    public var focusRange: (start: Int, length: Int) {
        var start = 0
        var length = 0
        yatate_henkan_focus_range(handle, &start, &length)
        return (start, length)
    }

    /// 同じものを **UTF-16** で。`NSRange` を要る殻（IMKit）はこちらを使ふ。
    ///
    /// 換算を殻ごとに書けば四度書くことになり、四度目に間違へる（[`utf16Range`]）。
    public var focusRangeUTF16: (location: Int, length: Int) {
        let (start, length) = focusRange
        return utf16Range(scalarStart: start, scalarLength: length, in: preedit)
    }

    /// この鍵を矢立が受け取るべきか。**副作用禁止**の問合せである。
    public func wantsKey(_ ch: Character) -> Bool {
        yatate_henkan_wants_key(handle, coreScalar(ch)) != 0
    }

    // MARK: - 打つ

    /// 原器の一打（位置から引いた文字を渡す）。
    public func key(_ ch: Character) -> Act {
        act(yatate_henkan_key(handle, coreScalar(ch)))
    }

    /// 仮名を**直に**積む（硝子の鍵盤用。二行配列は原器の写像を経ない）。
    @discardableResult
    public func insertKana(_ kana: String) -> Act {
        act(kana.withCore { yatate_henkan_insert_kana(handle, $0) })
    }

    /// Space —— 未変換なら**変換し**、変換中なら**次の候補へ**。
    @discardableResult
    public func convert() -> Act { act(yatate_henkan_convert(handle)) }

    // MARK: - 遠くの候補（T2・サーバ校合）

    /// 遠くの変換器の候補を足す。足した数を返す（0 なら描き直さなくてよい）。
    ///
    /// `yomi` は**要求を出したときの読み**。応答が届くまでに打ち足したり確定したりしてゐたら、
    /// 核は何もしない。足すのは読みの一致する文節の末尾だけで、並び・選択・注目は
    /// 動かさない（core/src/bunsetsu.rs の `offer`）——指の下で候補を動かさないためである。
    @discardableResult
    public func offer(yomi: String, segments: [KouaiSegment]) -> Int {
        let clean = { (s: String) in !s.isEmpty && !s.contains("\t") && !s.contains("\n") }
        let tsv = segments
            .filter { clean($0.yomi) }
            .map { ([$0.yomi] + $0.surfaces.filter(clean)).joined(separator: "\t") }
            .joined(separator: "\n")
        return yomi.withCore { y in
            tsv.withCore { t in Int(yatate_henkan_offer(handle, y, t)) }
        }
    }

    @discardableResult
    public func nextCandidate() -> Act { act(yatate_henkan_next_candidate(handle)) }

    @discardableResult
    public func prevCandidate() -> Act { act(yatate_henkan_prev_candidate(handle)) }

    /// 候補を番号で選ぶ（候補窓を持つ殻が使ふ）。
    @discardableResult
    public func choose(_ index: Int) -> Act {
        act(yatate_henkan_choose(handle, index))
    }

    /// 注目文節の読みを綴りの代案へ**差し替へて変換し直す**。確定はしない。
    /// `daian` に無い綴りは受けない（`.swallow`）。
    @discardableResult
    public func swapYomi(_ spelling: String) -> Act {
        act(spelling.withCore { yatate_henkan_swap_yomi(handle, $0) })
    }

    /// 直前の綴りの差し替へを取り消し、元の読みと文節へ戻す（変換中のまま）。
    @discardableResult
    public func revertYomi() -> Act { act(yatate_henkan_revert_yomi(handle)) }

    /// 綴りの代案を順に送る（候補窓に触れない物理鍵盤の Shift+↓）。尽きたら元の読みへ戻る。
    @discardableResult
    public func cycleTsuzuri() -> Act { act(yatate_henkan_cycle_tsuzuri(handle)) }

    @discardableResult
    public func focusNext() -> Act { act(yatate_henkan_focus_next(handle)) }

    @discardableResult
    public func focusPrev() -> Act { act(yatate_henkan_focus_prev(handle)) }

    /// 注目文節を一字**伸ばす**（Shift+→）。
    @discardableResult
    public func growFocus() -> Act { act(yatate_henkan_grow_focus(handle)) }

    /// 注目文節を一字**縮める**（Shift+←）。
    @discardableResult
    public func shrinkFocus() -> Act { act(yatate_henkan_shrink_focus(handle)) }

    /// 一字消す。**変換中は消さず、変換を解いて仮名へ戻す**。
    @discardableResult
    public func backspace() -> Act { act(yatate_henkan_backspace(handle)) }

    /// 「゛」の鍵 — 打ちかけの末尾の字を、濁點・半濁點・小書きの次の形へ替へる。
    @discardableResult
    public func nigori() -> Act { act(yatate_henkan_nigori(handle)) }

    /// 変換を解いて仮名の段へ戻す（読みは失はない）。
    @discardableResult
    public func unconvert() -> Act { act(yatate_henkan_unconvert(handle)) }

    /// Esc —— 変換中なら一段戻し、仮名の段なら捨てる。
    @discardableResult
    public func cancel() -> Act { act(yatate_henkan_cancel(handle)) }

    /// Enter —— 確定。**旧字体はここで機械が定まる。**
    @discardableResult
    public func commit() -> Act { act(yatate_henkan_commit(handle)) }

    /// 入力欄が替はつた等で全部捨てる。
    public func reset() { yatate_henkan_reset(handle) }

    /// 前に書いた文を渡す（次の変換から、同じ読みの語はこの文に在る方を選ぶ・core/src/bunmyaku.rs）。
    public func setContext(_ text: String) {
        text.withCore { yatate_henkan_set_context(handle, $0) }
    }

    private func act(_ code: Int32) -> Act {
        switch code {
        case YATATE_ACT_UPDATE: return .update
        case YATATE_ACT_SWALLOW: return .swallow
        case YATATE_ACT_CANCEL: return .cancel
        case YATATE_ACT_COMMIT:
            return .commit(coreText(yatate_henkan_take_commit(handle)))
        case YATATE_ACT_COMMIT_THEN_UPDATE:
            return .commitThenUpdate(coreText(yatate_henkan_take_commit(handle)))
        default: return .passthrough
        }
    }
}
