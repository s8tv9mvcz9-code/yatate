// 情緒の色 — 書いてゐる文の情調を日本の伝統色に写し、画面を染める一揃ひを返す。
//
// **色を決めるのは核（core/src/iro.rs）である。** ここは TSV を Swift の形へ移すだけで、
// 語彙の表も混ぜる式も持たない。Android と web も同じ口を呼ぶので、同じ文からは同じ色が出る。
//
// 渡してよいのは**矢立が自分で書いた文**だけ（docs/privacy.md）。入力欄の文を読んで渡さない。

import SwiftUI
import YatateFFI

/// 画面を染める一揃ひ。どこへ塗るかは殻が決め、どの色かは核が決める。
public struct Someiro: Equatable, Sendable {
    /// 地（鍵盤・紙面）・面（鍵・升）・縁（仮名でない鍵）。
    public let ji: Color, men: Color, fuchi: Color
    /// 墨の気配の色。`kosa`（濃さの上限）× 墨の濃さ の不透明度で重ねる。
    public let sumi: Color
    /// 差し色（選んでゐる候補・確定の鍵・筆脈）と、その上に載せる字の色。
    public let sashi: Color, sashiMoji: Color
    public let kosa: Double

    /// `row` は核の `some` の行（`some\t昼夜\t地\t面\t縁\t墨\t差し色\t字\t濃さ`）。
    init?(row: [String]) {
        guard row.count == 9, let kosa = Double(row[8]) else { return nil }
        let c = row[2...7].compactMap(Sumi.color)
        guard c.count == 6 else { return nil }
        (ji, men, fuchi, sumi, sashi, sashiMoji) = (c[0], c[1], c[2], c[3], c[4], c[5])
        self.kosa = kosa
    }
}

/// 一つの文の情緒の色。
public struct Iro: Equatable, Sendable {
    /// 伝統色（#RRGGBB）とその名。
    public let hex: String, mei: String
    /// 信号の強さ 0…1。
    public let tsuyosa: Double
    /// 情調の名（割合の大きい順）。
    public let jouchou: [String]
    let hiru: Someiro?, yoru: Someiro?

    /// 色の無い文。無地のまま描く。
    public static let muji = Iro(
        hex: "", mei: "", tsuyosa: 0, jouchou: [], hiru: nil, yoru: nil)

    /// 今の明暗で染める一揃ひ。弱い信号では `nil`（無地のまま）。
    public func zome(_ scheme: ColorScheme) -> Someiro? { scheme == .dark ? yoru : hiru }

    /// 「藍鼠（哀愁）」のやうな、色の名と最も強い情調。
    public var na: String { jouchou.first.map { "\(mei)（\($0)）" } ?? mei }

    /// - Parameters:
    ///   - kakareta: **矢立が自分で書いた**今の段落
    ///   - uchikake: 打ちかけ
    ///   - henkanChu: 打ちかけが変換した形か。仮名のままなら核が変換した形にして量る
    public static func hakaru(
        kakareta: String, uchikake: String = "", henkanChu: Bool = false
    ) -> Iro {
        let text = kakareta.withCore { k in
            uchikake.withCore { u in coreText(yatate_iro(k, u, henkanChu ? 1 : 0)) }
        }
        var head: [String] = []
        var moods: [String] = []
        var zome: [String: Someiro] = [:]
        for row in coreRows(text) {
            switch row.first {
            case "iro" where row.count == 6: head = row
            case "jouchou" where row.count == 4: moods.append(row[2])
            case "some" where row.count == 9: zome[row[1]] = Someiro(row: row)
            default: continue
            }
        }
        guard !head.isEmpty else { return .muji }
        return Iro(
            hex: head[1], mei: head[2], tsuyosa: Double(head[3]) ?? 0, jouchou: moods,
            hiru: zome["hiru"], yoru: zome["yoru"])
    }
}

/// 色の札 — 伝統色の丸と、その名。どの画面でも同じ形で出す。
public struct IroFuda: View {
    let iro: Iro
    let mijikaku: Bool
    @Environment(\.colorScheme) private var scheme

    /// `mijikaku` なら情調の名を省いて色の名だけにする（鍵盤の狭い帯）。
    public init(_ iro: Iro, mijikaku: Bool = false) {
        self.iro = iro
        self.mijikaku = mijikaku
    }

    public var body: some View {
        if let zome = iro.zome(scheme), let c = Sumi.color(iro.hex) {
            HStack(spacing: 5) {
                Circle().fill(c)
                    .overlay(Circle().strokeBorder(zome.sashi, lineWidth: 1.5))
                    .frame(width: 15, height: 15)
                Text(mijikaku ? iro.mei : iro.na)
                    .font(.system(size: 13, weight: .semibold))
                    .lineLimit(1)
                    .fixedSize()
            }
            .padding(.leading, 5).padding(.trailing, 8).padding(.vertical, 3)
            .background(zome.fuchi, in: Capsule())
            .foregroundStyle(.primary)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("情緒の色 \(iro.na)")
        }
    }
}
