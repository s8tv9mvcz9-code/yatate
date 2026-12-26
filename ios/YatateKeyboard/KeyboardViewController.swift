// 矢立 — キーボード拡張の入口（M0: 楷の骨格のみ。docs/ime/ 参照）。
// フルアクセス不要・ネットワーク不使用。textDocumentProxy への insertText だけを行ふ。

import SwiftUI
import UIKit
import YatateCore

final class KeyboardViewController: UIInputViewController {
    private let state = KeyboardState()
    /// 入力欄に印付きの未確定を出してゐるか。
    private var marking = false
    /// いま書いてゐる入力欄（替はれば未確定を捨てる）。
    private var documentID: UUID? = nil

    override func viewDidLoad() {
        super.viewDidLoad()

        // 未確定は入力欄にも印付き（marked text）で出す。確定はその印付きの文を
        // 確定した文で**置き換へて**印を外す——さうしないと仮名と確定文が二重に残る。
        state.onInsert = { [weak self] text in
            guard let self else { return }
            let proxy = self.textDocumentProxy
            if self.marking {
                proxy.setMarkedText(text, selectedRange: NSRange(location: text.utf16.count, length: 0))
                proxy.unmarkText()
                self.marking = false
            } else {
                proxy.insertText(text)
            }
        }
        state.onMarked = { [weak self] preedit in
            guard let self else { return }
            let proxy = self.textDocumentProxy
            if preedit.isEmpty {
                guard self.marking else { return }
                proxy.setMarkedText("", selectedRange: NSRange(location: 0, length: 0))
                proxy.unmarkText()
                self.marking = false
            } else {
                proxy.setMarkedText(
                    preedit, selectedRange: NSRange(location: preedit.utf16.count, length: 0))
                self.marking = true
            }
        }
        state.contextBefore = { [weak self] in
            self?.textDocumentProxy.documentContextBeforeInput
        }
        state.onDeleteBackward = { [weak self] in
            self?.textDocumentProxy.deleteBackward()
        }
        state.onGlobe = { [weak self] in
            self?.advanceToNextInputMode()
        }
        // 校合（T2）の条件の一つ。いまは遠くの変換器を差してゐないので問ひ合はせは起きない
        // （RequestsOpenAccess も false のまま。YatateCore/Kouai.swift）。
        state.hasFullAccess = { [weak self] in self?.hasFullAccess ?? false }

        // 覚え（選び直した変換・読みと字だけ）は拡張の自前の入れ物に仕舞ふ。外へは送らない
        state.oboeStore = FileOboeStore()
        state.loadOboe()

        // 文の補完の索引を裏で組んでおく（最初の一回だけ数十ミリ秒かかる）
        Hokan.warm()

        let host = UIHostingController(rootView: FutakudariView(state: state))
        addChild(host)
        host.view.translatesAutoresizingMaskIntoConstraints = false
        host.view.backgroundColor = .clear
        view.addSubview(host.view)
        NSLayoutConstraint.activate([
            host.view.topAnchor.constraint(equalTo: view.topAnchor),
            host.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            host.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            host.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
        ])
        host.didMove(toParent: self)

        // キーボードの高さ（作業帯 30 + 候補の列 40 + 5 段の行キー + 空白・改行の段 40）。
        // 候補の列は常に置くので、変換の前後で行キーの高さが変はらない（一段およそ 40pt）。
        let height = view.heightAnchor.constraint(equalToConstant: 365)
        height.priority = UILayoutPriority(999)
        height.isActive = true
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        // 地球儀キーは必要なときだけ出す（審査 4.4.1「次のキーボードへ進む手段」）
        state.needsGlobe = needsInputModeSwitchKey
        state.returnName = Self.returnName(textDocumentProxy.returnKeyType)
        state.setLearning(Self.mayLearn(textDocumentProxy))
        documentID = textDocumentProxy.documentIdentifier
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        // 鍵盤が隠れると OS が印を外し、未確定は仮名のまま欄に残る。こちらも手放す。
        leaveDocument()
    }

    override func textDidChange(_ textInput: (any UITextInput)?) {
        super.textDidChange(textInput)
        // 入力欄が替はれば改行キーの名も替はる（検索欄なら「検索」）
        state.returnName = Self.returnName(textDocumentProxy.returnKeyType)
        state.setLearning(Self.mayLearn(textDocumentProxy))
        // 別の欄へ移つた — 前の欄の未確定を新しい欄へ持ち込まない
        let id = textDocumentProxy.documentIdentifier
        if id != documentID {
            leaveDocument()
            documentID = id
        } else {
            // カーソルが動いた・欄の文が変はつた — 確定した直後の続きを出し直す
            state.contextChanged()
        }
    }

    private func leaveDocument() {
        marking = false
        state.documentChanged()
    }

    /// この欄で覚えてよいか。秘密の欄（パスワード・ワンタイムコード・カード番号など）では覚えない。
    /// 伏せ字の欄では OS が標準の鍵盤に替へるが、念のためこちらでも見る。
    static func mayLearn(_ traits: any UITextInputTraits) -> Bool {
        if traits.isSecureTextEntry == true { return false }
        let secret: Set<UITextContentType> = [
            .password, .newPassword, .oneTimeCode, .creditCardNumber,
        ]
        // 任意の要件なので二重の Optional で来ることがある。flatMap で一つに畳む
        if let type = traits.textContentType.flatMap({ $0 }), secret.contains(type) { return false }
        return true
    }

    /// 入力欄の求める改行キーの名。
    static func returnName(_ type: UIReturnKeyType?) -> String {
        switch type {
        case .go: return "開く"
        case .google, .yahoo, .search: return "検索"
        case .join: return "参加"
        case .next: return "次へ"
        case .route: return "経路"
        case .send: return "送信"
        case .done: return "完了"
        case .continue: return "続ける"
        case .emergencyCall: return "緊急"
        default: return "改行"
        }
    }
}
