// 二行（ふたくだり）配列 — docs/ime/layout.md §2 の実装（楷）＋ VLA 層 A0。
// 右列＝第一の行（あかさたな）、左列＝第二の行（はまやらわ）。
// 段は「書き下ろし」: 押へて下へ滑らせると梯子が降り、右肩への逸らしが濁点になる。
// 鍵には「墨の気配」（次の一打の分布）が滲み、最有力の一手へ「筆脈」が走る
// （docs/ime/vla.md — コーパス bigram の決定的射影。訓練なし・端末内）。
//
// ## 変換は核が持つ
//
// 硝子の鍵盤は原器の写像を経ないので、仮名を**直に**核へ積む（`insertKana`）。
// そこから先——文節分割・候補の並べ方・区切り修正・旧字確定——は
// macOS 殻・Windows 殻・web 殻と**同じ一つの核**（core/src/henkan.rs）である。
// 拡張はネットワークを使はない。辞書も変換も端末の中で完結する
// （文語の収穫辞書と、普段の言葉の辞書 — azooKey 由来・core/data/azookey/）。
//
// 遠くの変換器（T2・サーバ校合）への差し込み口だけは用意してある（`kouai`）。
// 既定では何も差さつてゐないので、問ひ合はせは起きない（YatateCore/Kouai.swift）。

import SwiftUI
import YatateCore

final class KeyboardState: ObservableObject {
    /// 仮名と変換を通した状態機械。**頭脳はここに無く、核に在る。**
    private let henkan = Henkan()

    @Published var preedit = ""
    @Published var converting = false
    @Published var candidates: [String] = []
    @Published var chosen = 0
    @Published var needsGlobe = false
    @Published var field: ActionField = Kehai.field(after: nil)
    @Published var lastKey: KeyID? = nil
    /// 入力欄が求める改行キーの名（「検索」「送信」など。既定は「改行」）。
    @Published var returnName = "改行"

    var onInsert: (String) -> Void = { _ in }
    var onDeleteBackward: () -> Void = {}
    var onGlobe: () -> Void = {}

    /// 遠くの変換器（T2）。**既定は無し**＝端末の中だけで変換する。
    var kouai: (any KouaiProvider)? = nil
    /// 打ち手が設定で校合を入れたか（既定は切）。
    var kouaiSettings = KouaiSettings()
    /// フルアクセスが許されてゐるか（拡張の `hasFullAccess`）。許されなければ問ひ合はせない。
    var hasFullAccess: () -> Bool = { false }
    private var kouaiTask: Task<Void, Never>?

    var isEmpty: Bool { preedit.isEmpty }

    func tap(_ kana: String, from key: KeyID) {
        lastKey = key
        apply(henkan.insertKana(kana))
    }

    /// 改行キー — 未確定があれば**確定**、無ければ入力欄へ改行を送る
    /// （検索欄・送信欄では、改行がその欄の動作＝検索・送信になる）。
    func returnKey() {
        if henkan.isComposing {
            commit()
        } else {
            onInsert("\n")
        }
    }

    /// 空白キー — 未確定があれば**変換**（変換中なら次の候補へ）、無ければ全角の空白を
    /// そのまま入力欄へ送る。空白を未確定へ積むと、確定するまで欄に出ないため。
    func space() {
        if henkan.isComposing {
            convert()
        } else {
            onInsert("　")
        }
    }

    func delete() {
        guard henkan.isComposing else {
            onDeleteBackward()
            return
        }
        apply(henkan.backspace())
    }

    /// 変換 — 未変換なら文節へ分け、変換中なら次の候補へ（macOS・Windows の Space）。
    func convert() {
        let wasConverting = henkan.phase == .henkan
        apply(henkan.convert())
        if !wasConverting && henkan.phase == .henkan { askKouai() }
    }

