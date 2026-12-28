// 記号の面 — 常用・約物・符號・漢數・算用・半角の頁。並びは核（core/src/yakumono.rs）の表をそのまま描く。
//
// Swift 側は並びを一つも覚えない（Android の殻も同じ表を描く。二枚目の地図を作らない）。
// 一頁目は文語の文に要る約物（句読点・括弧・踊り字・合略仮名・庵点）。

import YatateFFI

/// 記号の面の一頁。
public struct KigouMen: Equatable, Sendable {
    /// 頁の名（頁を替へる鍵に書く）。
    public let name: String
    /// 段。上から。最後の段は頁を替へる鍵と ⌫ の場所を残して短い。
    public let rows: [[String]]
}

public enum Kigou {
    /// 記号の面の頁（核の順）。
    public static let men: [KigouMen] = {
        var out: [KigouMen] = []
        for row in coreRows(coreText(yatate_kigou_men())) where row.count >= 2 {
            let name = row[0]
            let keys = Array(row.dropFirst())
            if let last = out.last, last.name == name {
                out[out.count - 1] = KigouMen(name: name, rows: last.rows + [keys])
            } else {
                out.append(KigouMen(name: name, rows: [keys]))
            }
        }
        return out
    }()
}
