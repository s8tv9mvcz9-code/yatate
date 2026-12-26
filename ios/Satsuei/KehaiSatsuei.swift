// 墨の氣配を撮る — 本物のアプリと鍵盤を指で動かし、その画面をそのまま写す。
//
// 絵は作らない。鍵を打つのも、面を切り替へるのも、利用者と同じ道を通る。写すのは OS の画面撮りで、
// 後から手を入れない。何を打つかは core の氣配の表を見て選んだ:
//   かむがへ → へ の次は「て」が一番濃い（考へて）。筆脈は は行の鍵から た行の鍵へ走る
//   けふのつき → き の次は「な」（今日の月なり）。候補の列も 今日の月・月影・月夜 と揃ふ
//
// 走らせるのは ios/scripts/satsuei.sh（シミュレータの支度と、撮つた絵の受け取りをする）。

import XCTest

@MainActor
final class KehaiSatsuei: XCTestCase {
    private lazy var app = XCUIApplication()

    /// 撮つた絵を置く所（シミュレータは手元の機のファイルへ直に書ける）。
    private let dir = URL(
        fileURLWithPath: ProcessInfo.processInfo.environment["SATSUEI_DIR"] ?? "/tmp/satsuei")

    override func setUp() async throws {
        continueAfterFailure = true
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        XCUIDevice.shared.orientation = .portrait
    }

    override func tearDown() async throws {
        XCUIDevice.shared.appearance = .light
    }

    // MARK: - 場面

    /// 支度 — 設定で矢立の鍵盤を足す。
    func test0_Shitaku() throws {
        addKeyboardInSettings()
    }

    /// 鍵盤（明るい画面）— 打ちかけの「かむがへ」に滲む氣配と筆脈、押へた「た」の梯子。
    func test1_Kenban() throws {
        XCUIDevice.shared.appearance = .light
        try openKenban()
        type("あきのよに")
        press("空白", "変換")
        press("改行", "確定")
        type("かむがへ")
        shoot("02-kehai-kenban")

        // 梯子は押へてゐる間しか出ない。指を下ろしたまま、外の番人（satsuei.sh）に撮らせる
        let (from, to) = stroke(for: "て")
        ask("03-kehai-hashigo", after: 3.0)
        from.press(
            forDuration: 0.2, thenDragTo: to, withVelocity: .slow, thenHoldForDuration: 6.0)
    }

    /// 鍵盤（暗い画面）— 墨は白く抜ける。
    func test2_KenbanYoru() throws {
        XCUIDevice.shared.appearance = .dark
        try openKenban()
        type("けふのつき")
        shoot("04-kehai-kenban-yoru")
    }

    /// 文机 — 一字づつ置いてから、「ふみ」を一筆で続ける。
    func test3_Fuzukue() throws {
        XCUIDevice.shared.appearance = .light
        app.launch()
        tab("文机")
        writeOnPaper("いにしへの", renmen: "ふみ")
        shoot("05-kehai-fuzukue")
    }

    /// 案内 — 作法と「墨の氣配」の説明が隠れずに入る所まで送る。
    func test4_Annai() throws {
        XCUIDevice.shared.appearance = .light
        app.launch()
        shoot("01-yatate")
        app.swipeUp(velocity: .slow)
        Thread.sleep(forTimeInterval: 1.5)
        shoot("06-kehai-setsumei")
    }

    // MARK: - 鍵盤

    /// 作文の欄を開き、矢立の鍵盤を出して、見本の文を消す。
    private func openKenban() throws {
        app.launch()
        tab("作文")
        focusEditor()
        if !summonYatate() {
            dump("kenban-mienai")
            shoot("debug-kenban-mienai")
        }
        XCTAssertTrue(isYatate, "矢立の鍵盤が出ない")
        locateKeys()
        dump("kenban")
        // 見本の文を ⌫ を押し続けて消す（一打 0.08 秒で繰り返す）
        point("⌫").press(forDuration: 4.0)
        Thread.sleep(forTimeInterval: 0.5)
    }

