// 二行（ふたくだり）配列 — docs/ime/layout.md §2 の実装（楷）＋ VLA 層 A0。
// 右列＝第一の行（あかさたな）、左列＝第二の行（はまやらわ）。
// 段は「星の運筆」: 觸れると金の星が出て、線をなぞつて選ぶ。濁點・半濁點・小書きは「゛」の鍵。
// 鍵には「墨の気配」（次の一打の分布）が滲み、最有力の一手へ「筆脈」が走る
// （docs/ime/vla.md — コーパス bigram の決定的射影。訓練なし・端末内）。
//
// 書いてゐる文の情緒の色（`state.iro`）で、地・鍵・墨・筆脈・差し色を染める。色が立たない文では
// これまでどほりの紙と墨のまま。墨の濃淡（確率）は、色が付いても濃さの順を変へない。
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

/// 英数の面の並び（QWERTY）。數字は縱に組むので、算用數字の頁に在る。
private let eisuRows: [[String]] = [
    ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
    ["a", "s", "d", "f", "g", "h", "j", "k", "l", "-"],
    ["z", "x", "c", "v", "b", "n", "m", ",", ".", "?"],
]

// 記号の面の並びは核の表（core/src/yakumono.rs → Kigou.men）を描く。頁は 常用・約物・符號・漢數・算用・半角。
// 一頁目の約物のうち仮名の踊り字は打ちかけの読みへ積むので、「こ ゝ ろ」と打てば「心」へ変換できる
// （核の core/src/odoriji.rs・國語の規則表の「踊り字」）。

struct FutakudariView: View {
    @ObservedObject var state: KeyboardState
    @State private var frames: [KeyID: CGRect] = [:]
    /// 觸れてゐる間の一筆（金の星を描く）。
    @State private var fude: Hitofude? = nil
    @Environment(\.colorScheme) private var scheme

    /// 書いてゐる文の情緒の色で染める一揃ひ。色が立たなければ `nil`（紙と墨のまま）。
    private var zome: Someiro? { state.iro.zome(scheme) }
    /// 差し色 — 選んでゐる候補・確定の鍵。色が無ければこれまでどほりの青。
    private var sashi: Color { zome?.sashi ?? .accentColor }

    var body: some View {
        VStack(spacing: 4) {
            workingStrip
            candidateStrip  // 常に置く — 出たり消えたりすると鍵の高さが揺れて押し違へる
            Group {
                if let y = state.yurai {
                    // 候補を長押しした — 鍵の場所にその候補の由来を出す（高さは変へない）
                    yuraiPanel(y)
                } else {
                    switch state.men {
                    case .kana:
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
                    case .eisu:
                        gridPanel(eisuRows, shiftable: true)
                    case .kigou:
                        gridPanel(state.kigouRows, shiftable: false)
                    }
                }
            }
            .frame(maxHeight: .infinity)
            bottomRow
        }
        .padding(6)
        .background(zome?.ji ?? Sumi.paper(scheme).opacity(0.6))
        // 染まつた鍵の上では、鍵の字を系統の青でなく墨にする（青のままでは色に沈んで読みにくい）
        .tint(zome == nil ? nil : Color.primary)
        .overlay {
            if let fude {
                HoshiView(fude: fude, danInk: state.field.dan[fude.gyo] ?? [0, 0, 0, 0, 0])
            }
        }
        .coordinateSpace(name: "dai")
    }

    // 作業帯 — 確定前の文。核は候補を新字體で持つが、確定した時の正字を先に見せる。
    // 注目してゐる文節には下地を差す（どこを選び直してゐるかが見える）。
    private var workingStrip: some View {
        HStack(spacing: 6) {
            if state.isEmpty && state.canUndo {
                stripButton("取消", enabled: true, action: state.undoCommit)
            }
            // 文語 — カーソルの前の文を文語体へ書き直す（作文。端末の中だけで決まる）
            if state.isEmpty && state.men == .kana {
                stripButton("文語", enabled: state.canBungoka, action: state.bungokaBeforeCursor)
            }
            preeditText
                .font(.system(size: 16))
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            // 情緒の色の札 — 打ちかけが長ければ譲る（未確定を見る幅を先に取る）
            if state.preedit.count <= 12 {
                IroFuda(state.iro, mijikaku: true)
            }
            // 変換・確定は下の段の空白・改行が受け持つ（標準の鍵盤と同じ）。ここに同じ鍵を
            // 重ねると、未確定を見る幅が削られるだけになる。
        }
        .padding(.horizontal, 8)
        .frame(height: 30)
        .background(Sumi.slip(scheme, zome), in: RoundedRectangle(cornerRadius: 8))
    }

