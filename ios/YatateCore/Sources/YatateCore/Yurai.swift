// 候補の由来 — ふりがな（歴史的仮名遣ひ）と出典。**頭脳は核に在る**（core/src/yurai.rs）。
//
// 候補を長押しすると、その候補の字ごとの読みと、どの辞書・どの規則（契沖・宣長・文語文法・
// 『廣韻』の音韻地位と國語の規則表の行・新字体→旧字体の対応表）に拠つたかを見せる。
// 端末の中だけで決まり、通信しない。

import Foundation
import YatateFFI

/// ふりがなの一区切り。`yomi` が空なら仮名（振らない）。
public struct Rubi: Equatable, Sendable {
    public let moji: String
    public let yomi: String
}

/// 出典の一行。
public struct Shutten: Equatable, Sendable {
    /// 種類（jisho・kanazukai・katsuyo・jion・reigai・kokugo・kyuji）。
    public let kind: String
    /// 出典の名。
    public let mei: String
    /// この候補で何に拠つたか。
    public let naiyou: String
}

/// 候補ひとつの由来。
public struct Yurai: Equatable, Sendable {
    /// 確定する表記（舊字體）。
    public let surface: String
    /// 打ち手の読み（歴史的仮名遣ひ）。
    public let yomi: String
    public let rubi: [Rubi]
    public let shutten: [Shutten]

    /// 読み `yomi` で表記 `surface` の候補の由来。表記が空なら `nil`。
    public static func shiraberu(yomi: String, surface: String) -> Yurai? {
        let text = yomi.withCore { y in surface.withCore { s in coreText(yatate_yurai(y, s)) } }
        let rows = coreRows(text)
        guard let head = rows.first, head.count >= 2 else { return nil }
        var rubi: [Rubi] = []
        var shutten: [Shutten] = []
        for row in rows.dropFirst() {
            switch row.first {
            case "ruby" where row.count >= 3:
                rubi.append(Rubi(moji: row[1], yomi: row[2]))
            case "src" where row.count >= 4:
                shutten.append(Shutten(kind: row[1], mei: row[2], naiyou: row[3]))
            default:
                continue
            }
        }
        return Yurai(surface: head[0], yomi: head[1], rubi: rubi, shutten: shutten)
    }
}
