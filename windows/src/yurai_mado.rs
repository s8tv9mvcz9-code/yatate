//! 候補の由来の窓 — 選んでゐる候補のふりがな（歴史的仮名遣ひ）と出典を見せる。**この module に COM は無い。**
//!
//! 頭脳は核の [`yatate_core::yurai`] に一つだけ在り（`docs/ime/yurai.md`）、iOS の鍵盤は候補の
//! 長押しでそれを見せる。Windows の殻は**候補窓を描かない**（候補は未確定文字列の中で
//! `Space`・`↑↓` で送る）ので、長押しする的が無い。そこで**鍵で開ける**:
//!
//! ```text
//!   変換中   Tab        → 選んでゐる候補の由来を開く（選びはしない）
//!   開いてゐる Tab・Esc → 閉ぢるだけ（変換は解かない）
//!            ほかの鍵  → 閉ぢて、その鍵は今までどほり（↓ なら次の候補へ、Enter なら確定）
//!            窓を押す  → 閉ぢる
//! ```
//!
//! ここに置くのは OS を知らない部分——**何を見せるか**（ふりがなと出典の並べ方）、
//! **開閉の状態と鍵**、**窓をどこに置くか**——で、Linux の `cargo test` で守る。
//! 描くのは `crate::mado`（Windows のみ）。
//!
//! ## 食ふ判断を揺らさない
//!
//! 窓は**変換中にしか開かない**。ゆゑに「この鍵を食ふか」（[`YuraiMado::wants`]）は
//! 窓が開いてゐるか否かに依らない——`OnTestKeyDown` と `OnKeyDown` の答へが窓のせゐで
//! 食ひ違ふことが無い（食ひ違へば「打つと二重に入る」病になる）。試験で縛つてある。

use yatate_core::henkan::{Henkan, Phase};
use yatate_core::yurai::{self, Yurai};

use crate::keymap::{Vk, VK_ESCAPE, VK_TAB};

/// 由来の窓を開け閉めする鍵。
pub const KEY: Vk = VK_TAB;

/// 窓の字は明朝で組む。前から順に試し、無ければ次へ（GDI は無い字体名でも黙つて
/// 別の字体を返すので、実際に選ばれた名を [`is_same_face`] で確かめて落とす）。
///
/// 先頭は**康熙字典以來の活字の字形**の一點明體（[`KOUKI_FACE`]）。游明朝・ＭＳ 明朝は JIS の
/// 字形なので「漢」の旁の上が廿にならない（iOS の鍵盤と同じ理由。`ios/YatateKeyboard/Kouki.swift`）。
/// 一點明體は DLL の隣に置いた [`KOUKI_FILE`] をこのプロセスにだけ読み込んで使ふ。無ければ游明朝へ落ちる。
pub const MINCHO: [&str; 3] = [KOUKI_FACE, "Yu Mincho", "MS Mincho"];

/// 一點明體 I.Ming 8.10（IPA フォント使用許諾）。`ios/scripts/fetch-font.sh` が取り、
/// 配布物では DLL の隣に許諾書（`I.Ming-LICENSE.md`）と並べて置く（改変せずそのまま）。
pub const KOUKI_FILE: &str = "I.Ming-8.10.ttf";
/// GDI の字体名（name 表の family、英語）。日本語の Windows は和名「一点明朝」で答へる。
pub const KOUKI_FACE: &str = "I.Ming";

/// DLL の道から、隣に置いた書體の道を引く。`\` も `/` も区切りと見る（GetModuleFileNameW は
/// `\` で返すが、試験は Linux で回すので文字列で切る）。区切りが無ければ書體の名だけを返す。
pub fn kouki_path(dll_path: &str) -> String {
    match dll_path.rfind(['\\', '/']) {
        Some(i) => format!("{}{}", &dll_path[..=i], KOUKI_FILE),
        None => KOUKI_FILE.to_string(),
    }
}