    private var preeditText: Text {
        if state.isEmpty {
            return Text("矢立 ─ 楷").foregroundColor(.secondary)
        }
        let chars = Array(toSeiji(state.preedit))
        let start = min(state.focusStart, chars.count)
        let end = min(start + state.focusLength, chars.count)
        guard state.converting, state.multiSegment, end > start else {
            return Text(toSeiji(state.preedit))
        }
        var mark = AttributedString(String(chars[start..<end]))
        mark.backgroundColor = sashi.opacity(0.28)
        mark.underlineStyle = .single
        return Text(String(chars[..<start])) + Text(mark) + Text(String(chars[end...]))
    }

    private func stripButton(_ label: String, enabled: Bool, action: @escaping () -> Void)
        -> some View
    {
        Button(action: action) {
            Text(label)
                .font(.system(size: 15, weight: .semibold))
                .padding(.horizontal, 12).padding(.vertical, 4)
                .background(sashi.opacity(enabled ? 0.15 : 0.05))
                .clipShape(RoundedRectangle(cornerRadius: 7))
        }
        .disabled(!enabled)
    }

    /// 候補の列。**核が並べた順**（費用の昇順）をそのまま描く。
    ///
    /// - 打つてゐる間: 変換を押さずとも候補が並び、押せばその形で確定する。
    /// - 変換中: 注目文節の候補。押せば選んで次の文節へ（最後の文節なら確定）。
    ///   文節が二つ以上なら、左に文節の鍵（◀▶ 注目を移す・縮伸 区切りを動かす）を置く。
    private var candidateStrip: some View {
        HStack(spacing: 4) {
            if state.converting {
                if state.multiSegment {
                    segmentKey("◀", action: state.focusPrev)
                    segmentKey("▶", action: state.focusNext)
                }
                segmentKey("縮", action: state.shrinkFocus)
                segmentKey("伸", action: state.growFocus)
                candidateList(
                    state.candidates, chosen: state.chosen, pick: state.pickCandidate,
                    detail: { state.showYurai(candidate: $0) })
            } else {
                candidateList(
                    state.suggestions, chosen: nil, pick: state.pickSuggestion,
                    detail: { state.showYurai(suggestion: $0) })
            }
        }
        .frame(height: 40)
    }

