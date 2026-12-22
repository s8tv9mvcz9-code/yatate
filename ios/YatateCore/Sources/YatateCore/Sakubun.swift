// 作文 — 現代の文を旧字旧仮名の文語体へ書き直す（文語化）と、口語の残りを見つける（検点）。
//
// **規則は核（core/src/sakubun.rs）に在る。** bungo-rag の作文は LLM に書き直させるが、
// 矢立は通信しないので、機械で決まる部分（文末・仮名遣ひ・語彙・旧字体）だけを核に焼いた。
// ここは核の答へ（文と TSV）を Swift の値へ運ぶだけで、規則を一つも持たない。

import YatateFFI

/// 文語化で直した一箇所（bungo-rag の【ポイント】に当たる）。
public struct Kaki: Equatable, Sendable {
    /// どの段で直したか（goi 語彙・kana 仮名遣ひ・bunmatsu 文末・setsuzoku 繋ぎ・rentai 連体・kyuji 旧字体）。
    public let rule: String
    public let from: String
    public let to: String
    public let note: String
    /// 同じ直しが何度起きたか。
    public let count: Int
}

/// 文語化の結果。
public struct Bungoka: Equatable, Sendable {
    /// 書き直した文（旧字体まで済ませてある）。
    public let text: String
    /// 直した箇所。空なら何も変へてゐない。
    public let kaki: [Kaki]

    public var changed: Bool { !kaki.isEmpty }
}

/// 口語・新字体・現代仮名遣ひの残り一つ（bungo-rag のリンタの R1・R2・R5・R10・R11 と、矢立の Y1）。
public struct Kizu: Equatable, Sendable {
    public let rule: String
    /// 規範に反するのが確かなら true（error）、文脈によるなら false（warning）。
    public let isError: Bool
    /// 文の何文字目から何文字か（**Unicode スカラ**で数へる。下線に使ふなら `utf16Range` で換算する）。
    public let start: Int
    public let length: Int
    public let found: String
    public let note: String
}

/// 現代の文を文語へ書き直す。
public func bungoka(_ text: String) -> Bungoka {
    let out = text.withCore { coreText(yatate_bungoka($0)) }
    let rows = text.withCore { coreRows(coreText(yatate_bungoka_kaki($0))) }
    let kaki = rows.compactMap { r -> Kaki? in
        guard r.count == 5, let n = Int(r[4]) else { return nil }
        return Kaki(rule: r[0], from: r[1], to: r[2], note: r[3], count: n)
    }
    return Bungoka(text: out, kaki: kaki)
}

/// 文の中の口語・新字体・現代仮名遣ひの残りを、位置の順に返す。
public func kenten(_ text: String) -> [Kizu] {
    let rows = text.withCore { coreRows(coreText(yatate_kenten($0))) }
    return rows.compactMap { r -> Kizu? in
        guard r.count == 6, let s = Int(r[2]), let l = Int(r[3]) else { return nil }
        return Kizu(rule: r[0], isError: r[1] == "error", start: s, length: l, found: r[4], note: r[5])
    }
}
