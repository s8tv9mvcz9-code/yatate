// 作文 — 現代の文を旧字旧仮名の文語体へ書き直す稽古場（bungo-rag の作文を端末の中へ）。
//
// bungo-rag の作文は LLM に書き直させるが、矢立は通信しないので、機械で決まる部分
// （文末・仮名遣ひ・語彙・旧字体）だけを核（core/src/sakubun.rs）で書き直す。
// 直した箇所は bungo-rag の【ポイント】のやうに一覧で見せ、直しきれなかつた口語は
// 検点（kenten）で指す。鍵盤では作業帯の「文語」が同じ書き直しを今の段落に掛ける。

import SwiftUI
import UIKit
import YatateCore

struct SakubunView: View {
    @Environment(\.colorScheme) private var scheme
    @State private var source = "今日はいい天気です。散歩に行きたいです。"
    @State private var result: Bungoka? = nil
    @State private var copied = false

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    Text("現代の文を書くと、文末・假名遣ひ・語彙・舊字體を文語へ直します。"
                         + "端末の中だけで決まる直しで、言ひ換へはしません。")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)

                    TextEditor(text: $source)
                        .font(.body)
                        .frame(minHeight: 120)
                        .padding(6)
                        .background(Sumi.slip(scheme), in: RoundedRectangle(cornerRadius: 10))

                    Button {
                        result = bungoka(source)
                        copied = false
                    } label: {
                        Label("文語にする", systemImage: "pencil.and.outline")
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.borderedProminent)

                    if let result {
                        output(result)
                    }
                }
                .padding(20)
            }
            .navigationTitle("作文")
        }
    }

    @ViewBuilder private func output(_ r: Bungoka) -> some View {
        let iro = Iro.hakaru(kakareta: r.text)
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("文語").font(.headline)
                IroFuda(iro)
                Spacer()
                Button(copied ? "寫した" : "寫す") {
                    UIPasteboard.general.string = r.text
                    copied = true
                }
                .disabled(r.text.isEmpty)
            }
            Text(r.text)
                .font(.title3)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(12)
                // 書き直した文の情緒の色で紙を染める（色が立たなければ無地）
                .background(
                    iro.zome(scheme)?.ji ?? Sumi.slip(scheme),
                    in: RoundedRectangle(cornerRadius: 10))
                .overlay(
                    RoundedRectangle(cornerRadius: 10)
                        .strokeBorder(iro.zome(scheme)?.sashi ?? .clear, lineWidth: 1.5))
        }

        VStack(alignment: .leading, spacing: 8) {
            Text("直した所").font(.headline)
            if r.kaki.isEmpty {
                Text("直す所はありませんでした。").font(.callout).foregroundStyle(.secondary)
            }
            ForEach(Array(r.kaki.enumerated()), id: \.offset) { _, k in
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text("\(k.from) → \(k.to)").font(.callout)
                    Text(k.count > 1 ? "\(k.note)（\(k.count)箇所）" : k.note)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
        }

        let left = kenten(r.text).filter { $0.rule != "R1" }
        if !left.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                Text("口語が殘つてゐる所").font(.headline)
                Text("語の見分けが要る形は、文語を壞さないやう機械では直しません。")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                ForEach(Array(left.enumerated()), id: \.offset) { _, k in
                    Text("「\(k.found)」 \(k.note)").font(.callout)
                }
            }
        }
    }
}

#Preview {
    SakubunView()
}
