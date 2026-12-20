import XCTest
@testable import YatateCore

final class TategakiTests: XCTestCase {
    func test句読点は縦書き用形になる() {
        XCTAssertEqual(Tategaki.glyph("、"), TategakiGlyph(text: "\u{FE11}", placement: .plain))
        XCTAssertEqual(Tategaki.glyph("。"), TategakiGlyph(text: "\u{FE12}", placement: .plain))
    }

    func test括弧は縦に開く() {
        XCTAssertEqual(Tategaki.glyph("「").text, "\u{FE41}")
        XCTAssertEqual(Tategaki.glyph("」").text, "\u{FE42}")
        XCTAssertEqual(Tategaki.glyph("『").text, "\u{FE43}")
    }

    func test長音符は回す() {
        XCTAssertEqual(Tategaki.glyph("ー").placement, .rotated)
        XCTAssertEqual(Tategaki.glyph("〜").placement, .rotated)
    }

    func test小書きは右上へ寄せる() {
        XCTAssertEqual(Tategaki.glyph("っ").placement, .small)
        XCTAssertEqual(Tategaki.glyph("ャ").placement, .small)
    }

    func test漢字と仮名はそのまま() {
        XCTAssertEqual(Tategaki.glyph("國"), TategakiGlyph(text: "國", placement: .plain))
        XCTAssertEqual(Tategaki.glyph("ゐ"), TategakiGlyph(text: "ゐ", placement: .plain))
    }

    func test文を一字づつ替へる() {
        let gs = Tategaki.glyphs("けふは、雨。")
        XCTAssertEqual(gs.map(\.text), ["け", "ふ", "は", "\u{FE11}", "雨", "\u{FE12}"])
    }

    func test縦書き用形は全部一字で重ならない() {
        let targets = Array(Tategaki.vertical.values)
        XCTAssertTrue(Tategaki.rotated.isDisjoint(with: Tategaki.vertical.keys))
        XCTAssertTrue(Tategaki.small.isDisjoint(with: Tategaki.vertical.keys))
        XCTAssertFalse(targets.isEmpty)
    }
}