    /// 遠くの変換器へ問ひ合はせる（許されてゐれば）。答へは候補の末尾へ足すだけで、
    /// 打ち手を待たせない——端末の候補はもう出てゐる。失敗は黙つて捨てる。
    private func askKouai() {
        let yomi = henkan.yomi
        guard
            KouaiGate.shouldAsk(
                yomi: yomi, enabled: kouaiSettings.enabled,
                hasFullAccess: hasFullAccess(), hasProvider: kouai != nil),
            let kouai
        else { return }
        let request = KouaiRequest(text: yomi, segmentation: henkan.segments.map(\.yomi))
        kouaiTask?.cancel()
        kouaiTask = Task { [weak self] in
            guard let response = try? await kouai.convert(request), !Task.isCancelled else {
                return
            }
            await MainActor.run {
                guard let self else { return }
                // 読みが変はつてゐれば核が捨てる（Henkan.offer）
                if self.henkan.offer(yomi: yomi, segments: response.offered) > 0 {
                    self.redraw()
                }
            }
        }
    }

    /// 候補を番号で選ぶ（硝子には候補を指で突く道がある）。
    func choose(_ index: Int) {
        apply(henkan.choose(index))
    }

    func commit() {
        guard henkan.isComposing else { return }
        lastKey = nil
        apply(henkan.commit())
    }

    /// 核が返した指示のとほりに描く。**判断はここでしない。**
    private func apply(_ act: Act) {
        if let text = act.committed, !text.isEmpty { onInsert(text) }
        redraw()
    }

    private func redraw() {
        preedit = henkan.preedit
        converting = henkan.phase == .henkan
        candidates = henkan.candidates.map(\.surface)
        chosen = henkan.chosen
        field = henkan.field
    }
}

// 鍵の位置を集める（筆脈の描画用）
private struct KeyFramePreference: PreferenceKey {
    static var defaultValue: [KeyID: CGRect] = [:]
    static func reduce(value: inout [KeyID: CGRect], nextValue: () -> [KeyID: CGRect]) {
        value.merge(nextValue()) { $1 }
    }
}

extension View {
    fileprivate func trackFrame(_ id: KeyID) -> some View {
        background(
            GeometryReader { g in
                Color.clear.preference(
                    key: KeyFramePreference.self,
                    value: [id: g.frame(in: .named("yatate"))])
            })
    }
}