    private func focusEditor() {
        let editor = app.textViews.firstMatch
        XCTAssertTrue(editor.waitForExistence(timeout: 10), "作文の欄が無い")
        // 欄の右下を突いて、文の末へ筆を置く
        editor.coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.85)).tap()
        Thread.sleep(forTimeInterval: 2)
    }

    /// 矢立が出てゐるか。拡張の中身が読み上げの木に出ない版でも、標準の鍵が無いことで見分ける。
    private var isYatate: Bool {
        if app.staticTexts["矢立 ─ 楷"].waitForExistence(timeout: 1.5) { return true }
        return globe.exists && !app.keyboards.keys.firstMatch.exists
    }

    private var globe: XCUIElement {
        app.buttons.matching(
            NSPredicate(format: "label IN %@", ["次のキーボード", "Next keyboard", "Next Keyboard"])
        ).firstMatch
    }

    /// 矢立が出るまで地球儀を押す。
    private func summonYatate() -> Bool {
        for i in 0..<6 {
            shoot("debug-chikyuugi-\(i)")
            if isYatate { return true }
            guard globe.exists else {
                log("地球儀が見つからない（\(i) 度目）")
                return false
            }
            globe.tap()
            Thread.sleep(forTimeInterval: 1)
        }
        return isYatate
    }

    /// 設定 → 一般 → キーボード → キーボード → 新しいキーボードを追加 → 矢立（利用者と同じ道）。
    private func addKeyboardInSettings() {
        let settings = XCUIApplication(bundleIdentifier: "com.apple.Preferences")
        settings.launch()
        for (i, names) in [
            ["一般", "General"], ["キーボード", "Keyboard"], ["キーボード", "Keyboards"],
            ["新しいキーボードを追加", "Add New Keyboard"], ["矢立"],
        ].enumerated() {
            guard tapRow(in: settings, names) else {
                log("設定で見つからない: \(names)")
                dump("settei-\(i)", of: settings)
                shoot("debug-settei-\(i)")
                break
            }
            Thread.sleep(forTimeInterval: 1.5)
        }
        shoot("debug-settei-owari")
        settings.terminate()
    }

    private func tapRow(in root: XCUIApplication, _ names: [String]) -> Bool {
        let format = names.map { _ in "label BEGINSWITH %@" }.joined(separator: " OR ")
        for _ in 0..<6 {
            let hits = root.cells.matching(NSPredicate(format: format, argumentArray: names))
            _ = hits.firstMatch.waitForExistence(timeout: 2)
            if let row = hits.allElementsBoundByIndex.last(where: { $0.isHittable }) {
                row.tap()
                return true
            }
            root.swipeUp(velocity: .slow)
        }
        return false
    }

    /// 鍵の名 → 画面の上の枠。
    private var frames: [String: CGRect] = [:]

    private func locateKeys() {
        frames = [:]
        let names = "あかさたなはまやらわ".map(String.init) + ["⌫", "ん", "ー", "、", "。"]
        for name in names {
            let text = app.staticTexts.matching(NSPredicate(format: "label == %@", name))
                .allElementsBoundByIndex.last
            let button = app.buttons.matching(NSPredicate(format: "label == %@", name))
                .allElementsBoundByIndex.last
            if let e = button ?? text { frames[name] = e.frame }
        }
        log("見つけた鍵: \(frames.keys.sorted()) \(frames)")
        guard frames.count < names.count else { return }
        // 鍵が読み上げの木に出ない時は、FutakudariView の寸法から割り出す
        let screen = app.frame
        let inset = Double(ProcessInfo.processInfo.environment["SATSUEI_INSET"] ?? "") ?? 75
        let top = Double(screen.height) - inset - 365 + 6 + 30 + 4 + 40 + 4
        let rowH: Double = (365 - 12 - 30 - 40 - 40 - 12 - 20) / 5
        let colW = (Double(screen.width) - 12 - 64 - 10) / 2
        for (c, column) in [["⌫", "ん", "ー", "、", "。"], ["は", "ま", "や", "ら", "わ"], ["あ", "か", "さ", "た", "な"]]
            .enumerated()
        {
            let x: Double = c == 0 ? 6 : 75 + (colW + 5) * Double(c - 1)
            for (r, name) in column.enumerated() where frames[name] == nil {
                let y: Double = top + (rowH + 5) * Double(r)
                frames[name] = CGRect(x: x, y: y, width: c == 0 ? 64 : colW, height: rowH)
            }
        }
    }

    private func at(_ p: CGPoint) -> XCUICoordinate {
        app.coordinate(withNormalizedOffset: .zero)
            .withOffset(CGVector(dx: p.x, dy: p.y))
    }

    private func point(_ key: String) -> XCUICoordinate {
        let f = frames[key] ?? .zero
        return at(CGPoint(x: f.midX, y: f.midY))
    }

    /// 下の段の鍵を押す。名は打ちかけの有無で替はる（空白⇄変換・改行⇄確定）。
    private func press(_ names: String...) {
        let hit = app.buttons.matching(NSPredicate(format: "label IN %@", names)).firstMatch
        if hit.waitForExistence(timeout: 2) {
            hit.tap()
        } else {
            log("鍵が無い: \(names)")
        }
        Thread.sleep(forTimeInterval: 0.4)
    }

    private static let rows: [(String, String, String)] = [
        ("あ", "あいうえお", ""), ("か", "かきくけこ", "がぎぐげご"), ("さ", "さしすせそ", "ざじずぜぞ"),
        ("た", "たちつてと", "だぢづでど"), ("な", "なにぬねの", ""), ("は", "はひふへほ", "ばびぶべぼ"),
        ("ま", "まみむめも", ""), ("や", "や　ゆ　よ", ""), ("ら", "らりるれろ", ""), ("わ", "わゐ　ゑを", ""),
    ]

    /// 一字を書く指の運び — 段は下へ 34pt づつ、濁点は右へ 26pt より大きく（KanaKeyView）。
    private func stroke(for kana: Character) -> (XCUICoordinate, XCUICoordinate) {
        for (gyo, sei, daku) in Self.rows {
            for (letters, dx) in [(sei, 0.0), (daku, 42.0)] {
                guard let i = letters.firstIndex(of: kana) else { continue }
                let dan = Double(letters.distance(from: letters.startIndex, to: i))
                let f = frames[gyo] ?? .zero
                let down: Double = dan == 0 ? 0 : 34 * dan + 14
                let from = CGPoint(x: f.midX, y: f.minY + 8)
                let to = CGPoint(x: from.x + CGFloat(dx), y: from.y + CGFloat(down))
                return (at(from), at(to))
            }
        }
        fatalError("二行配列に無い字: \(kana)")
    }

    private func type(_ text: String) {
        for kana in text {
            let (from, to) = stroke(for: kana)
            from.press(forDuration: 0.05, thenDragTo: to)
        }
        Thread.sleep(forTimeInterval: 0.6)
    }

    // MARK: - 文机

    /// 紙面（右端の列＝あ行、左端＝機能縁）へ、一字づつ触れて書く。終ひの `renmen` は一筆で続ける。
    /// 升の割り方は FuzukueView.cellRect と同じ算術。
    private func writeOnPaper(_ text: String, renmen: String) {
        let clear = app.buttons["清める"]
        XCTAssertTrue(clear.waitForExistence(timeout: 10), "文机が無い")
        clear.tap()
        let top = Double(clear.frame.maxY) + 6
        let bottom = Double(app.tabBars.firstMatch.frame.minY) - 10
        let grid = Double(app.frame.width) - 20 - 40 - 8
        log("紙面: \(top)…\(bottom) 幅 \(grid) 清める \(clear.frame) 帯 \(app.tabBars.firstMatch.frame)")
        func cell(_ kana: Character) -> XCUICoordinate {
            for (col, row) in Self.rows.enumerated() {
                guard let i = row.1.firstIndex(of: kana) else { continue }
                let dan = Double(row.1.distance(from: row.1.startIndex, to: i))
                let x: Double = 10 + grid - grid / 11 * (Double(col) + 0.5)
                let y: Double = top + (bottom - top) / 5 * (dan + 0.5)
                return at(CGPoint(x: x, y: y))
            }
            fatalError("紙面に無い字: \(kana)")
        }
        for kana in text {
            cell(kana).tap()
            Thread.sleep(forTimeInterval: 0.2)
        }
        let ends = renmen.map(cell)
        ends[0].press(
            forDuration: 0.1, thenDragTo: ends[1], withVelocity: XCUIGestureVelocity(rawValue: 140),
            thenHoldForDuration: 0.4)
        Thread.sleep(forTimeInterval: 0.6)
        dump("fuzukue")
    }

    // MARK: - 道具

    private func tab(_ name: String) {
        let button = app.tabBars.buttons[name].firstMatch
        XCTAssertTrue(button.waitForExistence(timeout: 15), "\(name) の札が無い")
        button.tap()
        Thread.sleep(forTimeInterval: 1)
    }

    private func shoot(_ name: String) {
        let png = XCUIScreen.main.screenshot().pngRepresentation
        try? png.write(to: dir.appendingPathComponent("\(name).png"))
    }

    /// 外の番人に、`after` 秒後に撮るやう頼む。
    private func ask(_ name: String, after: Double) {
        try? "\(after)".write(
            to: dir.appendingPathComponent("\(name).tanomi"), atomically: true, encoding: .utf8)
    }

    private func log(_ line: String) { print("撮影: \(line)") }

    private func dump(_ name: String, of root: XCUIApplication? = nil) {
        try? (root ?? app).debugDescription.write(
            to: dir.appendingPathComponent("\(name).txt"), atomically: true, encoding: .utf8)
    }
}
