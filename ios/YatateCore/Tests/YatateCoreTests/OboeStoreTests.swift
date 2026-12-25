// 覚えの置き場 — 端末の外へ出さない（バックアップから外す印）・書いて読み戻せる。
// macOS で回る `swift test` では Time Machine の、iOS では iCloud バックアップの印になる。

import XCTest

@testable import YatateCore

final class OboeStoreTests: XCTestCase {
    private var dir: URL!

    override func setUpWithError() throws {
        dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("yatate-oboe-\(UUID().uuidString)", isDirectory: true)
            .appendingPathComponent("Yatate", isDirectory: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: dir.deletingLastPathComponent())
    }

    /// 印を読む（URL は値を覚えてゐることがあるので、毎回読み直す）。
    private func excluded(_ url: URL) throws -> Bool? {
        var u = url
        u.removeAllCachedResourceValues()
        return try u.resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup
    }

    func testSavedFileRoundTripsAndIsExcludedFromBackup() throws {
        let store = FileOboeStore(directory: dir)
        XCTAssertEqual(store.load(), "", "無ければ空")
        store.save("# yatate oboe v1\nこむがう\t混合\t1\t1\n")
        XCTAssertEqual(store.load(), "# yatate oboe v1\nこむがう\t混合\t1\t1\n")
        let url = try XCTUnwrap(store.url)
        XCTAssertEqual(try excluded(url), true, "ファイルはバックアップから外す")
        XCTAssertEqual(try excluded(dir), true, "置き場の folder もバックアップから外す")

        // 書き直しても（.atomic は差し替へ）印は残る
        store.save("# yatate oboe v1\n")
        XCTAssertEqual(try excluded(url), true)
    }
}