/// 字の大きさ（ポイント）。DPI に合はせて殻が画素へ直す。
pub const MOJI_PT: i32 = 20;
pub const RUBI_PT: i32 = 10;
pub const MEI_PT: i32 = 9;
pub const NAIYOU_PT: i32 = 10;
pub const TEBIKI_PT: i32 = 8;

/// 出典が一つも無い候補（仮名のまま・打ち手の綴りのまま）に添へる一行。iOS と同じ文言。
pub const NASHI: &str = "辞書にも規則にも当たらない形（仮名のまま・打ち手の綴りのまま）";
/// 窓の下に添へる手引き。
pub const TEBIKI: &str = "Tab・Esc で閉ぢる（ほかの鍵はそのまま效く）";

/// 鍵を窓に見せた結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAct {
    /// 窓を開けた。鍵は食ふ。
    Opened,
    /// 窓を閉ぢた。鍵はそれで終はり（食ふ）。
    Closed,
    /// 窓を閉ぢた。鍵は**今までどほり**処理する。
    ClosedThenKey,
    /// 窓に関はらない鍵。今までどほり。
    Untouched,
}

/// 窓に描くもの。[`Yurai`] を見せる順に並べ直したもの。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panel {
    /// ふりがな — `(字, 読み)`。読みが空なら仮名（振らない）。
    pub ruby: Vec<(String, String)>,
    /// 出典 — `(出典の名, この候補で何に拠つたか)`。名が空の行は添へ書き。
    pub lines: Vec<(String, String)>,
    /// 窓の下の手引き。
    pub tebiki: &'static str,
}

impl Panel {
    /// 由来を窓の形へ。
    pub fn from_yurai(y: &Yurai) -> Self {
        let ruby = y
            .rubi
            .iter()
            .map(|r| (r.moji.clone(), r.yomi.clone()))
            .collect();
        let mut lines: Vec<(String, String)> = y
            .shutten
            .iter()
            .map(|s| (s.mei.to_string(), s.naiyou.clone()))
            .collect();
        if lines.is_empty() {
            lines.push((String::new(), NASHI.to_string()));
        }
        Self {
            ruby,
            lines,
            tebiki: TEBIKI,
        }
    }

    /// 選んでゐる語を覚えてゐれば、その旨と忘れ方を添へる（Windows の殻は候補窓を持たない）。
    pub fn with_oboe(mut self, henkan: &Henkan) -> Self {
        if henkan.chosen_is_learned() {
            self.lines.push((
                "覚え".to_string(),
                "選び直したので上に出してゐる（Shift+Delete で忘れる）".to_string(),
            ));
        }
        self
    }

    /// 綴りの代案と戻す鍵を添へる。Windows の殻は候補窓を持たないので、
    /// **代案があることはこの窓で知らせる**（送るのは Shift+↓、戻すのは Shift+↑）。
    pub fn with_tsuzuri(mut self, henkan: &Henkan) -> Self {
        let daian = henkan.daian();
        if !daian.is_empty() {
            self.lines.push((
                "綴りの代案".to_string(),
                format!(
                    "{}（Shift+↓ で読みを差し替へて変換し直す）",
                    daian.join("・")
                ),
            ));
        }
        if let Some(back) = henkan.swapped_from() {
            self.lines
                .push(("元の綴り".to_string(), format!("{back}（Shift+↑ で戻す）")));
        }
        self
    }

    /// ふりがなを一行に——「金《こむ》剛《がう》」。窓の題（読み上げ）や試験に使ふ。
    pub fn ruby_inline(&self) -> String {
        self.ruby
            .iter()
            .map(|(m, y)| {
                if y.is_empty() {
                    m.clone()
                } else {
                    format!("{m}《{y}》")
                }
            })
            .collect()
    }

