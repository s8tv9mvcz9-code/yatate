import SwiftUI
import YatateCore

@main struct Mihon: App {
    var body: some Scene { WindowGroup { Bamen(name: ProcessInfo.processInfo.environment["BAMEN"] ?? "kihon") } }
}

final class Ran: ObservableObject { @Published var text = ""; @Published var marked = "" }

struct Bamen: View {
    let name: String
    @StateObject private var state = KeyboardState()
    @StateObject private var ran = Ran()
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        if name == "app" { RootView() } else {
            VStack(alignment: .leading, spacing: 0) {
                (Text(ran.text) + Text(ran.marked).underline()).font(.title2).padding(20)
                Spacer()
                FutakudariView(state: state).frame(height: 365)
                    .background(scheme == .dark ? Color(white: 0.12) : Color(white: 0.82))
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .onAppear(perform: run)
        }
    }

    private func type(_ s: String) {
        for c in s {
            let k = Kehai.reverse(c)
            state.tap(String(c), from: k)
        }
    }
    private func run() {
        state.onInsert = { ran.marked = ""; ran.text += $0 }
        state.onMarked = { ran.marked = $0 }
        state.onDeleteBackward = { if !ran.text.isEmpty { ran.text.removeLast() } }
        state.contextBefore = { ran.text }
        switch name {
        case "haru": type("はるかぜにさくらのはなびらちる")
        case "haru2": type("はるかぜにさくらのはなびらちる"); state.convert()
        case "aki": type("かなしきなみだのあきさめ"); state.convert(); state.commit(); type("かむがへ")
        case "yuyake": type("ゆふやけにもゆるそら"); state.convert(); state.commit(); type("けふのつき")
        case "umi": type("うみのなみなぎさのふね"); state.convert(); state.commit(); type("かぜ")
        case "yamabuki": type("うれしきなつのひざし"); state.convert(); state.commit(); type("わらふ")
        case "muji": type("あすのくわいぎのしれうを")
        default: break
        }
    }
}

extension Kehai {
    static func reverse(_ c: Character) -> KeyID {
        let rows: [(String, String)] = [("あ","あいうえお"),("か","かきくけこがぎぐげご"),("さ","さしすせそざじずぜぞ"),("た","たちつてとだぢづでど"),("な","なにぬねの"),("は","はひふへほばびぶべぼぱぴぷぺぽ"),("ま","まみむめも"),("や","やゆよ"),("ら","らりるれろ"),("わ","わゐゑを")]
        for (g, k) in rows where k.contains(c) { return .gyo(g) }
        return .moji(String(c))
    }
}
