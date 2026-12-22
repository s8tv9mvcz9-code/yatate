import CoreText
import SwiftUI

/// 康熙字典以來の活字の字形で字を出す書體（一點明體 I.Ming、IPA フォント使用許諾）。
///
/// ヒラギノは JIS の字形なので「漢」の旁の上が廿にならない。候補と由来の字はこの書體で出す。
/// 書體は `ios/scripts/fetch-font.sh` が鍵盤の資源（Fonts/）に置く。無ければシステムの書體に落ちる。
enum Kouki {
    static let postScriptName = "I.Ming-Regular"

    /// 鍵盤の中だけで使ふ（.process）。一度だけ登録する。
    static let available: Bool = {
        guard let url = Bundle.main.url(forResource: "I.Ming-8.10", withExtension: "ttf") else { return false }
        var error: Unmanaged<CFError>?
        let ok = CTFontManagerRegisterFontsForURL(url as CFURL, .process, &error)
        // 既に登録済みでも使へる
        return ok || CTFontCreateWithName(postScriptName as CFString, 12, nil) != nil
    }()

    static func font(size: CGFloat) -> Font {
        available ? .custom(postScriptName, fixedSize: size) : .system(size: size)
    }
}
