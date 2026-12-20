// 校合（きょうがふ）— 端末の外の変換器（T2・サーバ校合）への差し込み口。
//
// docs/ime/architecture.md §2 の三層のうち、T2 は**常に非同期の上乗せ**である:
//
// - 端末の中の変換（T0 核 ＋ T1 辞書）が先に候補を出し、打ち手はそのまま確定できる。
// - フルアクセスが許され、かつ打ち手が設定で入れたときだけ、遠くへ問ひ合はせる。
// - 答へは読みの一致する文節の**末尾へ足すだけ**（`Henkan.offer`）。並べ替へない。
// - 失敗（通信できない・429・時間切れ）は黙つて捨てる。端末の候補はもう出てゐる。
//
// 遠くの相手は bungo-rag の `POST /convert`（backend/main.py → app/rag.py: convert_kana →
// app/convert.py）。要求・応答の形はそこに合はせてある（docs/ime/protocol.md §1）。
//
// ## 通信の実装はまだ入れてゐない
//
// 矢立は「通信するコードを持たない」と約束してゐる（docs/privacy.md）。ここに在るのは
// 型と判断だけで、`URLSession` で実際に問ひ合はせる実装は `YATATE_KOUAI_NETWORK` を
// 立てて組んだときにしか入らない。立てて出荷するには、プライバシーポリシーと
// App Store の申告、`RequestsOpenAccess` を同時に改めること（docs/ime/kouai.md）。

import Foundation

/// 一文節ぶんの遠くの候補。
public struct KouaiSegment: Equatable, Sendable {
    /// この文節の読み。端末の文節の読みと一致したときだけ足される。
    public let yomi: String
    /// 候補の表記（サーバは旧字体で返す。端末は旧字へ揃へて重複を除く）。
    public let surfaces: [String]

    public init(yomi: String, surfaces: [String]) {
        self.yomi = yomi
        self.surfaces = surfaces
    }
}

/// `POST /convert` の要求（bungo-rag backend/main.py の `ConvertRequest`）。
public struct KouaiRequest: Encodable, Equatable, Sendable {
    /// 変換する仮名。1〜200 字（サーバの `MAX_KANA_CHARS`）。
    public let text: String
    /// 端末の文節の読み。送ると、サーバは区切りをこれに固定して答へる——
    /// 読みが揃ふので、答へを端末の文節へそのまま足せる。
    public let segmentation: [String]?
    /// 手本検索の件数（0 なら検索しない）。
    public var topK: Int
    /// 共感覚（情調→伝統色）。鍵盤は色を描かないので既定で切る。
    public var synesthesia: Bool
    /// 送り仮名の流儀。"full"（全部付ける）か "classic"（昔風に省く）。
    public var okurigana: String

    public init(
        text: String, segmentation: [String]?, topK: Int = 4,
        synesthesia: Bool = false, okurigana: String = "full"
    ) {
        self.text = text
        self.segmentation = segmentation
        self.topK = topK
        self.synesthesia = synesthesia
        self.okurigana = okurigana
    }

    enum CodingKeys: String, CodingKey {
        case text, segmentation, synesthesia, okurigana
        case topK = "top_k"
    }
}

/// `POST /convert` の応答（bungo-rag app/convert.py の `to_payload`）のうち、鍵盤が使ふ所だけ。
/// 知らない鍵（palette・note・color など）は読み飛ばす。
public struct KouaiResponse: Decodable, Equatable, Sendable {
    public struct Candidate: Decodable, Equatable, Sendable {
        public let surface: String
    }

    public struct Segment: Decodable, Equatable, Sendable {
        public let yomi: String
        public let candidates: [Candidate]
    }

    /// 既定の選択で繋げた文（旧字体）。
    public let text: String
    /// 読みの完全被覆を通つたか。通らなかつた答へは足さない。
    public let accepted: Bool
    public let segments: [Segment]

    /// 核へ渡す形（`Henkan.offer`）。被覆を通らなかつた答へは空にする。
    public var offered: [KouaiSegment] {
        guard accepted else { return [] }
        return segments.map { KouaiSegment(yomi: $0.yomi, surfaces: $0.candidates.map(\.surface)) }
    }
}