    /// 候補は**押せば選ぶ**、**長押しすればその候補の由来**（ふりがなと出典）を見せる。
    private func candidateList(
        _ words: [String], chosen: Int?, pick: @escaping (Int) -> Void,
        detail: @escaping (Int) -> Void
    ) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                tsuzuriKeys
                ForEach(Array(words.enumerated()), id: \.offset) { i, surface in
                    Text(toSeiji(surface))
                        .font(Kouki.font(size: 19))
                        .padding(.horizontal, 10).padding(.vertical, 5)
                        .frame(minWidth: 40, minHeight: 34)
                        .background(
                            i == chosen
                                ? (zome?.sashi ?? Color.accentColor.opacity(0.28))
                                : Sumi.key(scheme, zome),
                            in: RoundedRectangle(cornerRadius: 6))
                        .foregroundStyle(i == chosen ? (zome?.sashiMoji ?? .primary) : .primary)
                        .contentShape(Rectangle())
                        .onTapGesture { pick(i) }
                        .onLongPressGesture(minimumDuration: 0.45) { detail(i) }
                        .accessibilityAddTraits(.isButton)
                        .accessibilityHint("長押しでふりがなと出典")
                }
            }
            .padding(.horizontal, 4)
        }
    }

    /// 綴りの鍵 — 列の頭に、**普通の候補とは見た目を分けて**置く（点線の枠・「綴」の印）。
    ///
    /// - 元の綴りへ戻す鍵（↶ こんごう）: 綴りを差し替へた後だけ出る。
    /// - 綴りの代案（こむがう）: 押すと確定せずに読みを差し替へ、そのまま変換し直す。
    @ViewBuilder private var tsuzuriKeys: some View {
        if let back = state.revertLabel {
            tsuzuriKey("↶ " + back, mark: "戻", hint: "元の綴り \(back) へ戻す", action: state.revertDaian)
        }
        ForEach(Array(state.daian.enumerated()), id: \.offset) { i, spelling in
            tsuzuriKey(spelling, mark: "綴", hint: "綴りの代案。押すと讀みを差し替へて變換し直す") {
                state.pickDaian(i)
            }
        }
    }

    private func tsuzuriKey(
        _ label: String, mark: String, hint: String, action: @escaping () -> Void
    ) -> some View {
        HStack(alignment: .top, spacing: 2) {
            Text(mark)
                .font(.system(size: 10, weight: .semibold))
                .foregroundStyle(.secondary)
            Text(label).font(Kouki.font(size: 17))
        }
        .padding(.horizontal, 8).padding(.vertical, 5)
        .frame(minHeight: 34)
        .overlay(
            RoundedRectangle(cornerRadius: 6)
                .strokeBorder(style: StrokeStyle(lineWidth: 1, dash: [3, 2]))
                .foregroundStyle(.secondary)
        )
        .foregroundStyle(.primary)
        .contentShape(Rectangle())
        .onTapGesture(perform: action)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
        .accessibilityHint(hint)
    }

    /// 候補の由来 — 字ごとのふりがな（歴史的仮名遣ひ）と、拠つた辞書・規則。押せば閉ぢる。
    private func yuraiPanel(_ y: Yurai) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .bottom, spacing: 1) {
                ForEach(Array(y.rubi.enumerated()), id: \.offset) { _, r in
                    VStack(spacing: 0) {
                        Text(r.yomi.isEmpty ? " " : r.yomi)
                            .font(.system(size: 11))
                            .foregroundStyle(.secondary)
                        Text(toSeiji(r.moji)).font(Kouki.font(size: 24))
                    }
                }
                Spacer()
                // 覚え — 長押しした語を覚えから外す／覚えを全部消す（二度押しで）
                if state.yuraiLearned {
                    yuraiButton("この語を忘れる", action: state.forgetYuraiCandidate)
                }
                if state.oboeCount > 0 {
                    yuraiButton(
                        state.clearArmed ? "もう一度で全部消す" : "覺えを消す（\(state.oboeCount)）",
                        action: state.clearOboe)
                }
                Button(action: state.closeYurai) {
                    Text("閉ぢる")
                        .font(.system(size: 15, weight: .semibold))
                        .padding(.horizontal, 12).padding(.vertical, 4)
                        .background(sashi.opacity(0.15))
                        .clipShape(RoundedRectangle(cornerRadius: 7))
                }
            }
            ScrollView(.vertical, showsIndicators: true) {
                VStack(alignment: .leading, spacing: 6) {
                    ForEach(Array(y.shutten.enumerated()), id: \.offset) { _, s in
                        VStack(alignment: .leading, spacing: 1) {
                            Text(toSeiji(s.mei)).font(.system(size: 12, weight: .semibold))
                            Text(toSeiji(s.naiyou)).font(.system(size: 13))
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                    if y.shutten.isEmpty {
                        Text("辭書にも規則にも當たらない形（假名のまま・打ち手の綴りのまま）")
                            .font(.system(size: 13)).foregroundStyle(.secondary)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .padding(10)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(Sumi.slip(scheme, zome), in: RoundedRectangle(cornerRadius: 8))
    }

    private func yuraiButton(_ label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(label)
                .font(.system(size: 13))
                .padding(.horizontal, 8).padding(.vertical, 4)
                .background(Sumi.key(scheme, zome))
                .clipShape(RoundedRectangle(cornerRadius: 7))
        }
    }

    private func segmentKey(_ label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(label)
                .font(.system(size: 15))
                .frame(width: 32, height: 32)
                .background(Sumi.fringe(scheme, zome), in: RoundedRectangle(cornerRadius: 6))
                .foregroundStyle(.primary)
        }
    }

    private func gyoColumn(_ line: [Gyo]) -> some View {
        VStack(spacing: 5) {
            ForEach(line, id: \.name) { gyo in
                KanaKeyView(
                    gyo: gyo,
                    ink: state.field.ink[.gyo(gyo.name)] ?? 0,
                    scheme: scheme,
                    zome: zome,
                    fude: $fude
                ) { state.tap($0, from: .gyo(gyo.name)) }
                .trackFrame(.gyo(gyo.name))
            }
        }
    }

    private var functionColumn: some View {
        VStack(spacing: 5) {
            RepeatKey(label: "⌫", scheme: scheme, zome: zome) { state.delete() }
            functionKey("゛", id: nil) { state.nigori() }
                .accessibilityLabel("濁點・半濁點・小書き")
            functionKey("ん", id: .moji("ん")) { state.tap("ん", from: .moji("ん")) }
            functionKey("ー", id: .moji("ー")) { state.tap("ー", from: .moji("ー")) }
            functionKey("、", id: .moji("、")) { state.tap("、", from: .moji("、")) }
            functionKey("。", id: .moji("。")) { state.tap("。", from: .moji("。")) }
        }
        .frame(width: 64)
    }

    // 英数・記号の面 — 三段の字と、下に一段の札。鍵盤の高さは變へない。
    // 記号は一番目を右端に置き、右から左へ竝べる。頁は巡らせず、札の一押しでどの頁も開く。英数は QWERTY のまま左から。
    private func gridPanel(_ rows: [[String]], shiftable: Bool) -> some View {
        VStack(spacing: 5) {
            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                HStack(spacing: 4) {
                    ForEach(shiftable ? row : row.reversed(), id: \.self) { ch in
                        functionKey(shiftable && state.shift ? ch.uppercased() : ch, id: nil) {
                            state.typeChar(ch)
                        }
                    }
                }
            }
            HStack(spacing: 4) {
                if shiftable {
                    functionKey(state.shift ? "⇪" : "⇧", id: nil) { state.shift.toggle() }
                    functionKey("記號", id: nil) { state.switchMen(to: .kigou) }
                    functionKey("數字", id: nil) { state.openSuuji() }
                    gridErase
                } else {
                    gridErase
                    functionKey("英數", id: nil) { state.switchMen(to: .eisu) }
                    ForEach(Array(state.kigouNames.enumerated().reversed()), id: \.offset) { i, na in
                        functionKey(na, id: nil) { state.kigouPage = i }
                            .overlay {
                                if i == state.kigouPage {
                                    RoundedRectangle(cornerRadius: 8).strokeBorder(sashi, lineWidth: 2)
                                }
                            }
                            .accessibilityAddTraits(i == state.kigouPage ? .isSelected : [])
                    }
                }
            }
        }
    }

    private var gridErase: some View {
        RepeatKey(label: "⌫", scheme: scheme, zome: zome) { state.delete() }
    }

    // 下の段 — 地球儀（要る時だけ）・面の切り替へ・空白・改行。
    // どの機種でも空白と改行は必ず在る（以前は地球儀が要る機種で空白が消え、改行はどの機種にも無かつた）。
    private var bottomRow: some View {
        HStack(spacing: 5) {
            if state.needsGlobe {
                functionKey("🌐", id: nil) { state.onGlobe() }
                    .frame(width: 52)
            }
            functionKey(state.men.next.label, id: nil) { state.switchMen() }
                .frame(width: 64)
            functionKey(state.isEmpty ? "空白" : (state.converting ? "次候補" : "變換"), id: nil) {
                state.space()
            }
            Button(action: state.returnKey) {
                FudaText(label: state.isEmpty ? state.returnName : "確定")
                    .fontWeight(.semibold)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(
                        zome?.sashi ?? Color.accentColor.opacity(0.22),
                        in: RoundedRectangle(cornerRadius: 8)
                    )
                    .foregroundStyle(zome?.sashiMoji ?? .primary)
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
            FudaText(label: label)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Sumi.fringe(scheme, zome), in: RoundedRectangle(cornerRadius: 8))
                .overlay(
                    RoundedRectangle(cornerRadius: 8)
                        .fill(Sumi.ink(scheme, ink, zome))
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
                Sumi.hitsumyaku(scheme, zome),
                style: StrokeStyle(lineWidth: zome == nil ? 2 : 3, lineCap: .round)
            )
            .allowsHitTesting(false)
        }
    }
}

