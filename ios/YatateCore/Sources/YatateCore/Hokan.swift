// 文の補完 — 打ちかけの文の続きを候補に出す。**頭脳は核に在る**（core/src/hokan.rs）。
//
// 読みを打つてゐる間は打ちかけの語を伸ばし（予測）、確定した直後は確定した文の末尾から
// 次に来やすい語を出す（続き）。どちらも端末の中だけで決まり、通信しない。

import Foundation
import YatateFFI

/// 文の補完の一候補。
public struct Yosoku: Equatable, Sendable {
    /// 表記（新字体のまま。確定のとき旧字体になる）。
    public let surface: String
    /// この候補が書く文の読み（打ちかけの読みを頭に含む）。取り消しで読みへ戻すのに使ふ。
    public let yomi: String
}

public enum Hokan {
    /// `context`（入力欄のカーソルより前の確定した文）と打つてゐる読み `yomi` から、
    /// 補完の候補を確からしい順に `limit` 本まで。読みが空なら確定した文の続き。
    public static func yosoku(context: String, yomi: String, limit: Int = 4) -> [Yosoku] {
        let text = context.withCore { c in
            yomi.withCore { y in coreText(yatate_yosoku(c, y, max(0, limit))) }
        }
        return coreRows(text).compactMap { row in
            row.count >= 2 ? Yosoku(surface: row[0], yomi: row[1]) : nil
        }
    }

    /// 続きの索引を裏で組んでおく（最初の一回だけ数十ミリ秒かかるので、鍵盤を出した時に呼ぶ）。
    public static func warm() {
        DispatchQueue.global(qos: .utility).async {
            _ = yosoku(context: "雨", yomi: "", limit: 1)
        }
    }
}
