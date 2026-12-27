// YatateCore の検証 — 核（core/・Rust）へ載せ替へた後も、Swift から見える
// 振る舞ひが変はつてゐないこと。
//
// **表の SSOT はここには無い。** 旧字は ssot/kyuji.py、五十音と氣配は核である。
// ここが見るのは「Swift の口から同じ答へが出るか」で、
// 数の一致そのものは ParityTests が黄金ベクトルで縛る。

import XCTest

@testable import YatateCore

final class CoreTests: XCTestCase {
    func testKyujiMap() {
        XCTAssertEqual(KyujiTable.map.count, 288)
        XCTAssertEqual(toKyuji("万国の学"), "萬國の學")
        // 曖昧な新字体（弁予余欠芸）は写像から除外され、素通しになる
        XCTAssertEqual(toKyuji("弁"), "弁")
        XCTAssertTrue(KyujiTable.ambiguous.contains("弁"))
        XCTAssertTrue(KyujiTable.map.keys.allSatisfy { !KyujiTable.ambiguous.contains($0) })
    }

    func testGojuonLadder() throws {
        let ka = try XCTUnwrap(Gojuon.gyo(named: "か"))
        let ha = try XCTUnwrap(Gojuon.gyo(named: "は"))
        let ta = try XCTUnwrap(Gojuon.gyo(named: "た"))
        let na = try XCTUnwrap(Gojuon.gyo(named: "な"))
        let ya = try XCTUnwrap(Gojuon.gyo(named: "や"))
        let wa = try XCTUnwrap(Gojuon.gyo(named: "わ"))

        XCTAssertEqual(ka.kana(dan: 1), "き")
        XCTAssertEqual(ka.kana(dan: 1, deflect: .daku), "ぎ")
        XCTAssertEqual(ha.kana(dan: 0, deflect: .ko), "ぱ")
        XCTAssertEqual(ta.kana(dan: 2, deflect: .ko), "っ")
        // 歴史的仮名遣ひの第一級市民
        XCTAssertEqual(wa.kana(dan: 1), "ゐ")
        XCTAssertEqual(wa.kana(dan: 3), "ゑ")
        // や行・わ行も五段を空けない（や い ゆ え よ・わ ゐ う ゑ を。や行の え は ア行と同じ字）
        XCTAssertEqual(ya.kana(dan: 1), "い")
        XCTAssertEqual(ya.kana(dan: 3), "え")
        XCTAssertEqual(wa.kana(dan: 2), "う")
        // 空きスロットは埋めない（位置の筋肉記憶を守る）
        XCTAssertNil(na.kana(dan: 0, deflect: .daku))
        // 二行配列の列も核の並びから来る
        XCTAssertEqual(Gojuon.firstLine.map(\.name), ["あ", "か", "さ", "た", "な"])
        XCTAssertEqual(Gojuon.secondLine.map(\.name), ["は", "ま", "や", "ら", "わ"])
    }

    func testKehai() {
        // 空の作業帯 = 文の頭の分布
        let start = Kehai.field(after: "")
        XCTAssertNotNil(start.peak)
        XCTAssertFalse(start.ink.isEmpty, "氣配の表が核から届いてゐない")
        // 正かなの道 — 「くわ」の後は ん（くわんおむ）、「してゐ」の後は ら行（してゐる）
        XCTAssertGreaterThan(Kehai.field(after: "くわ").ink[.moji("ん")] ?? 0, 0.5)
        let wi = Kehai.field(after: "してゐ")
        XCTAssertEqual(wi.peak, .gyo("ら"))
        XCTAssertEqual(wi.dan["ら"]?.count, 5)
        // 「です」の後は文の終はる気配 — 。 の鍵が濃い
        XCTAssertGreaterThan(Kehai.field(after: "本です").ink[.moji("。")] ?? 0, 0.3)
        // 漢字の後は助詞と送り仮名
        XCTAssertEqual(Kehai.field(after: "漢").peak, .gyo("な"))
        // 墨は 0...1 に正規化されてゐる
        XCTAssertTrue(start.ink.values.allSatisfy { $0 > 0 && $0 <= 1.0 })
    }

    func testComposer() {
        var c = Composer()
        c.append("けふは学の日")
        c.deleteLast()
        XCTAssertEqual(c.text, "けふは学の")
        XCTAssertEqual(c.commit(), "けふは學の")
        XCTAssertTrue(c.isEmpty)
    }

    /// 核の手綱が入力欄ごとに独立してゐること。
    ///
    /// 参照型にしたので、写しても同じ状態を指す——**それが正しい**。
    /// 別々に起こしたものが混ざらないことを確かめる（混ざれば別の欄へ字が漏れる）。
    func testSessionsAreIndependent() {
        let a = Session()
        let b = Session()
        _ = a.key("0")  // あ
        XCTAssertEqual(a.preedit, "あ")
        XCTAssertEqual(b.preedit, "", "別の入力欄へ漏れてゐる")
        b.cancel()
        XCTAssertEqual(a.preedit, "あ", "他方の取り消しに巻き込まれてゐる")
    }
}