    /// 窓の中身をそのまま字で。窓の題に入れておけば、読み上げ（ナレーター）が拾へる。
    pub fn plain_text(&self) -> String {
        let mut s = self.ruby_inline();
        for (mei, naiyou) in &self.lines {
            s.push('\n');
            if !mei.is_empty() {
                s.push_str(mei);
                s.push('：');
            }
            s.push_str(naiyou);
        }
        s
    }
}

/// いま選んでゐる候補（注目文節の選ばれた候補）の由来。変換中でなければ `None`。
pub fn selected_yurai(henkan: &Henkan) -> Option<Yurai> {
    if henkan.phase() != Phase::Henkan {
        return None;
    }
    let seg = henkan.segments().get(henkan.focus())?;
    let cand = seg.candidates.get(seg.chosen)?;
    Some(yurai::shiraberu(&seg.yomi, &cand.surface))
}

/// 由来の窓の開閉。TIP（スレッドごと）が一つ持つ。
#[derive(Clone, Debug, Default)]
pub struct YuraiMado {
    shown: Option<Panel>,
}

impl YuraiMado {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.shown.is_some()
    }

    /// 見せてゐる中身（閉ぢてゐれば `None`）。
    pub fn panel(&self) -> Option<&Panel> {
        self.shown.as_ref()
    }

    /// 閉ぢる。開いてゐたなら `true`（殻は窓を隠す）。
    pub fn close(&mut self) -> bool {
        self.shown.take().is_some()
    }

    /// この鍵を窓のために食ふか（`OnTestKeyDown` の問合せ。**状態は触らない**）。
    ///
    /// 変換中の [`KEY`] だけ。**窓の開閉に依らない**（module の頭書を見よ）——
    /// 窓が開いてゐる間の `Esc` は変換中ゆゑもとより食ふ鍵であり、答へは変はらない。
    pub fn wants(vk: Vk, henkan: &Henkan) -> bool {
        vk == KEY && henkan.phase() == Phase::Henkan
    }

    /// 打鍵を先に窓へ見せる。殻は [`PanelAct::ClosedThenKey`]・[`PanelAct::Untouched`] の
    /// ときだけ、その鍵を今までどほり処理する。
    pub fn key(&mut self, vk: Vk, henkan: &Henkan) -> PanelAct {
        if self.is_open() {
            self.shown = None;
            return if vk == KEY || vk == VK_ESCAPE {
                PanelAct::Closed
            } else {
                PanelAct::ClosedThenKey
            };
        }
        if !Self::wants(vk, henkan) {
            return PanelAct::Untouched;
        }
        match selected_yurai(henkan) {
            Some(y) => {
                self.shown = Some(Panel::from_yurai(&y).with_oboe(henkan));
                self.shown = Some(Panel::from_yurai(&y).with_tsuzuri(henkan));
                PanelAct::Opened
            }
            // 変換中なら候補は必ず在るが、無くても鍵は食ふ（`wants` と食ひ違はせない）
            None => PanelAct::Closed,
        }
    }
}

/// 字体名の照合。GDI は英名で頼んでも、日本語の Windows では和名で答へる
/// （Yu Mincho → 游明朝、MS Mincho → ＭＳ 明朝）。全角の英字・空白の揺れも畳む。
pub fn is_same_face(want: &str, got: &str) -> bool {
    fn norm(s: &str) -> String {
        s.chars()
            .filter(|c| !c.is_whitespace())
            .map(|c| match c {
                'Ａ'..='Ｚ' | 'ａ'..='ｚ' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
                _ => c,
            })
            .flat_map(char::to_lowercase)
            .collect()
    }
    // 一點明體は name 表に日本語（一点明朝）・繁體（一點明體）・簡體（一点明体）の名を持つ。
    // GDI は表示言語の名で答へる。
    const ALIASES: [(&str, &str); 5] = [
        ("Yu Mincho", "游明朝"),
        ("MS Mincho", "ＭＳ 明朝"),
        (KOUKI_FACE, "一点明朝"),
        (KOUKI_FACE, "一點明體"),
        (KOUKI_FACE, "一点明体"),
    ];
    let (w, g) = (norm(want), norm(got));
    if w == g {
        return true;
    }
    ALIASES
        .iter()
        .any(|(en, ja)| (w == norm(en) && g == norm(ja)) || (w == norm(ja) && g == norm(en)))
}

