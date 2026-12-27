// 金の星 — 行の鍵に觸れてゐる間だけ出る。觸れた所が星の右下の角（あ段）で、
// 一筆書きの線をなぞつた先の角が段になる。色は制帽（濃紺の地・緋の輪・金の星）で、
// 情緒の色にも明暗にも染まらない。寸法は web 版（web/kenban.js）と同じ。

import SwiftUI
import YatateCore

/// 一筆の途中。
struct Hitofude: Equatable {
    let gyo: String
    /// 五段の假名（空きは「・」）。
    let kana: [String]
    var ato: [CGPoint]
    var hoshi = Hoshi()

    init(gyo: Gyo, at: CGPoint) {
        self.gyo = gyo.name
        kana = (0..<5).map { gyo.kana(dan: $0) ?? "・" }
        ato = [at]
    }

    mutating func susumu(_ p: CGPoint) {
        guard p != ato.last else { return }
        hoshi.susumu(dx: p.x - ato[0].x, dy: p.y - ato[0].y)
        ato.append(p)
    }
}

struct HoshiView: View {
    let fude: Hitofude
    /// 各段の氣配。來やすい段ほど角の縁が太い。
    let danInk: [Double]

    private static let kon = Color(red: 0x14 / 255, green: 0x1b / 255, blue: 0x2d / 255)
    private static let hi = Color(red: 0xa3 / 255, green: 0x23 / 255, blue: 0x2c / 255)
    private static let kin = Color(red: 0xe3 / 255, green: 0xb3 / 255, blue: 0x41 / 255)
    private static let ato = Color(red: 0xff / 255, green: 0xf4 / 255, blue: 0xcf / 255)
    /// あ・い・う・え・お の角（右が 0 度、上が 90 度）。
    private static let kado: [Double] = [-54, 90, 162, 234, 18]
    /// 一筆書きの順（右下 → 上 → 左下 → 右 → 左）。
    private static let sen = [0, 1, 3, 4, 2]

    var body: some View {
        Canvas { c, size in
            // 低い鍵盤では、入り切る大きさに縮める
            let k = min(1, size.height / 170)
            let r = 52 * k
            func kaku(_ d: Double) -> CGSize {
                CGSize(width: r * cos(d * .pi / 180), height: -r * sin(d * .pi / 180))
            }
            let moto = kaku(Self.kado[0])
            let naka = CGPoint(x: fude.ato[0].x - moto.width, y: fude.ato[0].y - moto.height)
            // 端で切れる時は、星と跡を一緒に内へ寄せる（讀み取りは指の所のまま）
            func osameru(_ v: CGFloat, _ hi: CGFloat) -> CGFloat {
                min(max(v, r + 32 * k), max(r + 32 * k, hi - r - 32 * k))
            }
            let o = CGPoint(x: osameru(naka.x, size.width), y: osameru(naka.y, size.height))
            let ten = Self.kado.map { d -> CGPoint in
                let v = kaku(d)
                return CGPoint(x: o.x + v.width, y: o.y + v.height)
            }
            func maru(_ p: CGPoint, _ r: CGFloat) -> Path {
                Path(ellipseIn: CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2))
            }

            c.fill(maru(o, r + 30 * k), with: .color(Self.kon))
            c.stroke(maru(o, r + 24 * k), with: .color(Self.hi), lineWidth: 9 * k)
            var hoshi = Path()
            hoshi.addLines(Self.sen.map { ten[$0] })
            hoshi.closeSubpath()
            c.fill(hoshi, with: .color(Self.kin))
            c.stroke(hoshi, with: .color(Self.kin), style: StrokeStyle(lineWidth: 3, lineJoin: .round))
            var suji = Path()
            suji.addLines(fude.ato.map { CGPoint(x: $0.x + o.x - naka.x, y: $0.y + o.y - naka.y) })
            c.stroke(
                suji, with: .color(Self.ato),
                style: StrokeStyle(lineWidth: 6, lineCap: .round, lineJoin: .round))

            for (i, p) in ten.enumerated() {
                let on = i == fude.hoshi.dan
                let m = maru(p, (on ? 20 : 15) * k)
                c.fill(m, with: .color(on ? Self.hi : Self.kon))
                c.stroke(m, with: .color(Self.kin), lineWidth: on ? 3 : 1.5 + 2 * danInk[i])
                c.draw(
                    Text(fude.kana[i]).font(.system(size: (on ? 22 : 17) * k)).foregroundColor(.white),
                    at: p)
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
