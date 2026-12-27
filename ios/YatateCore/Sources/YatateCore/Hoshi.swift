// 星の運筆 — 五芒星を一筆でなぞつて段を選ぶ。讀み取りは核（core/src/hoshi.rs）がし、
// ここは状態の數を一つ持つて渡すだけである。

import YatateFFI

/// 鍵に觸れてから離すまでの一筆。
public struct Hoshi: Equatable, Sendable {
    private var joutai: Int32 = 0

    public init() {}

    /// いまの段（0 = あ … 4 = お）。
    public var dan: Int { Int(joutai & 7) }

    /// 指が、觸れた所から (dx, dy) へ動いた（pt、下と右が正）。通つた點を順に渡す。
    public mutating func susumu(dx: Double, dy: Double) {
        joutai = yatate_hoshi(joutai, Float(dx), Float(dy))
    }
}