struct FutakudariView: View {
    @ObservedObject var state: KeyboardState
    @State private var frames: [KeyID: CGRect] = [:]
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        VStack(spacing: 4) {
            workingStrip
            if state.converting && state.candidates.count > 1 {
                candidateStrip
            }
            ZStack {
                HStack(spacing: 5) {
                    functionColumn
                    gyoColumn(Gojuon.secondLine)  // 第二の行（は ま や ら わ）
                    gyoColumn(Gojuon.firstLine)  // 第一の行（あ か さ た な）— 画面右端
                }
                hitsumyaku  // 筆脈 — 最有力の一手への淡い一画
            }
            .coordinateSpace(name: "yatate")
            .onPreferenceChange(KeyFramePreference.self) { frames = $0 }
            bottomRow
        }
        .padding(6)
        .background(Sumi.paper(scheme).opacity(0.6))
    }

    // 作業帯 — 確定前の文。変換中は**新字体の表記**が出て、確定で旧字体になる。
    private var workingStrip: some View {
        HStack(spacing: 6) {
            Text(state.isEmpty ? "矢立 ─ 楷" : state.preedit)
                .font(.system(size: 18))
                .foregroundStyle(state.isEmpty ? .secondary : .primary)
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            stripButton("変換", enabled: !state.isEmpty, action: state.convert)
            stripButton("確定", enabled: !state.isEmpty, action: state.commit)
        }
        .padding(.horizontal, 8)
        .frame(height: 40)
        .background(Sumi.slip(scheme), in: RoundedRectangle(cornerRadius: 8))
    }

    private func stripButton(_ label: String, enabled: Bool, action: @escaping () -> Void)
        -> some View
    {
        Button(action: action) {
            Text(label)
                .font(.system(size: 15, weight: .semibold))
                .padding(.horizontal, 12).padding(.vertical, 7)
                .background(Color.accentColor.opacity(enabled ? 0.15 : 0.05))
                .clipShape(RoundedRectangle(cornerRadius: 7))
        }
        .disabled(!enabled)
    }

    /// 候補の並び。**核が並べた順**（費用の昇順）をそのまま描く。
    private var candidateStrip: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(Array(state.candidates.enumerated()), id: \.offset) { i, surface in
                    Button { state.choose(i) } label: {
                        Text(surface)
                            .font(.system(size: 18))
                            .padding(.horizontal, 10).padding(.vertical, 5)
                            .background(
                                i == state.chosen
                                    ? Color.accentColor.opacity(0.28) : Sumi.key(scheme),
                                in: RoundedRectangle(cornerRadius: 6))
                            .foregroundStyle(.primary)
                    }
                }
            }
            .padding(.horizontal, 4)
        }
        .frame(height: 36)
    }

    private func gyoColumn(_ line: [Gyo]) -> some View {
        VStack(spacing: 5) {
            ForEach(line, id: \.name) { gyo in
                KanaKeyView(
                    gyo: gyo,
                    ink: state.field.ink[.gyo(gyo.name)] ?? 0,
                    danInk: state.field.dan[gyo.name] ?? [0, 0, 0, 0, 0],
                    scheme: scheme
                ) { state.tap($0, from: .gyo(gyo.name)) }
                .trackFrame(.gyo(gyo.name))
            }
        }
    }

    private var functionColumn: some View {
        VStack(spacing: 5) {
            RepeatKey(label: "⌫", scheme: scheme) { state.delete() }
            functionKey("ん", id: .moji("ん")) { state.tap("ん", from: .moji("ん")) }
            functionKey("ー", id: .moji("ー")) { state.tap("ー", from: .moji("ー")) }
            functionKey("、", id: .moji("、")) { state.tap("、", from: .moji("、")) }
            functionKey("。", id: .moji("。")) { state.tap("。", from: .moji("。")) }
        }
        .frame(width: 64)
    }

    // 下の段 — 地球儀（要る時だけ）・空白・改行。どの機種でも空白と改行は必ず在る
    // （以前は地球儀が要る機種で空白が消え、改行はどの機種にも無かつた）。
    private var bottomRow: some View {
        HStack(spacing: 5) {
            if state.needsGlobe {
                functionKey("🌐", id: nil) { state.onGlobe() }
                    .frame(width: 64)
            }
            functionKey(state.isEmpty ? "空白" : (state.converting ? "次候補" : "変換"), id: nil) {
                state.space()
            }
            Button(action: state.returnKey) {
                Text(state.isEmpty ? state.returnName : "確定")
                    .font(.system(size: 16, weight: .semibold))
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(
                        Color.accentColor.opacity(0.22), in: RoundedRectangle(cornerRadius: 8)
                    )
                    .foregroundStyle(.primary)
            }
            .frame(width: 96)
        }
        .frame(height: 40)
    }

    private func functionKey(
        _ label: String, id: KeyID?,
        action: @escaping () -> Void
    ) -> some View {
        let ink = id.flatMap { state.field.ink[$0] } ?? 0
        return Button(action: action) {
            Text(label)
                .font(.system(size: 16))
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Sumi.fringe(scheme), in: RoundedRectangle(cornerRadius: 8))
                .overlay(
                    RoundedRectangle(cornerRadius: 8)
                        .fill(Sumi.ink(scheme, ink))
                )  // 墨の気配（暗所は白抜き）
                .foregroundStyle(.primary)
        }
        .modifier(TrackIfPresent(id: id))
    }

    // 筆脈 — 最後に触れた鍵から、最有力の次の鍵への気脈（vla.md §2）
    @ViewBuilder private var hitsumyaku: some View {
        if let from = state.lastKey, let to = state.field.peak, from != to,
            let f = frames[from], let t = frames[to]
        {
            Path { p in
                let a = CGPoint(x: f.midX, y: f.midY)
                let b = CGPoint(x: t.midX, y: t.midY)
                // わづかに撓ませる（直線は機械の線、筆脈は生きた線）
                let c = CGPoint(
                    x: (a.x + b.x) / 2 + (a.y - b.y) * 0.12,
                    y: (a.y + b.y) / 2 + (b.x - a.x) * 0.12)
                p.move(to: a)
                p.addQuadCurve(to: b, control: c)
            }
            .stroke(
                Sumi.hitsumyaku(scheme),
                style: StrokeStyle(lineWidth: 2, lineCap: .round)
            )
            .allowsHitTesting(false)
        }
    }
}