/// 長方形（左・上・右・下。画面の画素）。
pub type Rect = (i32, i32, i32, i32);

/// 窓をどこに置くか。未確定文字列 `anchor` の**下**に置き、画面（作業域 `work`）の下へ
/// 食み出すなら**上**へ回す。左右は作業域に収める。返り値は窓の左上。
pub fn place(anchor: Rect, size: (i32, i32), work: Rect, gap: i32) -> (i32, i32) {
    let (w, h) = size;
    let (al, at, _ar, ab) = anchor;
    let (wl, wt, wr, wb) = work;
    let mut y = ab + gap;
    if y + h > wb {
        let above = at - gap - h;
        y = if above >= wt { above } else { (wb - h).max(wt) };
    }
    let x = al.min(wr - w).max(wl);
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::{VK_DOWN, VK_RETURN, VK_SPACE};

    /// 原器で `u d`（け ふ）と打つて変換した状態。
    fn henkan_keyfu() -> Henkan {
        let mut h = Henkan::new();
        for ch in ['u', 'd'] {
            h.key(ch);
        }
        assert_eq!(h.yomi(), "けふ");
        h.convert();
        assert_eq!(h.phase(), Phase::Henkan);
        h
    }

    #[test]
    fn 変換中の_tab_で選んでゐる候補の由来が開く() {
        let h = henkan_keyfu();
        let mut m = YuraiMado::new();
        assert_eq!(m.key(KEY, &h), PanelAct::Opened);
        let p = m.panel().expect("開いてゐる");
        let want = selected_yurai(&h).unwrap();
        assert_eq!(*p, Panel::from_yurai(&want));
        // 読みは打ち手の綴り（歴史的仮名遣ひ）のまま振られる
        let yomi: String = p
            .ruby
            .iter()
            .map(|(m, y)| if y.is_empty() { m.as_str() } else { y.as_str() })
            .collect();
        assert_eq!(yomi, "けふ", "{p:?}");
        assert!(!p.lines.is_empty());
    }

    #[test]
    fn 由来は選び直した候補に従ふ() {
        let mut h = henkan_keyfu();
        assert!(h.candidates().len() > 1, "けふ に候補が複数ある前提");
        h.next_candidate();
        let seg = &h.segments()[h.focus()];
        let surface = seg.candidates[seg.chosen].surface.clone();
        let y = selected_yurai(&h).unwrap();
        assert_eq!(y.surface, yatate_core::kyuji::to_kyuji(&surface));
    }

    #[test]
    fn 仮名の段では開かず_tab_も食はない() {
        let mut h = Henkan::new();
        h.key('u');
        assert!(!YuraiMado::wants(KEY, &h), "未変換の Tab はアプリへ流す");
        let mut m = YuraiMado::new();
        assert_eq!(m.key(KEY, &h), PanelAct::Untouched);
        assert!(!m.is_open());
        assert!(selected_yurai(&Henkan::new()).is_none());
    }

    #[test]
    fn tab_と_esc_は閉ぢるだけ_ほかの鍵は閉ぢて效く() {
        let h = henkan_keyfu();
        let mut m = YuraiMado::new();
        for (vk, act) in [
            (KEY, PanelAct::Closed),
            (VK_ESCAPE, PanelAct::Closed),
            (VK_DOWN, PanelAct::ClosedThenKey),
            (VK_RETURN, PanelAct::ClosedThenKey),
            (VK_SPACE, PanelAct::ClosedThenKey),
            (0x55, PanelAct::ClosedThenKey), // 原器の u
        ] {
            assert_eq!(m.key(KEY, &h), PanelAct::Opened);
            assert_eq!(m.key(vk, &h), act, "VK {vk:#04X}");
            assert!(!m.is_open());
        }
        // 閉ぢてゐれば Esc は窓に関はらない（変換を解く今までの働き）
        assert_eq!(m.key(VK_ESCAPE, &h), PanelAct::Untouched);
    }

    /// 窓の開閉で `OnTestKeyDown` の答へが変はらないこと（変はれば二重入力の病）。
    #[test]
    fn 食ふ判断は窓の開閉に依らない() {
        let h = henkan_keyfu();
        let mut m = YuraiMado::new();
        let keys: Vec<Vk> = (0..=0xFE).collect();
        let closed: Vec<bool> = keys.iter().map(|&k| YuraiMado::wants(k, &h)).collect();
        m.key(KEY, &h);
        assert!(m.is_open());
        let open: Vec<bool> = keys.iter().map(|&k| YuraiMado::wants(k, &h)).collect();
        assert_eq!(closed, open);
        assert_eq!(keys.iter().filter(|&&k| YuraiMado::wants(k, &h)).count(), 1);
    }

    #[test]
    fn close_は開いてゐたかを返す() {
        let h = henkan_keyfu();
        let mut m = YuraiMado::new();
        assert!(!m.close());
        m.key(KEY, &h);
        assert!(m.close());
        assert!(!m.is_open());
    }

    #[test]
    fn 字音は字ごとにふりがなを振る() {
        let p = Panel::from_yurai(&yurai::shiraberu("こむがう", "金剛"));
        assert_eq!(p.ruby_inline(), "金《こむ》剛《がう》");
        assert!(p.lines.iter().any(|(mei, _)| mei.contains("宣長")), "{p:?}");
        let t = p.plain_text();
        assert!(t.starts_with("金《こむ》剛《がう》\n"), "{t}");
    }

    #[test]
    fn 送り仮名と舊字體() {
        let p = Panel::from_yurai(&yurai::shiraberu("がくかう", "学校"));
        assert!(
            p.ruby.iter().all(|(m, _)| !m.contains('学')),
            "表記は舊字體で見せる"
        );
        assert!(p.lines.iter().any(|(_, n)| n == "学→學"));
        let p = Panel::from_yurai(&yurai::shiraberu("けふは", "今日は"));
        assert_eq!(p.ruby_inline(), "今日《けふ》は");
    }

    #[test]
    fn 出典の無い仮名の候補には添へ書き() {
        let p = Panel::from_yurai(&yurai::shiraberu("ぬゑぬ", "ぬゑぬ"));
        assert_eq!(p.ruby_inline(), "ぬゑぬ");
        assert_eq!(p.lines, [(String::new(), NASHI.to_string())]);
        assert!(p.plain_text().ends_with(NASHI));
    }

    #[test]
    fn 字体名は英名と和名を同じと見る() {
        assert!(is_same_face("Yu Mincho", "游明朝"));
        assert!(is_same_face("Yu Mincho", "Yu Mincho"));
        assert!(is_same_face("MS Mincho", "ＭＳ 明朝"));
        assert!(is_same_face("MS Mincho", "ＭＳ\u{3000}明朝"));
        assert!(is_same_face("MS Mincho", "ms mincho"));
        assert!(!is_same_face("Yu Mincho", "ＭＳ 明朝"));
        assert!(!is_same_face("Yu Mincho", "Yu Gothic"));
        assert!(!is_same_face("MS Mincho", "MS Gothic"));
        // 一點明體は英名でも三つの和名・漢名でも答へうる
        for got in ["I.Ming", "一点明朝", "一點明體", "一点明体", "i.ming"] {
            assert!(is_same_face(KOUKI_FACE, got), "{got}");
        }
        assert!(!is_same_face(KOUKI_FACE, "游明朝"));
        assert!(!is_same_face("Yu Mincho", "一点明朝"));
    }

    #[test]
    fn 明朝は一點明體を先に試し_游明朝と_ms_明朝へ落ちる() {
        assert_eq!(MINCHO[0], KOUKI_FACE);
        assert_eq!(&MINCHO[1..], ["Yu Mincho", "MS Mincho"]);
        // 書體の名は iOS の取り寄せ（ios/scripts/fetch-font.sh）と同じ版
        assert_eq!(KOUKI_FILE, "I.Ming-8.10.ttf");
    }

    #[test]
    fn 書體は_dll_の隣に置く() {
        assert_eq!(
            kouki_path(r"C:\Program Files\Yatate\yatate_windows.dll"),
            r"C:\Program Files\Yatate\I.Ming-8.10.ttf"
        );
        assert_eq!(
            kouki_path(r"\\?\C:\矢立\yatate_windows.dll"),
            r"\\?\C:\矢立\I.Ming-8.10.ttf"
        );
        assert_eq!(
            kouki_path("/tmp/yatate_windows.dll"),
            "/tmp/I.Ming-8.10.ttf"
        );
        assert_eq!(kouki_path("yatate_windows.dll"), "I.Ming-8.10.ttf");
    }

    #[test]
    fn 窓は未確定の下に置き_はみ出せば上へ回す() {
        let work = (0, 0, 1920, 1040);
        // 下に収まる
        assert_eq!(place((100, 200, 300, 230), (400, 300), work, 4), (100, 234));
        // 下へ食み出す → 上へ
        assert_eq!(
            place((100, 900, 300, 930), (400, 300), work, 4),
            (100, 900 - 4 - 300)
        );
        // 右へ食み出す → 作業域の右端に揃へる
        assert_eq!(place((1800, 200, 1850, 230), (400, 300), work, 4).0, 1520);
        // 左の画面（負の座標）でも作業域に収める
        assert_eq!(
            place((-50, 200, 0, 230), (400, 300), (-1920, 0, 0, 1040), 4).0,
            -400
        );
        // 上にも下にも入らない → 作業域の下端に寄せる
        assert_eq!(place((0, 100, 10, 130), (400, 1000), work, 4), (0, 40));
    }

    #[test]
    fn 覚えてゐる語なら窓が忘れ方を知らせる() {
        let mut h = Henkan::new();
        h.load_oboe("# yatate oboe v1\nきしや\t記者\t1\t1\n");
        h.insert_kana("きしや");
        h.convert();
        let mut m = YuraiMado::new();
        assert_eq!(m.key(KEY, &h), PanelAct::Opened);
        let text = m.panel().unwrap().plain_text();
        assert!(text.contains("Shift+Delete で忘れる"), "{text}");
        m.close();
        h.forget_chosen();
        m.key(KEY, &h);
        assert!(!m.panel().unwrap().plain_text().contains("覚え："));
    }

    #[test]
    fn 窓は綴りの代案と戻す鍵を知らせる() {
        let mut h = Henkan::new();
        h.insert_kana("こんごう");
        h.convert();
        let mut m = YuraiMado::new();
        assert_eq!(m.key(KEY, &h), PanelAct::Opened);
        let text = m.panel().unwrap().plain_text();
        assert!(
            text.contains("綴りの代案：") && text.contains("こむがう"),
            "{text}"
        );
        m.close();
        assert_eq!(h.swap_yomi("こむがう"), yatate_core::henkan::Act::Update);
        assert_eq!(h.yomi(), "こむがう");
        assert_eq!(m.key(KEY, &h), PanelAct::Opened);
        let text = m.panel().unwrap().plain_text();
        assert!(text.contains("元の綴り：こんごう"), "{text}");
        assert!(!text.contains("綴りの代案"), "{text}");
    }
}
