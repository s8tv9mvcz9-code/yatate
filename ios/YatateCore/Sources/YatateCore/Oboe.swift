// 覚えの置き場 — 打ち手が選び直した変換（読みと選んだ字だけ）を端末の中に仕舞ふ。
//
// 何を覚えるか・どう並べ替へるかは核（core/src/oboe.rs）が決める。ここは仕舞ふだけ。
// キーボード拡張はフルアクセス無しでも**自分の入れ物**（コンテナ）には書ける
// （Apple の手引き「No access to file system apart from keyboard's own container」）。
// 親アプリとは共有できないので、消す手段は鍵盤の中に置く（由来の欄の「忘れる」「全部消す」）。
// 外へは送らない。iCloud にも載せない（`isExcludedFromBackup`）。

import Foundation

/// 覚えを仕舞ふ口。試験では手元の記憶に差し替へる。
public protocol OboeStore: AnyObject {
    func load() -> String
    func save(_ tsv: String)
}

/// 拡張の自前の入れ物（Application Support）に一つのファイルとして仕舞ふ。
public final class FileOboeStore: OboeStore {
    private let url: URL?

    public init(fileName: String = "oboe.tsv") {
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)
            .first?.appendingPathComponent("Yatate", isDirectory: true)
        url = dir?.appendingPathComponent(fileName)
    }

    public func load() -> String {
        guard let url, let data = try? Data(contentsOf: url) else { return "" }
        return String(decoding: data, as: UTF8.self)
    }

    /// 書けなければ黙つて諦める（覚えが残らないだけで、打鍵は止めない）。
    public func save(_ tsv: String) {
        guard var url else { return }
        let dir = url.deletingLastPathComponent()
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        guard (try? Data(tsv.utf8).write(to: url, options: .atomic)) != nil
        else { return }
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? url.setResourceValues(values)
    }
}

/// 手元の記憶だけの置き場（試験・保存しない場合）。
public final class MemoryOboeStore: OboeStore {
    public private(set) var saved: String
    public private(set) var saves = 0

    public init(_ initial: String = "") { saved = initial }

    public func load() -> String { saved }
    public func save(_ tsv: String) {
        saved = tsv
        saves += 1
    }
}
