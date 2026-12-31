// 矢立の入口 — 有効化の案内と、鍵盤の作法の説明。
// このアプリは IME の器であり、ここには通信するものが一つも無い。

import SwiftUI
import YatateCore

struct YatateGuideView: View {
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 22) {
                    header
                    section("使ひ始める", [
                        ("1", "設定 → 一般 → キーボード → キーボード"),
                        ("2", "「新しいキーボードを追加」→ **矢立**"),
                        ("3", "文字を書く場所で、地球儀キーから矢立へ切り替へる"),
                    ])
                    fullAccessNote
                    section("鍵盤の作法", [
                        ("行", "行キーは縱書き二行に竝ぶ。右列があ・か・さ・た・な、左列がは・ま・や・ら・わ。"),
                        ("段", "觸れると金の星が出る。離せば「あ」の段。上へ一畫で「い」、折り返して「え」。左へ一畫で「う」、折り返して「お」。"),
                        ("濁", "字の後に「゛」を押す。押す度に は→ば→ぱ、つ→づ→っ、や→ゃ と替はる。"),
                        ("舊", "確定すると新字體は自動で舊字體になる（國・學・氣）。"),
                        ("文", "作業帶の「文語」で、矢立で書いた今の段落を文語體へ書き直す（天氣です→天氣なり）。直後なら「取消」で戻る。"),
                    ])
                    kehaiNote
                    iroNote
                    shuttenNote
                    Spacer(minLength: 8)
                }
                .padding(20)
            }
            .navigationTitle("矢立")
        }
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("文語のための鍵盤")
                .font(.title2).bold()
            Text("歷史的假名遣ひをそのまま打ち、舊字體で書くための入力法です。"
                 + "ゐ・ゑ が一動作で出ます。")
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
    }

    private func section(_ title: String, _ rows: [(String, String)]) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).font(.headline)
            ForEach(rows, id: \.0) { key, body in
                HStack(alignment: .top, spacing: 12) {
                    Text(key)
                        .font(.system(size: 15, weight: .semibold))
                        .frame(width: 26, height: 26)
                        .background(Sumi.fringe(scheme), in: RoundedRectangle(cornerRadius: 6))
                    Text(.init(body))
                        .font(.callout)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }

    private var fullAccessNote: some View {
        VStack(alignment: .leading, spacing: 6) {
            Label("フルアクセスは不要です", systemImage: "lock.shield")
                .font(.headline)
            Text("矢立は許可しなくても全ての機能が働きます。打鍵を記錄せず、通信もしません。"
                 + "「取消」「文語」を押した時だけ、矢立が書いた文がカーソルの直前に"
                 + "そのまま在るかを確かめます。")
                .font(.footnote)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Sumi.slip(scheme), in: RoundedRectangle(cornerRadius: 10))
    }

    private var kehaiNote: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("墨の氣配").font(.headline)
            Text("鍵の濃淡は「次に來やすい文字」を示します。正かなの讀みの竝びから、"
                 + "端末の中だけで求めてゐます。最有力の一手へは"
                 + "筆脈（淡い一畫）が走ります。")
                .font(.footnote)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
            Text("「文机」では、畫面全體を五十音の紙面として一筆で書けます。")
                .font(.footnote)
                .foregroundStyle(.secondary)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Sumi.slip(scheme), in: RoundedRectangle(cornerRadius: 10))
    }

    /// 語の續き方の表の出典と許諾（CC BY-SA 4.0 の表示）。
    private var shuttenNote: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("出典").font(.headline)
            Text("前後の語から同音の語を選ぶ表は、青空文庫の作品と、[日本語版ウィキペディア](https://ja.wikipedia.org/)の"
                 + "執筆者による本文（2026年12月1日）から語の續き方を數へ、混ぜて刈つた物です。此の表は"
                 + "[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/deed.ja)で配ります。"
                 + "辭書などの出典は[矢立の倉](https://github.com/s8tv9mvcz9-code/yatate/blob/main/NOTICE.md)に在ります。")
                .font(.footnote)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Sumi.slip(scheme), in: RoundedRectangle(cornerRadius: 10))
    }

    /// 情緒の色 — 見本の文を実際に量つて、その色で染めて見せる（色を書き写さない）。
    private var iroNote: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("情緒の色").font(.headline)
            Text("矢立で書いた文に情緒の語があると、鍵盤と文机がその色に染まります。"
                 + "色は日本の傳統色で、端末の中だけで決めます。情緒の語が無い文では無地のままです。")
                .font(.footnote)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
            ForEach(["春風に櫻の花びら散る", "悲しき淚の秋雨", "夕燒に燃ゆる空"], id: \.self) { bun in
                let iro = Iro.hakaru(kakareta: bun)
                HStack {
                    Text(bun).font(.callout)
                    Spacer()
                    IroFuda(iro)
                }
                .padding(.horizontal, 10).padding(.vertical, 7)
                .background(
                    iro.zome(scheme)?.ji ?? Sumi.key(scheme),
                    in: RoundedRectangle(cornerRadius: 8))
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Sumi.slip(scheme), in: RoundedRectangle(cornerRadius: 10))
    }
}

#Preview {
    YatateGuideView()
}
