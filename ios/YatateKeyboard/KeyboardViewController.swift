// 矢立 — キーボード拡張の入口（M0: 楷の骨格のみ。docs/ime/ 参照）。
// フルアクセス不要・ネットワーク不使用。textDocumentProxy への insertText だけを行ふ。

import SwiftUI
import UIKit
import YatateCore

final class KeyboardViewController: UIInputViewController {
    private let state = KeyboardState()

    override func viewDidLoad() {
        super.viewDidLoad()

        state.onInsert = { [weak self] text in
            self?.textDocumentProxy.insertText(text)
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

        // キーボードの高さ（作業帯 + 5 段の行キー + 空白・改行の段）
        let height = view.heightAnchor.constraint(equalToConstant: 345)
        height.priority = UILayoutPriority(999)
        height.isActive = true
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        // 地球儀キーは必要なときだけ出す（審査 4.4.1「次のキーボードへ進む手段」）
        state.needsGlobe = needsInputModeSwitchKey
        state.returnName = Self.returnName(textDocumentProxy.returnKeyType)
    }

    override func textDidChange(_ textInput: (any UITextInput)?) {
        super.textDidChange(textInput)
        // 入力欄が替はれば改行キーの名も替はる（検索欄なら「検索」）
        state.returnName = Self.returnName(textDocumentProxy.returnKeyType)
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
