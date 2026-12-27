import XCTest

@MainActor final class Toru: XCTestCase {
    private let app = XCUIApplication()
    private let dir = URL(fileURLWithPath: ProcessInfo.processInfo.environment["SATSUEI_DIR"] ?? "/tmp/satsuei")
    private func shoot(_ n: String) { try? XCUIScreen.main.screenshot().pngRepresentation.write(to: dir.appendingPathComponent(n + ".png")) }

    func test1_Kenban() {
        for (b, dark) in [("haru", false), ("haru2", false), ("aki", false), ("umi", false), ("yamabuki", false), ("muji", false), ("yuyake", true), ("aki", true)] {
            XCUIDevice.shared.appearance = dark ? .dark : .light
            app.launchEnvironment["BAMEN"] = b
            app.launch()
            Thread.sleep(forTimeInterval: 2)
            shoot("kenban-\(b)\(dark ? "-yoru" : "")")
        }
    }

    private static let rows = ["あいうえお", "かきくけこ", "さしすせそ", "たちつてと", "なにぬねの", "はひふへほ", "まみむめも", "や　ゆ　よ", "らりるれろ", "わゐ　ゑを"]
    func test2_App() {
        XCUIDevice.shared.appearance = .light
        app.launchEnvironment["BAMEN"] = "app"
        app.launch()
        let ue = app.swipeUp
        ue(.slow); ue(.slow); Thread.sleep(forTimeInterval: 1); shoot("annai")
        app.tabBars.buttons["文机"].firstMatch.tap()
        let clear = app.buttons["清める"]
        XCTAssertTrue(clear.waitForExistence(timeout: 10))
        let top = Double(clear.frame.maxY) + 6, bottom = Double(app.tabBars.firstMatch.frame.minY) - 10
        let grid = Double(app.frame.width) - 68
        for kana in "かなしきなみたのあきさめ" {
            let col = Self.rows.firstIndex { $0.contains(kana) }!
            let r = Self.rows[col]; let dan = Double(r.distance(from: r.startIndex, to: r.firstIndex(of: kana)!))
            app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 10 + grid - grid / 11 * (Double(col) + 0.5), dy: top + (bottom - top) / 5 * (dan + 0.5))).tap()
        }
        Thread.sleep(forTimeInterval: 1.5); shoot("fuzukue")
        XCUIDevice.shared.appearance = .dark; Thread.sleep(forTimeInterval: 1.5); shoot("fuzukue-yoru")
        XCUIDevice.shared.appearance = .light
        app.tabBars.buttons["作文"].firstMatch.tap()
        let ed = app.textViews.firstMatch
        ed.tap(); ed.typeText("夏の海で笑つた。")
        app.buttons["文語にする"].firstMatch.tap()
        Thread.sleep(forTimeInterval: 0.5); ue(.slow); Thread.sleep(forTimeInterval: 1.5); shoot("sakubun")
    }
}
