import XCTest
@testable import YatateCore

/// 束の中の語の表が核に渡るか。渡らなくても變換は動くので、黙つて舊い表へ落ちてゐないかを此處で見る。
final class HyouTests: XCTestCase {
    func test_束の表が核に渡る() {
        XCTAssertTrue(Hyou.ireta, "mitsugumi_ima.bin が束に無いか、形が違ふ（scripts/build-apple-ffi.sh を回したか）")
    }

    func test_表の許諾が隣に在る() {
        XCTAssertTrue(Hyou.shoudaku?.contains("CC BY-SA 4.0") ?? false, "表の出典と許諾が束に無い")
    }
}
