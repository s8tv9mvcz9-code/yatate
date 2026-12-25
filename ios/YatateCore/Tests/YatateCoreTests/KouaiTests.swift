// 校合（T2・サーバ校合）の差し込み口 — 型が bungo-rag の /convert と噛み合ふこと、
// 判断が「切・フルアクセス無し・相手無し」のどれでも問ひ合はせないこと、
// 遠くの候補が並べ替へずに末尾へ足されること、を縛る。通信はしない。

import XCTest

@testable import YatateCore

final class KouaiTests: XCTestCase {

    /// bungo-rag app/convert.py の to_payload の形（知らない鍵は読み飛ばす）。
    private let payload = """
        {"text": "京は良き天氣なり", "accepted": true, "attempts": 1, "warnings": [],
         "error": null, "palette": null,
         "segments": [
           {"yomi": "けふは", "chosen": 0, "candidates": [
              {"surface": "京は", "note": "", "score": 0.7, "mood": 0.0, "in_corpus": true,
               "color": "#F8FBF8", "color_name": ""},
              {"surface": "今日は", "note": "", "score": 0.5, "mood": 0.0, "in_corpus": false,
               "color": "#F8FBF8", "color_name": ""}]},
           {"yomi": "よき", "chosen": 0, "candidates": [{"surface": "良き"}]},
           {"yomi": "てんきなり", "chosen": 0, "candidates": [{"surface": "天氣なり"}]}
         ]}
        """

    func testResponseDecodesFromConvertPayload() throws {
        let r = try JSONDecoder().decode(KouaiResponse.self, from: Data(payload.utf8))
        XCTAssertTrue(r.accepted)
        XCTAssertEqual(r.offered.map(\.yomi), ["けふは", "よき", "てんきなり"])
        XCTAssertEqual(r.offered[0].surfaces, ["京は", "今日は"])
    }

    func testRejectedResponseOffersNothing() throws {
        let rejected = payload.replacingOccurrences(of: "\"accepted\": true", with: "\"accepted\": false")
        let r = try JSONDecoder().decode(KouaiResponse.self, from: Data(rejected.utf8))
        XCTAssertTrue(r.offered.isEmpty, "読みの被覆を通らなかつた答へは足さない")
    }

    func testRequestUsesServerFieldNames() throws {
        let req = KouaiRequest(text: "けふは", segmentation: ["けふは"])
        let json = try XCTUnwrap(
            JSONSerialization.jsonObject(with: JSONEncoder().encode(req)) as? [String: Any])
        XCTAssertEqual(json["text"] as? String, "けふは")
        XCTAssertEqual(json["top_k"] as? Int, 4, "サーバは top_k（スネークケース）で受ける")
        XCTAssertEqual(json["segmentation"] as? [String], ["けふは"])
        XCTAssertEqual(json["synesthesia"] as? Bool, false)
        XCTAssertEqual(json["okurigana"] as? String, "full")
    }

    func testGateAsksOnlyWhenEverythingAllows() {
        func ask(_ e: Bool, _ f: Bool, _ p: Bool, _ y: String = "けふは") -> Bool {
            KouaiGate.shouldAsk(yomi: y, enabled: e, hasFullAccess: f, hasProvider: p)
        }
        XCTAssertTrue(ask(true, true, true))
        XCTAssertFalse(ask(false, true, true), "設定が切")
        XCTAssertFalse(ask(true, false, true), "フルアクセスが無い（審査 4.4.1）")
        XCTAssertFalse(ask(true, true, false), "遠くの変換器が組み込まれてゐない（既定）")
        XCTAssertFalse(ask(true, true, true, ""))
        XCTAssertFalse(
            ask(true, true, true, String(repeating: "あ", count: KouaiGate.maxKanaChars + 1)),
            "サーバの上限を超える入力は送らない")
    }

    func testSettingsDefaultToOff() throws {
        XCTAssertFalse(KouaiSettings().enabled)
        let suite = "KouaiTests.\(UUID().uuidString)"
        let d = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { d.removePersistentDomain(forName: suite) }
        XCTAssertFalse(KouaiSettings(defaults: d).enabled, "何も書いてなければ切")
        KouaiSettings(enabled: true, baseURL: URL(string: "https://example.invalid")).save(to: d)
        XCTAssertEqual(KouaiSettings(defaults: d).enabled, true)
        XCTAssertEqual(KouaiSettings(defaults: d).baseURL?.host, "example.invalid")
    }

    /// 遠くの候補は末尾へ足すだけ。選択・並び・注目は動かさない。
    func testOfferAppendsWithoutReordering() throws {
        let h = Henkan()
        h.insertKana("けふはよきてんきなり")
        h.convert()
        let before = h.candidates.map(\.surface)
        let chosen = h.chosen
        let preedit = h.preedit

        let r = try JSONDecoder().decode(KouaiResponse.self, from: Data(payload.utf8))
        XCTAssertEqual(h.offer(yomi: "けふは", segments: r.offered), 0, "古い読みへの答へは捨てる")
        let added = h.offer(yomi: "けふはよきてんきなり", segments: r.offered)
        XCTAssertGreaterThanOrEqual(added, 1)

        let after = h.candidates.map(\.surface)
        XCTAssertEqual(Array(after.prefix(before.count)), before, "前の並びを崩さない")
        XCTAssertEqual(after.last, "京は")
        XCTAssertEqual(h.chosen, chosen)
        XCTAssertEqual(h.preedit, preedit)
        XCTAssertEqual(after.filter { $0 == "今日は" }.count, 1, "既に有る語は足さない")
    }

    /// 普段の言葉が端末の中だけで変換される（azooKey 由来の辞書・通信なし）。読みは歴史的仮名遣ひで打つ
    /// （矢立の方針・2026-12-23。現代仮名遣ひの へんかん・きょう では漢字に届かない）。
    func testEverydayWordsConvertOffline() {
        for (yomi, want) in [("わたし", "私"), ("へんくわん", "変換"), ("けふはいいてんきです", "今日はいい天気です")] {
            let h = Henkan()
            h.insertKana(yomi)
            XCTAssertEqual(h.convert(), .update, yomi)
            XCTAssertEqual(h.preedit, want, yomi)
            XCTAssertGreaterThan(h.candidates.count, 1, "\(yomi): 候補の列が出る")
        }
    }
}
