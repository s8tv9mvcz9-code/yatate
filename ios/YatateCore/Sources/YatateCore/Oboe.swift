// 覚えの置き場 — 打ち手が選び直した変換（読みと選んだ字だけ）を端末の中に仕舞ふ。
//
// 何を覚えるか・どう並べ替へるかは核（core/src/oboe.rs）が決める。ここは仕舞ふだけ。
// キーボード拡張はフルアクセス無しでも**自分の入れ物**（コンテナ）には書ける
// （Apple の手引き「No access to file system apart from keyboard's own container」）。
// 親アプリとは共有できないので、消す手段は鍵盤の中に置く（由来の欄の「忘れる」「全部消す」）。
//
// **端末の外へは出さない。** ファイルにも置き場の folder にも「バックアップから外す」印
// （`isExcludedFromBackup`）を付ける。iOS では iCloud・パソコンへのバックアップから、
// macOS では Time Machine から外れる。機種を替へると覚えは引き継がれない（承知の上）。

import Foundation

/// 覚えを仕舞ふ口。試験では手元の記憶に差し替へる。
public protocol OboeStore: AnyObject {
    func load() -> String
    func save(_ tsv: String)
}

/// 自前の入れ物（Application Support/Yatate）に一つのファイルとして仕舞ふ。
public final class FileOboeStore: OboeStore {
    public let url: URL?

    /// 既定は Application Support/Yatate/oboe.tsv（拡張なら拡張の、入力方式ならその自前の領域）。
    public convenience init(fileName: String = "oboe.tsv") {
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)
            .first?.appendingPathComponent("Yatate", isDirectory: true)
        self.init(directory: dir, fileName: fileName)
    }

    /// 置き場の folder を決めて（試験用）。
    public init(directory: URL?, fileName: String = "oboe.tsv") {
        url = directory?.appendingPathComponent(fileName)
    }

    public func load() -> String {
        guard let url, let data = try? Data(contentsOf: url) else { return "" }
        return String(decoding: data, as: UTF8.self)
    }

    /// 書けなければ黙つて諦める（覚えが残らないだけで、打鍵は止めない）。
    public func save(_ tsv: String) {
        guard let url else { return }
        var dir = url.deletingLastPathComponent()
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        Self.excludeFromBackup(&dir)
        guard (try? Data(tsv.utf8).write(to: url, options: .atomic)) != nil else { return }
        // 書くたびに付け直す（.atomic は差し替へなので、前の印は新しいファイルに残らない）
        var file = url
        Self.excludeFromBackup(&file)
    }

    private static func excludeFromBackup(_ url: inout URL) {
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