// 押へ続けると繰り返す鍵（⌫）。一打で一つ、押へて 0.4 秒で繰り返しが始まる。
private struct RepeatKey: View {
    let label: String
    let scheme: ColorScheme
    let zome: Someiro?
    let action: () -> Void

    @State private var timer: Timer? = nil
    @State private var pressed = false

    var body: some View {
        FudaText(label: label)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(
                pressed ? (zome?.sashi ?? .accentColor).opacity(0.3) : Sumi.fringe(scheme, zome),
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

// 行の鍵 — 觸れると金の星が出て、線をなぞつて段を選ぶ（core/src/hoshi.rs）。觸れて離せば あ段。
// 星は鍵の中でなく、鍵盤全體の一番上に描く（鍵の中に描くと、後に竝ぶ鍵の下に隱れる）。
struct KanaKeyView: View {
    let gyo: Gyo
    let ink: Double
    let scheme: ColorScheme
    let zome: Someiro?
    @Binding var fude: Hitofude?
    let onCommit: (String) -> Void

    /// 此の鍵が受けてゐる一筆。星を描く爲の `fude` とは別に持つ（二本目の指が別の鍵に觸れても混ざらない）。
    @State private var mine: Hitofude? = nil
    /// 指が觸れてゐるか。端末に指を取り上げられた時も、必ず降りる。
    @GestureState private var fureteiru = false

    var body: some View {
        Text(gyo.name)
            .font(.system(size: 22))
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Sumi.key(scheme, zome), in: RoundedRectangle(cornerRadius: 8))
            .overlay(
                RoundedRectangle(cornerRadius: 8)
                    .fill(Sumi.ink(scheme, ink, zome))
            )  // 墨の気配（暗所は白抜き）
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0, coordinateSpace: .named("dai"))
                    .updating($fureteiru) { _, s, _ in s = true }
                    .onChanged { v in
                        mine = susunda(v)
                        fude = mine
                    }
                    .onEnded { v in
                        let owari = susunda(v)
                        mine = nil
                        if fude?.gyo == gyo.name { fude = nil }
                        if let kana = gyo.kana(dan: owari.hoshi.dan) { onCommit(kana) }
                    }
            )
            .onChange(of: fureteiru) { on in
                if !on && fude?.gyo == gyo.name { fude = nil }
            }
            .accessibilityLabel("\(gyo.name)行")
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { onCommit(gyo.name) }
    }

