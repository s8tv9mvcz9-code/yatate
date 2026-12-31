// 語の續き方の表 — 束の中の檔を、核へ一度だけ渡す。
//
// 表は CC BY-SA 4.0 で、實行ファイルへは焼かない（core/data/ima/README.md）。無くても、核に焼いた
// 青空文庫だけの表で變換は動く。檔は寫し取らずに記憶へ寫像して讀むので、鍵盤の記憶の枠を殆ど使はない。

import Foundation
import YatateFFI

enum Hyou {
    private final class Shirushi {}

    /// 表の入つた束。`Bundle.module` は見つからないと其の場で落ちるので使はない（表が無くても鍵盤は動かねばならない）。
    private static let taba: URL? = {
        let na = "YatateCore_YatateCore.bundle"
        let koko = Bundle(for: Shirushi.self)
        let basho = [Bundle.main.resourceURL, koko.resourceURL, Bundle.main.bundleURL,
                     koko.bundleURL.deletingLastPathComponent()] // 最後は `swift test` の時
        return basho.compactMap { $0?.appendingPathComponent(na) }
            .first { FileManager.default.fileExists(atPath: $0.path) }
    }()

    private static func dono(_ na: String, _ ko: String) -> URL? {
        taba.flatMap(Bundle.init(url:))?.url(forResource: na, withExtension: ko, subdirectory: "Hyou")
    }

    /// 渡した表。核が番地を持ち續けるので、放さない。
    private static let hyou: NSData? = dono("mitsugumi_ima", "bin")
        .flatMap { try? NSData(contentsOf: $0, options: .alwaysMapped) }

    /// 表の出典と許諾（束の中で表の隣に置く）。
    static var shoudaku: String? {
        dono("LICENSE", "md").flatMap { try? String(contentsOf: $0, encoding: .utf8) }
    }

    /// 核が表を受け取つたか。最初に觸れた時に、一度だけ渡す。
    static let ireta: Bool = {
        guard let hyou, hyou.length > 0 else { return false }
        return yatate_hyou_uketoru(hyou.bytes.assumingMemoryBound(to: UInt8.self), hyou.length) != 0
    }()
}