// 押へ続けると繰り返す鍵（⌫）。一打で一つ、押へて 0.4 秒で繰り返しが始まる。
private struct RepeatKey: View {
    let label: String
    let scheme: ColorScheme
    let action: () -> Void

    @State private var timer: Timer? = nil
    @State private var pressed = false

    var body: some View {
        Text(label)
            .font(.system(size: 16))
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(
                pressed ? Color.accentColor.opacity(0.22) : Sumi.fringe(scheme),
                in: RoundedRectangle(cornerRadius: 8)
            )
            .foregroundStyle(.primary)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { _ in
                        guard !pressed else { return }
                        pressed = true
                        action()
                        // 押へてゐる間も止まらぬやう、すべての実行モードで回す
                        let repeating = Timer(timeInterval: 0.08, repeats: true) { _ in action() }
                        repeating.fireDate = Date().addingTimeInterval(0.4)
                        RunLoop.main.add(repeating, forMode: .common)
                        timer = repeating
                    }
                    .onEnded { _ in
                        pressed = false
                        timer?.invalidate()
                        timer = nil
                    }
            )
            .onDisappear {
                timer?.invalidate()
                timer = nil
            }
    }
}

private struct TrackIfPresent: ViewModifier {
    let id: KeyID?
    func body(content: Content) -> some View {
        if let id { content.trackFrame(id) } else { content }
    }
}

// 行キー — 押下で梯子（五段の縦列）が現れ、下へ滑つて段を選ぶ。
// 右への逸らし＝濁点、左＝半濁・小書き。タップはあ段（楷の既定）。
// 鍵の墨（ink）は次の一打の気配、梯子の段にも段レベルの気配が差す。
struct KanaKeyView: View {
    let gyo: Gyo
    let ink: Double
    let danInk: [Double]
    let scheme: ColorScheme
    let onCommit: (String) -> Void

    @State private var translation: CGSize? = nil

    private let stepH: CGFloat = 34  // 梯子一段の高さ
    private let deflectW: CGFloat = 26  // 逸らしの閾値

    private var currentDan: Int {
        guard let t = translation else { return 0 }
        return min(4, max(0, Int(t.height / stepH)))
    }

    private var currentDeflect: Deflect {
        guard let t = translation else { return .none }
        if t.width > deflectW { return .daku }
        if t.width < -deflectW { return .ko }
        return .none
    }

    var body: some View {
        Text(gyo.name)
            .font(.system(size: 22))
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Sumi.key(scheme), in: RoundedRectangle(cornerRadius: 8))
            .overlay(
                RoundedRectangle(cornerRadius: 8)
                    .fill(Sumi.ink(scheme, ink))
            )  // 墨の気配（暗所は白抜き）
            .overlay(alignment: .topLeading) { ladder }
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { translation = $0.translation }
                    .onEnded { _ in
                        if let kana = gyo.kana(dan: currentDan, deflect: currentDeflect) {
                            onCommit(kana)
                        }
                        translation = nil
                    }
            )
    }

    // 梯子 — その行の五段（逸らし面に追随）。空きスロットは灰点で残す。
    // 段の下地にも気配が差す（か行を押えた瞬間、け の段が既に濃い — vla.md §2）。
    @ViewBuilder private var ladder: some View {
        if translation != nil {
            VStack(spacing: 2) {
                ForEach(0..<5, id: \.self) { dan in
                    Text(gyo.kana(dan: dan, deflect: currentDeflect) ?? "・")
                        .font(.system(size: 19))
                        .frame(width: 36, height: 30)
                        .background(
                            dan == currentDan
                                ? Color.accentColor.opacity(0.30)
                                : Sumi.ladderStep(scheme, ink: danInk[dan]),
                            in: RoundedRectangle(cornerRadius: 5))
                }
            }
            .padding(3)
            .background(.thinMaterial, in: RoundedRectangle(cornerRadius: 7))
            .shadow(radius: 3)
            .offset(x: -46, y: -4)
            .allowsHitTesting(false)
            .zIndex(10)
        }
    }
}