    /// 觸れ始めが違へば新しい一筆（前の指が取り上げられて、終はりが來なかつた時）。
    private func susunda(_ v: DragGesture.Value) -> Hitofude {
        var f = mine.flatMap { $0.ato[0] == v.startLocation ? $0 : nil }
            ?? Hitofude(gyo: gyo, at: v.startLocation)
        f.susumu(v.location)
        return f
    }
}

// 鍵の札 — 縱書きの向きで見せる（打つ字は元のまま）。「ー」「、」「。」と括弧は縱の字形、
// 二字より長い名は上から下へ積み、消す鍵の矢は前の字の在る上を向く。
private struct FudaText: View {
    let label: String

    var body: some View {
        if label == "⌫" {
            Text(label).font(.system(size: 16)).rotationEffect(.degrees(90))
        } else if label.count > 1 && label.allSatisfy({ $0 > "\u{3000}" }) {
            VStack(spacing: 0) {
                ForEach(Array(label.enumerated()), id: \.offset) { _, c in
                    Text(String(c)).font(.system(size: label.count > 2 ? 12 : 15)).fixedSize()
                        .frame(height: label.count > 2 ? 12.5 : 16)
                }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(label)
        } else {
            hitoji
        }
    }

    @ViewBuilder private var hitoji: some View {
        if label == "゛" {
            // 濁點は字の右肩の形なので、札では眞中へ寄せる
            Text(label).font(.system(size: 26)).offset(x: 7, y: 6)
        } else if let g = Tategaki.fuda(label) {
            Text(g.text).font(.system(size: 18))
                .rotationEffect(.degrees(g.placement == .rotated ? 90 : 0))
        } else {
            Text(label).font(.system(size: 16))
        }
    }
}
