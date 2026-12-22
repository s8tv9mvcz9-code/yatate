// 作文（文語化・検点）が Swift の口から核と同じ答へを返すこと。規則そのものは
// core/src/sakubun.rs と core/tests/sakubun.rs が縛る。

import XCTest

@testable import YatateCore

final class SakubunTests: XCTestCase {
    func testBungoka() {
        let r = bungoka("今日はいい天気です。")
        XCTAssertEqual(r.text, "今日はよき天氣なり。")
        XCTAssertTrue(r.changed)
        XCTAssertTrue(r.kaki.contains { $0.rule == "kyuji" && $0.from == "気" && $0.to == "氣" })
        XCTAssertTrue(r.kaki.contains { $0.rule == "bunmatsu" })
    }

    func testBungoIsLeftAlone() {
        let r = bungoka("思ひを言ふ。")
        XCTAssertEqual(r.text, "思ひを言ふ。")
        XCTAssertFalse(r.changed)
    }

    func testKenten() {
        let k = kenten("今日はいい天気です。")
        XCTAssertTrue(k.contains { $0.rule == "R1" && $0.found == "気" && $0.isError })
        XCTAssertTrue(k.contains { $0.rule == "R10" && $0.found == "です" })
        XCTAssertTrue(kenten("今日は良き天氣なり。").isEmpty)
    }
}
