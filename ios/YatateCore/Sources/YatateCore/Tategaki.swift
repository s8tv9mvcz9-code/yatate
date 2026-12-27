// 縦書きの字形 — 文机の紙面に縦に並べる一字一字の置き方。
//
// 文机（FuzukueView）は書かれた文を一字づつ縦に積む。横書きの字形のまま積むと、
// 句読点「、」「。」は升目の左下に落ち、「ー」「〜」は横に寝たまま、括弧「「」」は
// 横向きに開き、小書きの「っ」「ゃ」は升目の真ん中に座る——縦書きの紙面にならない。
// ここでは一字ごとに、縦書き用の字（Unicode の縦書き用形・U+FE10〜FE19, FE30〜FE4F）へ
// 替へるか、九十度回すか、小書きとして右上へ寄せるかを決める。画面は知らない（決定的・依存ゼロ）。

/// 縦書きでの一字の置き方。
public enum TategakiPlacement: Equatable, Sendable {
    /// そのまま置く（漢字・仮名など）。
    case plain
    /// 九十度右へ回して置く（長音符・波線・ダッシュ）。
    case rotated
    /// 小書きの仮名。升目の右上へ寄せて置く。
    case small
}

/// 縦書きの一字。
public struct TategakiGlyph: Equatable, Sendable {
    /// 置く字（縦書き用形へ替へた後）。
    public let text: String
    public let placement: TategakiPlacement
}

public enum Tategaki {
    /// 縦書き用形へ替へる字。縦書き用形は字形そのものが升目の右上（句読点）・縦向き（括弧）に
    /// 作られてゐるので、替へるだけで正しく立つ。
    static let vertical: [Character: Character] = [
        "、": "\u{FE11}", "。": "\u{FE12}", "，": "\u{FE10}", "．": "\u{FE12}",
        "：": "\u{FE13}", "；": "\u{FE14}", "！": "\u{FE15}", "？": "\u{FE16}",
        "…": "\u{FE19}", "‥": "\u{FE30}",
        "「": "\u{FE41}", "」": "\u{FE42}", "『": "\u{FE43}", "』": "\u{FE44}",
        "（": "\u{FE35}", "）": "\u{FE36}", "(": "\u{FE35}", ")": "\u{FE36}",
        "〔": "\u{FE39}", "〕": "\u{FE3A}", "【": "\u{FE3B}", "】": "\u{FE3C}",
        "《": "\u{FE3D}", "》": "\u{FE3E}", "〈": "\u{FE3F}", "〉": "\u{FE40}",
        "［": "\u{FE47}", "］": "\u{FE48}", "｛": "\u{FE37}", "｝": "\u{FE38}",
        "〖": "\u{FE17}", "〗": "\u{FE18}",
    ]

    /// 回して置く字（縦書き用形の無いもの）。
    static let rotated: Set<Character> = ["ー", "〜", "～", "―", "—", "–", "-", "－", "＝", "=", "→", "←"]

    /// 小書きの仮名。
    static let small: Set<Character> = [
        "ぁ", "ぃ", "ぅ", "ぇ", "ぉ", "っ", "ゃ", "ゅ", "ょ", "ゎ", "ゕ", "ゖ",
        "ァ", "ィ", "ゥ", "ェ", "ォ", "ッ", "ャ", "ュ", "ョ", "ヮ", "ヵ", "ヶ",
    ]

    /// 一字の縦書きでの置き方。
    public static func glyph(_ ch: Character) -> TategakiGlyph {
        if let v = vertical[ch] {
            return TategakiGlyph(text: String(v), placement: .plain)
        }
        if rotated.contains(ch) {
            return TategakiGlyph(text: String(ch), placement: .rotated)
        }
        if small.contains(ch) {
            return TategakiGlyph(text: String(ch), placement: .small)
        }
        return TategakiGlyph(text: String(ch), placement: .plain)
    }

    /// 鍵の札を縱の字形で見せる字。英字と半角は横のままで正しいので入れない。
    static let fuda: Set<Character> = [
        "ー", "〜", "―", "…", "‥", "、", "。", "，", "「", "」", "『", "』", "（", "）", "〔", "〕", "【", "】",
        "〈", "〉", "《", "》", "［", "］", "｛", "｝",
    ]

    /// 鍵の札の置き方。縱の字形で見せる字でなければ `nil`（そのまま描く）。
    public static func fuda(_ label: String) -> TategakiGlyph? {
        guard label.count == 1, let ch = label.first, fuda.contains(ch) else { return nil }
        return glyph(ch)
    }

    /// 文を縦書きの字の並びへ。
    public static func glyphs(_ text: String) -> [TategakiGlyph] {
        text.map(glyph)
    }
}