/// 遠くの変換器。通信を伴ふ実装は既定では組み込まれない（上の注記）。
/// 試験では偽の実装を差し込める。
public protocol KouaiProvider: Sendable {
    func convert(_ request: KouaiRequest) async throws -> KouaiResponse
}

/// 問ひ合はせてよいかの判断。**殻はこれだけを見る**（判断を殻に散らさない）。
public enum KouaiGate {
    /// サーバの `MAX_KANA_CHARS`（bungo-rag backend/main.py）。超えると 422 で撥ねられる。
    public static let maxKanaChars = 200

    /// - Parameters:
    ///   - yomi: 変換した読み
    ///   - enabled: 打ち手が設定で入れたか（既定は切）
    ///   - hasFullAccess: フルアクセスが許されてゐるか（`UIInputViewController.hasFullAccess`）。
    ///     許されてゐない拡張は通信できない。審査 4.4.1 のとほり、許されなくても全機能が動く。
    ///   - hasProvider: 遠くの変換器が組み込まれてゐるか
    public static func shouldAsk(
        yomi: String, enabled: Bool, hasFullAccess: Bool, hasProvider: Bool
    ) -> Bool {
        enabled && hasFullAccess && hasProvider
            && !yomi.isEmpty && yomi.count <= maxKanaChars
    }
}

/// 校合の設定。既定は**切**。
///
/// 本体アプリで入れた設定を拡張が読むには App Group の共有 UserDefaults が要り、
/// それはフルアクセスが許されたときにしか読めない——T2 の条件と同じなので矛盾しない。
/// App Group の権限（entitlements）はまだ付けてゐない（docs/ime/kouai.md）。
public struct KouaiSettings: Equatable, Sendable {
    public static let enabledKey = "kouai.enabled"
    public static let baseURLKey = "kouai.baseURL"

    public var enabled: Bool
    public var baseURL: URL?

    public init(enabled: Bool = false, baseURL: URL? = nil) {
        self.enabled = enabled
        self.baseURL = baseURL
    }

    public init(defaults: UserDefaults) {
        enabled = defaults.bool(forKey: Self.enabledKey)
        baseURL = defaults.string(forKey: Self.baseURLKey).flatMap(URL.init(string:))
    }

    public func save(to defaults: UserDefaults) {
        defaults.set(enabled, forKey: Self.enabledKey)
        defaults.set(baseURL?.absoluteString, forKey: Self.baseURLKey)
    }
}

#if YATATE_KOUAI_NETWORK
/// `URLSession` で bungo-rag の `/convert` へ問ひ合はせる実装。
/// **`YATATE_KOUAI_NETWORK` を立てて組んだときだけ**入る（既定の組み立てには通信のコードが無い）。
public struct URLSessionKouai: KouaiProvider {
    public let baseURL: URL
    /// 関係者ビルドの共有鍵（bungo-rag の `TRUSTED_KEYS`）。空なら送らない＝公開枠。
    public let apiKey: String

    public init(baseURL: URL, apiKey: String = "") {
        self.baseURL = baseURL
        self.apiKey = apiKey
    }

    public func convert(_ request: KouaiRequest) async throws -> KouaiResponse {
        var r = URLRequest(url: baseURL.appendingPathComponent("convert"))
        r.httpMethod = "POST"
        // 待ち受けが眠つてゐると（scale-to-zero）起きるまで分単位かかることがある。
        // 打ち手は待たされない（端末の候補が先に出てゐる）ので長めに待つ。
        r.timeoutInterval = 200
        r.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if !apiKey.isEmpty { r.setValue(apiKey, forHTTPHeaderField: "X-API-Key") }
        r.httpBody = try JSONEncoder().encode(request)
        let (data, response) = try await URLSession.shared.data(for: r)
        // 429（回数の制限）・422・413・503 は黙つて捨てる（呼ぶ側が try? で受ける）
        guard (response as? HTTPURLResponse)?.statusCode == 200 else {
            throw URLError(.badServerResponse)
        }
        return try JSONDecoder().decode(KouaiResponse.self, from: data)
    }
}
#endif
