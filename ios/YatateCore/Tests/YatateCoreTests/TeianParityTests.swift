// 打つてゐる間の候補の列が、三つの殻で同じか。
//
// web の殻は核の `Henkan::teian`（core/src/henkan/teian.rs）をそのまま使ひ、iOS は
// `KeyboardState.makeSuggestions` が Swift で同じ並べ方をする。片方だけ直すと、同じ読みを
// 打つても iPhone と web で違ふ列が出る。核の書いた黄金ベクトルに iOS の列を照らして防ぐ。
//
// 期待値はここに書かない（ベクトルは `cd core && cargo run --bin gen-vectors` が書く）。

import XCTest

@testable import YatateCore

final class TeianParityTests: XCTestCase {
    func testSuggestionsMatchTheCore() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { root.deleteLastPathComponent() }
        let data = try Data(contentsOf: root.appendingPathComponent("core/vectors/teian.json"))
        let v = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        let cases = try XCTUnwrap(v["cases"] as? [[String: Any]])
        XCTAssertFalse(cases.isEmpty, "ベクトルが空（ゲートが無効化されてゐる）")

        for c in cases {
            let yomi = try XCTUnwrap(c["yomi"] as? String)
            let s = KeyboardState()
            var text = ""
            s.onInsert = { text += $0 }
            s.onDeleteBackward = { if !text.isEmpty { text.removeLast() } }
            s.contextBefore = { text }

            s.tap(yomi, from: .gyo("あ"))
            XCTAssertEqual(s.suggestions, c["teian"] as? [String], "\(yomi) を打つてゐる間の列")
            XCTAssertEqual(s.daian, c["daian"] as? [String], "\(yomi) を打つてゐる間の綴りの代案")
            s.pickSuggestion(0)
            XCTAssertEqual(text, c["commit"] as? String, "\(yomi) の先頭を押した時の確定")
            XCTAssertEqual(s.suggestions, c["tsuzuki"] as? [String], "\(yomi) を確定した後の列")
        }
    }
}
