//! 変換の状態機械 — 仮名を積む段と、文節を選び直す段。**どの OS でも同じ**。
//!
//! [`Session`] が「打鍵 → 仮名」を、[`bunsetsu`] が「仮名 → 文節と候補」を持つてゐたが、
//! **その二つを繋ぐ段の管理**はどこにも無く、web の殻が JS で持つてゐた。
//! 同じ物を Windows・macOS・iOS の殻へ書けば四枚目まで増える——
//! このリポジトリが繰り返し学んできた「地図を二枚持つと必ずずれる」の型である。
//! ゆゑに核へ置く。
//!
//! ```text
//!   Kana 段                          Henkan 段
//!   ───────                          ─────────
//!   原器の打鍵 → 仮名が積まれる       Space   → 次の候補へ
//!   Space  → 変換して Henkan へ ───→  ←/→    → 注目する文節を移す
//!   Enter  → 仮名のまま確定           Shift+←/→ → 注目文節を縮める/伸ばす
//!   Esc    → 捨てる                   Enter   → 選んだ形で確定（旧字が定まる）
//!                                    Esc/BS  → 変換を解いて Kana 段へ戻る
//!                          ←───────  原器の鍵 → 確定して、続けて新しい未確定を立てる
//! ```
//!
//! ## 旧字はどこで定まるか
//!
//! **確定の瞬間だけ**である（[`bunsetsu::commit`] ＝ [`crate::kyuji::to_kyuji`]）。
//! 辞書は新字体で持つてゐるので、候補を並べてゐる間の表記も新字体のままでよい。
//! 同じ知識を二か所に置かないためである。
//!
//! ## 読みの完全被覆を破らない
//!
//! 変換は [`bunsetsu::coverage_error`] が無いときにだけ成立させる。
//! 文節の読みを繋げたものが打つた仮名と一致しないなら、それは
//! 「打つてゐない字が画面に出る」といふことなので、**変換しない方がまし**である。

use crate::bunsetsu::{self, Bunsetsu, Cand};
use crate::kehai::{self, ActionField};
use crate::oboe::Oboe;
use crate::session::{KeyAction, Session};

pub mod naoshi;
pub mod teian;

/// いまどの段に居るか。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    /// 仮名を積んでゐる（未変換）。
    #[default]
    Kana,
    /// 変換して文節を選び直してゐる。
    Henkan,
}

/// 殻への指示。[`crate::session::KeyAction`] を変換の段まで広げたもの。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Act {
    /// 未確定文字列が変はつた（殻は描き直す）。
    Update,
    /// 食つたが見た目は変はらない。
    Swallow,
    /// 矢立の鍵ではない。殻は OS へ素通しする。
    Passthrough,
    /// 確定した文字列。殻はこれを挿し込み、未確定を閉ぢる。
    Commit(String),
    /// 確定した上で、**続けて新しい未確定が立つてゐる**
    /// （変換中に原器の鍵が来たとき）。殻は挿し込んでから
    /// [`Henkan::preedit`] を描き直す。
    CommitThenUpdate(String),
    /// 捨てて閉ぢる。
    Cancel,
}

/// 仮名と変換を通した入力の状態機械。TIP のスレッド／入力欄ごとに 1 つ持つ。
#[derive(Default)]
pub struct Henkan {
    /// 打鍵 → 仮名。変換中も**読みを保つたまま**残す（Esc で戻れるやうに）。
    session: Session,
    /// 変換中の文節列。Kana 段では空。
    segs: Vec<Bunsetsu>,
    /// 注目してゐる文節の番号。
    focus: usize,
    phase: Phase,
    /// 前に書いた文（同音の語の選び分けに使ふ・[`crate::bunmyaku`]）。殻が入力欄から渡す。
    context: String,
    /// 打ち手が選び直した変換の覚え（[`crate::oboe`]）。殻が仕舞ひ、起きたときに渡す。
    oboe: Oboe,
    /// 覚えない欄か（パスワード欄など。殻が欄の性質を見て立てる）。
    no_learning: bool,
    /// 書く先が矢立自身の縱書きの紙か（[`Self::set_tategaki`]）。
    tategaki: bool,
    /// 覚えが変はつたか（殻が仕舞ふ合図。[`Self::take_oboe_dirty`] で降りる）。
    oboe_dirty: bool,
    /// 文節ごとに、核が既定として出した表記（覚えを当てた後）。確定のとき、
    /// 打ち手がこれと違ふものを選んでゐたら覚える。`segs` と同じ長さ。
    defaults: Vec<String>,
    /// いま確定したばかりの文の末尾（墨の氣配が文の続きを読むのに使ふ）。欄が替はれば捨てる。
    mae: String,
    /// 綴りの代案で読みを差し替へる前の姿（新しいものが末尾）。[`Self::revert_yomi`] が戻す。
    /// 変換を解く・確定する・捨てると空く。
    swaps: Vec<Swap>,
}

/// [`Henkan::mae`] に残す字数。氣配の表が見る長さ（[`kehai::MAX_BUNMYAKU`]）に足りればよい。
const MAE_CHARS: usize = 8;

/// 読みを差し替へる前の姿（取り消し用）。
#[derive(Clone)]
struct Swap {
    segs: Vec<Bunsetsu>,
    focus: usize,
    yomi: String,
    /// 差し替へられた読み（注目文節から、代案が覆つた文節まで）。
    from: String,
}

/// 綴りの代案を探すとき、注目文節から後ろへ何文節まで繋いで見るか。
pub const DAIAN_SPAN: usize = 3;

impl Henkan {
    pub fn new() -> Self {
        Self::default()
    }

    /// 前に書いた文を渡す（次の変換から効く）。同じ読みの語は、この文に在る方を選ぶ。
    pub fn set_context(&mut self, context: &str) {
        self.context = context.to_string();
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// 未確定文字列を抱へてゐるか。
    pub fn is_composing(&self) -> bool {
        match self.phase {
            Phase::Kana => self.session.is_composing(),
            Phase::Henkan => !self.segs.is_empty(),
        }
    }

    /// 前置シフトが立つてゐるか（殻が面の表示を替へる手掛かり）。
    pub fn is_shifted(&self) -> bool {
        self.session.is_shifted()
    }

    /// 墨の氣配 — 次の一打の分布。確定したばかりの文と、いまの未確定（変換中は選んでゐる表記）の続きとして見る。
    pub fn field(&self) -> ActionField {
        kehai::field_after(&format!("{}{}", self.mae, self.preedit()))
    }

    /// 確定した文を殻へ渡す前に、末尾を控へる。覚えない欄（パスワードなど）では控へない。
    fn watasu(&mut self, act: Act) -> Act {
        match &act {
            Act::Commit(t) | Act::CommitThenUpdate(t) if !self.no_learning => {
                self.mae.push_str(t);
                let n = self.mae.chars().count();
                if n > MAE_CHARS {
                    self.mae = self.mae.chars().skip(n - MAE_CHARS).collect();
                }
            }
            _ => {}
        }
        act
    }

    /// 画面に出す未確定文字列。Kana 段では仮名、Henkan 段では**新字体の表記**。
    pub fn preedit(&self) -> String {
        match self.phase {
            Phase::Kana => self.session.preedit().to_string(),
            Phase::Henkan => bunsetsu::compose(&self.segs),
        }
    }

    /// いま抱へてゐる読み（段に依らず仮名）。
    pub fn yomi(&self) -> &str {
        self.session.preedit()
    }

    /// 変換中の文節（Kana 段では空）。
    pub fn segments(&self) -> &[Bunsetsu] {
        &self.segs
    }

    pub fn focus(&self) -> usize {
        self.focus
    }

    /// 注目してゐる文節の候補（Kana 段では空）。候補窓を描く殻が使ふ。
    pub fn candidates(&self) -> &[Cand] {
        match self.segs.get(self.focus) {
            Some(b) => &b.candidates,
            None => &[],
        }
    }

    /// 注目してゐる文節で選ばれてゐる候補の番号。
    pub fn chosen(&self) -> usize {
        self.segs.get(self.focus).map(|b| b.chosen).unwrap_or(0)
    }

    /// 注目文節が未確定文字列の何文字目から何文字か。
    /// **下線を引き分ける**ために殻が使ふ（TSF の表示属性・IMKit の marked text）。
    pub fn focus_range(&self) -> (usize, usize) {
        let upto = self.focus.min(self.segs.len());
        let start: usize = self.segs[..upto]
            .iter()
            .map(|b| b.surface().chars().count())
            .sum();
        let len = self
            .segs
            .get(self.focus)
            .map(|b| b.surface().chars().count())
            .unwrap_or(0);
        (start, len)
    }

    /// この鍵を矢立が受け取るべきか（`OnTestKeyDown` 等が先に尋ねてくる）。
    ///
    /// **副作用禁止**の問合せなので、状態は一切触らない。
    pub fn wants_key(&self, ch: char) -> bool {
        self.is_composing() || self.session.wants_key(ch)
    }

    /// 原器の一打。
    pub fn key(&mut self, ch: char) -> Act {
        if self.phase == Phase::Henkan {
            // 変換中に原器の鍵が来た。世間の IME と同じく**いま選んでゐる形で確定**し、
            // その打鍵から新しい未確定を立てる（打つた字を捨てない）。
            let text = self.take_commit();
            let act = match self.session.key(ch) {
                KeyAction::Update => Act::CommitThenUpdate(text),
                // 前置シフトが立つただけ等。確定だけ済ませる
                _ => Act::Commit(text),
            };
            return self.watasu(act);
        }
        match self.session.key(ch) {
            KeyAction::Update => Act::Update,
            KeyAction::Swallow => Act::Swallow,
            // 矢立の外の字（英数・矢印…）が欄へ入る。前の文はもう続きではない
            KeyAction::Passthrough => {
                self.mae.clear();
                Act::Passthrough
            }
            KeyAction::Commit(t) => self.watasu(Act::Commit(t)),
        }
    }

    /// 仮名を**直に**積む（硝子の鍵盤用。二行配列は原器の写像を経ない）。
    ///
    /// 物理鍵盤の [`Self::key`] と同じく、変換中なら先に確定させてから積む。
    pub fn insert_kana(&mut self, kana: &str) -> Act {
        if kana.is_empty() {
            return Act::Swallow;
        }
        if self.phase == Phase::Henkan {
            let text = self.take_commit();
            self.session.insert_kana(kana);
            return self.watasu(Act::CommitThenUpdate(text));
        }
        match self.session.insert_kana(kana) {
            KeyAction::Update => Act::Update,
            _ => Act::Swallow,
        }
    }

    /// 「゛」の鍵 — 打ちかけの末尾の字を、濁點・半濁點・小書きの次の形へ替へる。
    ///
    /// 變換中と、打ちかけの無い時は何もしない（確定した字には觸らない）。
    pub fn nigori(&mut self) -> Act {
        if self.phase == Phase::Henkan {
            return Act::Swallow;
        }
        match self.session.nigori() {
            KeyAction::Update => Act::Update,
            _ => Act::Swallow,
        }
    }

    /// Space —— 未変換なら**変換し**、変換中なら**次の候補へ**。
    pub fn convert(&mut self) -> Act {
        match self.phase {
            Phase::Kana => {
                let yomi = self.session.preedit().to_string();
                if yomi.is_empty() {
                    return Act::Swallow;
                }
                let segs = bunsetsu::segment_in(&self.context, &yomi);
                if segs.is_empty() {
                    return Act::Swallow;
                }
                // **打つてゐない字を画面に出さない。** 読みが被覆できないなら変換しない。
                if bunsetsu::coverage_error(&yomi, &segs).is_some() {
                    return Act::Swallow;
                }
                self.segs = segs;
                self.focus = 0;
                self.phase = Phase::Henkan;
                self.defaults.clear();
                self.relift(0, self.segs.len());
                self.swaps.clear();
                Act::Update
            }
            Phase::Henkan => self.next_candidate(),
        }
    }

    /// 遠くの変換器（T2・サーバ校合）の候補を足す。足した数を返す。
    ///
    /// `yomi` は**要求を出したときの読み**である。応答が届くまでに打ち手が打ち足したり
    /// 確定したりしてゐたら、その答へはもう今の入力のものではないので何もしない。
    /// 足すのは読みの一致する文節の末尾だけで、並び・選択・注目は動かさない
    /// （[`bunsetsu::offer`]）。殻は 1 以上が返つたときだけ描き直せばよい。
    pub fn offer(&mut self, yomi: &str, remote: &[(&str, Vec<&str>)]) -> usize {
        if self.phase != Phase::Henkan || self.yomi() != yomi {
            return 0;
        }
        bunsetsu::offer(&mut self.segs, remote)
    }

    /// 次の候補へ（一巡する）。
    pub fn next_candidate(&mut self) -> Act {
        self.step_candidate(1)
    }

    /// 前の候補へ（一巡する）。
    pub fn prev_candidate(&mut self) -> Act {
        self.step_candidate(-1)
    }

    fn step_candidate(&mut self, d: isize) -> Act {
        let Some(seg) = self.segs.get_mut(self.focus) else {
            return Act::Swallow;
        };
        let n = seg.candidates.len();
        if n <= 1 {
            return Act::Swallow;
        }
        let next = (seg.chosen as isize + d).rem_euclid(n as isize) as usize;
        seg.choose(next);
        Act::Update
    }

    /// 候補を番号で選ぶ（候補窓を持つ殻が使ふ）。
    pub fn choose(&mut self, index: usize) -> Act {
        // パターンガードの中では可変借用が取れないので、素直に分岐する。
        match self.segs.get_mut(self.focus) {
            Some(seg) if seg.candidates.len() > index => {
                seg.choose(index);
                Act::Update
            }
            _ => Act::Swallow,
        }
    }

    /// 注目文節の**綴りの代案**（歴史的仮名遣ひの綴り。漢字は含まない・[`crate::tsuzuri`]）。
    ///
    /// 変換中だけ立つ。殻はこれを**普通の候補とは別に**見せる——選んでも確定せず、
    /// [`Self::swap_yomi`] で読みを差し替へて変換し直すからである。
    ///
    /// 区切りが語の途中に入つてゐても（がっ｜こう）拾へるやう、注目文節から後ろへ
    /// [`DAIAN_SPAN`] 文節まで繋いだ読みも見る。長く繋いだ方を先に並べる。
    pub fn daian(&self) -> Vec<String> {
        self.daian_spans().into_iter().map(|(_, d)| d).collect()
    }

    /// 代案と、それが差し替へる文節の終はり（注目文節から `end` 番の手前まで）。
    fn daian_spans(&self) -> Vec<(usize, String)> {
        let mut out: Vec<(usize, String)> = Vec::new();
        if self.phase != Phase::Henkan || self.focus >= self.segs.len() {
            return out;
        }
        let last = (self.focus + DAIAN_SPAN).min(self.segs.len());
        for end in (self.focus + 1..=last).rev() {
            let yomi: String = self.segs[self.focus..end]
                .iter()
                .map(|b| b.yomi.as_str())
                .collect();
            for d in crate::tsuzuri::bunsetsu_daian(&yomi) {
                if !out.iter().any(|(_, x)| *x == d) {
                    out.push((end, d));
                }
            }
        }
        out
    }

    /// 注目文節の読みを綴りの代案 `spelling` へ**差し替へて変換し直す**。確定はしない。
    ///
    /// - 差し替へるのは注目文節の読みだけで、他の文節の読みも選びも動かさない。
    /// - 抱へてゐる読み（[`Self::yomi`]）も差し替へた綴りに揃へる。読みの完全被覆は保たれる。
    /// - [`Self::daian`] に無い綴りは受けない（打つてゐない読みを作らない）。
    /// - 確定した文は核の外に在るので触りやうが無い。
    ///
    /// 前の姿は [`Self::revert_yomi`] で戻せる。
    pub fn swap_yomi(&mut self, spelling: &str) -> Act {
        if self.phase != Phase::Henkan {
            return Act::Swallow;
        }
        let Some(end) = self
            .daian_spans()
            .into_iter()
            .find(|(_, d)| d == spelling)
            .map(|(e, _)| e)
        else {
            return Act::Swallow;
        };
        let Some(seg) = bunsetsu::one(spelling) else {
            return Act::Swallow;
        };
        // 新しい文節だけを文脈で選び直す（他の文節は打ち手が選び直したかもしれないので触らない）
        let mut fresh = vec![seg];
        crate::bunmyaku::erabu(&crate::odoriji::hiraku_bun(&self.context), &mut fresh);
        if self.tategaki {
            fresh.iter_mut().for_each(|s| bunsetsu::fugou_saki(s, true));
        }
        let from: String = self.segs[self.focus..end]
            .iter()
            .map(|b| b.yomi.as_str())
            .collect();
        let before = Swap {
            segs: self.segs.clone(),
            focus: self.focus,
            yomi: self.session.preedit().to_string(),
            from,
        };
        self.segs.splice(self.focus..end, fresh);
        let yomi: String = self.segs.iter().map(|b| b.yomi.as_str()).collect();
        self.set_yomi(&yomi);
        debug_assert!(bunsetsu::coverage_error(self.yomi(), &self.segs).is_none());
        self.swaps.push(before);
        Act::Update
    }

    /// 綴りの代案を**順に送る**（候補窓を持たない物理鍵盤の殻の Shift+↓）。
    ///
    /// 差し替へてゐなければ一つ目の代案へ、差し替へてゐれば元の読みの次の代案へ、
    /// 代案が尽きたら元の読みへ戻る（候補の一巡と同じく、送り続ければ元に戻る）。
    /// 差し替へた後に注目を移してゐたら、その文節の一つ目の代案から始める。
    pub fn cycle_tsuzuri(&mut self) -> Act {
        if self.phase != Phase::Henkan {
            return Act::Swallow;
        }
        let swapped_here = self.swaps.last().is_some_and(|s| s.focus == self.focus);
        if !swapped_here {
            return match self.daian().first().cloned() {
                Some(d) => self.swap_yomi(&d),
                None => Act::Swallow,
            };
        }
        let now = self.segs[self.focus].yomi.clone();
        self.revert_yomi();
        let ds = self.daian();
        match ds.iter().position(|d| *d == now) {
            Some(i) if i + 1 < ds.len() => {
                let next = ds[i + 1].clone();
                self.swap_yomi(&next)
            }
            _ => Act::Update, // 尽きたので元の読みのまま
        }
    }

    /// 綴りの代案で差し替へた読みを戻せるか。
    pub fn can_revert(&self) -> bool {
        self.phase == Phase::Henkan && !self.swaps.is_empty()
    }

    /// 直前の差し替へで替へられた**元の綴り**（注目文節の、差し替へる前の読み）。
    /// 殻は「↶ こんごう」のやうな戻る鍵の名に使ふ。戻せないなら `None`。
    pub fn swapped_from(&self) -> Option<&str> {
        if self.phase != Phase::Henkan {
            return None;
        }
        self.swaps.last().map(|s| s.from.as_str())
    }

    /// 直前の差し替へを取り消し、**元の読みと文節**へ戻す（変換中のまま）。
    /// 差し替への後に区切りを動かしてゐても、差し替へる前の姿へ丸ごと戻る。
    pub fn revert_yomi(&mut self) -> Act {
        if self.phase != Phase::Henkan {
            return Act::Swallow;
        }
        let Some(before) = self.swaps.pop() else {
            return Act::Swallow;
        };
        self.segs = before.segs;
        self.focus = before.focus;
        self.set_yomi(&before.yomi);
        Act::Update
    }

    /// 抱へてゐる読みを置き換へる（変換中の差し替へ用）。
    fn set_yomi(&mut self, yomi: &str) {
        self.session.cancel();
        self.session.insert_kana(yomi);
    }

    /// 注目する文節を右へ。
    pub fn focus_next(&mut self) -> Act {
        if self.phase != Phase::Henkan || self.focus + 1 >= self.segs.len() {
            return Act::Swallow;
        }
        self.focus += 1;
        Act::Update
    }

    /// 注目する文節を左へ。
    pub fn focus_prev(&mut self) -> Act {
        if self.phase != Phase::Henkan || self.focus == 0 {
            return Act::Swallow;
        }
        self.focus -= 1;
        Act::Update
    }

    /// 注目文節を一字**伸ばす**（次の文節から一字貰ふ）。Shift+→。
    pub fn grow_focus(&mut self) -> Act {
        if self.phase != Phase::Henkan {
            return Act::Swallow;
        }
        let Some(seg) = self.segs.get(self.focus) else {
            return Act::Swallow;
        };
        let want = seg.yomi.chars().count() + 1;
        // 次と繋げてから望みの長さで割り直す。割れないなら繋がつたまま（＝最後まで伸びた）。
        if !bunsetsu::merge(&mut self.segs, self.focus) {
            return Act::Swallow;
        }
        bunsetsu::split(&mut self.segs, self.focus, want);
        self.relift_from_focus();
        Act::Update
    }

    /// 注目文節を一字**縮める**（溢れた一字は次の文節へ返す）。Shift+←。
    pub fn shrink_focus(&mut self) -> Act {
        if self.phase != Phase::Henkan {
            return Act::Swallow;
        }
        let Some(seg) = self.segs.get(self.focus) else {
            return Act::Swallow;
        };
        let want = seg.yomi.chars().count().saturating_sub(1);
        if want == 0 {
            return Act::Swallow; // 空の文節は作らない
        }
        let had_next = self.focus + 1 < self.segs.len();
        if !bunsetsu::split(&mut self.segs, self.focus, want) {
            return Act::Swallow;
        }
        if had_next {
            // 溢れた一字を、もともと次に在つた文節へ返す
            bunsetsu::merge(&mut self.segs, self.focus + 1);
        }
        self.relift_from_focus();
        Act::Update
    }

    /// 一字消す。**変換中は消さず、変換を解いて仮名へ戻す**
    /// ——選び直しの途中で一字失ふ事故を作らないため。
    pub fn backspace(&mut self) -> Act {
        match self.phase {
            Phase::Kana => {
                if self.session.backspace() {
                    Act::Update
                } else {
                    // 確定した文の側が消える。控へは一字縮める
                    self.mae.pop();
                    Act::Cancel
                }
            }
            Phase::Henkan => self.unconvert(),
        }
    }

    /// 変換を解いて仮名の段へ戻す。読みは [`Session`] が保つてゐるので消えない。
    pub fn unconvert(&mut self) -> Act {
        if self.phase != Phase::Henkan {
            return Act::Swallow;
        }
        self.segs.clear();
        self.focus = 0;
        self.phase = Phase::Kana;
        self.swaps.clear();
        Act::Update
    }

    /// Esc —— 変換中なら**一段戻す**、仮名の段なら捨てる。
    pub fn cancel(&mut self) -> Act {
        if self.phase == Phase::Henkan {
            return self.unconvert();
        }
        self.session.cancel();
        Act::Cancel
    }

    /// Enter —— 確定。**旧字体はここで機械が定める。**
    pub fn commit(&mut self) -> Act {
        match self.phase {
            Phase::Kana => match self.session.commit() {
                KeyAction::Commit(t) => self.watasu(Act::Commit(t)),
                _ => Act::Cancel,
            },
            Phase::Henkan => {
                let text = self.take_commit();
                self.watasu(Act::Commit(text))
            }
        }
    }

    // ── 覚え（打ち手が選び直した変換） ─────────────────────────

    /// 仕舞つておいた覚えを渡す（殻が起きたとき）。形は [`Oboe::to_tsv`]。
    pub fn load_oboe(&mut self, tsv: &str) {
        self.oboe = Oboe::from_tsv(tsv);
        self.oboe_dirty = false;
    }

    /// 覚えを仕舞ふ形で（殻はこれを自分の入れ物にだけ書く。外へは送らない）。
    pub fn oboe_tsv(&self) -> String {
        self.oboe.to_tsv()
    }

    /// 覚えてゐる対の数。
    pub fn oboe_count(&self) -> usize {
        self.oboe.len()
    }

    /// 覚えが変はつたか（読むと降りる）。殻は立つてゐたら仕舞ひ直す。
    pub fn take_oboe_dirty(&mut self) -> bool {
        std::mem::take(&mut self.oboe_dirty)
    }

    /// 書く先が矢立自身の**縱書きの紙**なら立てる。くの字點で書いた形（いろ〳〵）を、開いた形より先に出す。
    /// ほかのアプリの欄は橫書きかも知れず、くの字點は橫では形が崩れるので、既定は立てない。
    pub fn set_tategaki(&mut self, on: bool) {
        self.tategaki = on;
    }

    /// この欄では覚えない（パスワード欄・覚えるなと言はれた欄）。
    /// 覚えたことを使ふのも止める——秘密の欄で候補の並びから前の入力が透けないやうに。
    pub fn set_learning(&mut self, on: bool) {
        self.no_learning = !on;
        if !on {
            self.mae.clear();
        }
    }

    /// 注目文節で選んでゐる表記を覚えから**忘れる**（覚えてゐなければ何もしない）。
    /// 並びはそのまま（次の変換から効く）。物理鍵盤の殻の Shift+Delete。
    pub fn forget_chosen(&mut self) -> Act {
        self.forget_candidate(self.chosen())
    }

    /// 注目文節の `index` 番の候補を覚えから忘れる（候補窓で長押しした語を外す殻が使ふ）。
    pub fn forget_candidate(&mut self, index: usize) -> Act {
        let Some(seg) = self.segs.get(self.focus) else {
            return Act::Swallow;
        };
        let Some(c) = seg.candidates.get(index) else {
            return Act::Swallow;
        };
        let (yomi, surface) = (seg.yomi.clone(), c.surface.clone());
        if !self.oboe.forget(&yomi, &surface) {
            return Act::Swallow;
        }
        self.oboe_dirty = true;
        // 確定のときにまた覚え直さないやう、選んでゐる表記を既定と見なす
        let now = seg.surface().to_string();
        if let Some(d) = self.defaults.get_mut(self.focus) {
            *d = now;
        }
        Act::Update
    }

    /// 注目文節で選んでゐる表記を覚えてゐるか（殻が「忘れる」鍵を出すかの手掛かり）。
    pub fn chosen_is_learned(&self) -> bool {
        self.candidate_is_learned(self.chosen())
    }

    /// 注目文節の `index` 番の候補を覚えてゐるか。
    pub fn candidate_is_learned(&self, index: usize) -> bool {
        self.segs.get(self.focus).is_some_and(|s| {
            s.candidates
                .get(index)
                .is_some_and(|c| self.oboe.knows(&s.yomi, &c.surface))
        })
    }

    /// 覚えを全部忘れる。
    pub fn clear_oboe(&mut self) {
        if !self.oboe.is_empty() {
            self.oboe.clear();
            self.oboe_dirty = true;
        }
    }

    /// `segs[from..to]` へ覚えを当て、既定の表記を控へ直す。
    fn relift(&mut self, from: usize, to: usize) {
        self.defaults.resize(self.segs.len(), String::new());
        for i in from..to.min(self.segs.len()) {
            if self.tategaki {
                bunsetsu::fugou_saki(&mut self.segs[i], true);
            }
            if !self.no_learning {
                self.oboe.lift(&mut self.segs[i]);
            }
            self.defaults[i] = self.segs[i].surface().to_string();
        }
    }

    /// 区切りを動かした後 — 注目文節とその後ろを当て直す（前の文節は動いてゐない）。
    fn relift_from_focus(&mut self) {
        self.defaults.truncate(self.focus);
        self.relift(self.focus, self.segs.len());
    }

    /// 確定の直前 — 打ち手が既定と違ふ表記を選んだ文節を覚える。
    /// 覚えてゐた表記をそのまま使つたときは、新しさだけ更新する。
    fn remember(&mut self) {
        if self.no_learning {
            return;
        }
        for (i, seg) in self.segs.iter().enumerate() {
            let surface = seg.surface();
            let picked = self.defaults.get(i).is_some_and(|d| d != surface);
            if picked || self.oboe.knows(&seg.yomi, surface) {
                self.oboe.learn(&seg.yomi, surface);
                self.oboe_dirty = true;
            }
        }
    }

    /// 入力欄が替はつた等で全部捨てる。
    pub fn reset(&mut self) {
        self.swaps.clear();
        self.segs.clear();
        self.focus = 0;
        self.phase = Phase::Kana;
        self.session.cancel();
        self.mae.clear();
    }

    /// 変換中の文節を確定文へ畳み、Kana 段へ戻す。
    fn take_commit(&mut self) -> String {
        self.remember();
        let text = bunsetsu::commit(&self.segs);
        self.swaps.clear();
        self.segs.clear();
        self.defaults.clear();
        self.focus = 0;
        self.phase = Phase::Kana;
        self.session.cancel();
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 氣配は確定した文の続きを見る() {
        use crate::kehai::{field, field_after};
        let mut h = Henkan::new();
        assert_eq!(h.field().peak, field(None).peak);
        h.insert_kana("やま");
        assert_eq!(h.field().ink, field_after("やま").ink);
        h.convert();
        let Act::Commit(t) = h.commit() else {
            panic!("確定しない")
        };
        assert_eq!(h.field().ink, field_after(&t).ink);
        assert_ne!(h.field().ink, field(None).ink);
        h.reset();
        assert_eq!(h.field().ink, field(None).ink, "欄が替はれば文の頭から");
        // 覚えない欄では控へない
        h.set_learning(false);
        h.insert_kana("やま");
        h.commit();
        assert_eq!(h.field().ink, field(None).ink);
    }

    /// 原器で打つ（`docs/ime/layout.md` §1 の打鍵列）。
    fn typed(keys: &str) -> Henkan {
        let mut h = Henkan::new();
        for c in keys.chars() {
            h.key(c);
        }
        h
    }

    /// けふはよきてんきなり
    const HARE: &str = "udg^yo2^^ot^4";

    #[test]
    fn 仮名の段では従来どほり仮名が積まれる() {
        let h = typed(HARE);
        assert_eq!(h.phase(), Phase::Kana);
        assert_eq!(h.preedit(), "けふはよきてんきなり");
        assert!(h.is_composing());
        assert!(h.candidates().is_empty(), "未変換に候補は無い");
    }

    /// 原器の第二面の踊り字（`^:` ＝ゝ・`^l` ＝〳〵・`^k` ＝〴〵、`b` で ゞ）を読みへ積んで変換する
    /// （Windows・Android の外付け鍵盤・macOS・web の殻が同じ核を通る）。硝子の鍵盤は insert_kana で同じ字を積む。
    #[test]
    fn 原器の踊り字は読みへ積まれて変換される() {
        for (keys, yomi, want) in [
            ("y^:^1", "こゝろ", "心"),
            ("9^1^l", "いろ〳〵", "色々"),
            ("f1^k", "ひと〴〵", "人々"),
        ] {
            let mut h = typed(keys);
            assert_eq!(h.preedit(), yomi, "{keys}");
            h.convert();
            let cs: Vec<String> = h.candidates().iter().map(|c| c.surface.clone()).collect();
            assert!(cs.iter().any(|c| c.contains(want)), "{yomi} → {cs:?}");
        }
        assert_eq!(typed("y^:b").preedit(), "こゞ", "濁点の後置で ゞ");
        let mut g = Henkan::new();
        for k in ["こ", "ゝ", "ろ"] {
            g.insert_kana(k);
        }
        assert_eq!(g.preedit(), "こゝろ", "硝子の鍵盤（insert_kana）でも同じ");
    }

    #[test]
    fn 空のときの変換は何も起こさない() {
        let mut h = Henkan::new();
        assert_eq!(h.convert(), Act::Swallow);
        assert_eq!(h.phase(), Phase::Kana);
    }

    #[test]
    fn 変換すると文節に分かれる() {
        let mut h = typed(HARE);
        assert_eq!(h.convert(), Act::Update);
        assert_eq!(h.phase(), Phase::Henkan);
        assert_eq!(
            bunsetsu::yomi_list(h.segments()),
            ["けふは", "よき", "てんきなり"]
        );
        assert_eq!(h.focus(), 0, "注目は先頭から始まる");
    }

    /// **この module の出口条件**（roadmap M2 の決定的な側）。
    #[test]
    fn 確定で漢字と旧字が定まる() {
        let mut h = typed(HARE);
        h.convert();
        assert_eq!(h.commit(), Act::Commit("今日は良き天氣なり".to_string()));
        assert!(!h.is_composing(), "確定したら未確定は空く");
        assert_eq!(h.phase(), Phase::Kana);
    }

    #[test]
    fn 候補を並べてゐる間は新字体のまま() {
        let mut h = typed(HARE);
        h.convert();
        assert!(
            !h.preedit().contains('氣'),
            "旧字は確定の瞬間だけ。辞書は新字体で持つ"
        );
    }

    #[test]
    fn 変換中の空白は次の候補へ送る() {
        let mut h = typed(HARE);
        h.convert();
        let first = h.preedit();
        assert!(h.candidates().len() > 1, "「けふは」には控へがある");
        assert_eq!(h.convert(), Act::Update);
        assert_ne!(h.preedit(), first, "候補が送られてゐる");
        assert_eq!(h.chosen(), 1);
    }

    #[test]
    fn 候補は一巡する() {
        let mut h = typed(HARE);
        h.convert();
        let n = h.candidates().len();
        let first = h.preedit();
        for _ in 0..n {
            h.next_candidate();
        }
        assert_eq!(h.preedit(), first, "一巡して戻る");
        h.prev_candidate();
        h.next_candidate();
        assert_eq!(h.preedit(), first, "前後は打ち消し合ふ");
    }

    #[test]
    fn 仮名のままの控へが必ず在る() {
        let mut h = typed(HARE);
        h.convert();
        assert!(
            h.candidates().iter().any(|c| c.surface == "けふは"),
            "全部仮名で書く道が残つてゐること"
        );
    }

    #[test]
    fn 取り消しは一段だけ戻し読みを失はない() {
        let mut h = typed(HARE);
        h.convert();
        assert_eq!(h.cancel(), Act::Update);
        assert_eq!(h.phase(), Phase::Kana);
        assert_eq!(h.preedit(), "けふはよきてんきなり", "読みは残つてゐる");
        // もう一度で本当に捨てる
        assert_eq!(h.cancel(), Act::Cancel);
        assert!(!h.is_composing());
    }

    #[test]
    fn 変換中の一字消しは消さずに解く() {
        let mut h = typed(HARE);
        h.convert();
        assert_eq!(h.backspace(), Act::Update);
        assert_eq!(h.phase(), Phase::Kana);
        assert_eq!(
            h.preedit(),
            "けふはよきてんきなり",
            "選び直しの途中で一字失はない"
        );
    }

    #[test]
    fn 注目文節を移せる() {
        let mut h = typed(HARE);
        h.convert();
        assert_eq!(h.focus_prev(), Act::Swallow, "先頭より左は無い");
        assert_eq!(h.focus_next(), Act::Update);
        assert_eq!(h.focus(), 1);
        h.focus_next();
        assert_eq!(h.focus(), 2);
        assert_eq!(h.focus_next(), Act::Swallow, "末尾より右は無い");
    }

    #[test]
    fn 注目文節の候補だけが替はる() {
        let mut h = typed(HARE);
        h.convert();
        h.focus_next(); // 「よき」
        let head = h.segments()[0].surface().to_string();
        h.next_candidate();
        assert_eq!(h.segments()[0].surface(), head, "先頭の文節は動かない");
    }

    #[test]
    fn 区切りを縮めても読みは失はれない() {
        let mut h = typed(HARE);
        h.convert();
        assert_eq!(h.shrink_focus(), Act::Update);
        assert_eq!(h.segments()[0].yomi.chars().count(), 2, "けふは → けふ");
        assert_eq!(
            bunsetsu::yomi_list(h.segments()).concat(),
            "けふはよきてんきなり",
            "読みの完全被覆は区切り修正でも崩れない"
        );
    }

    #[test]
    fn 区切りを伸ばしても読みは失はれない() {
        let mut h = typed(HARE);
        h.convert();
        assert_eq!(h.grow_focus(), Act::Update);
        assert_eq!(h.segments()[0].yomi.chars().count(), 4, "けふは → けふはよ");
        assert_eq!(
            bunsetsu::yomi_list(h.segments()).concat(),
            "けふはよきてんきなり"
        );
    }

    #[test]
    fn 末尾の文節は伸ばせない() {
        let mut h = typed(HARE);
        h.convert();
        h.focus_next();
        h.focus_next();
        assert_eq!(h.grow_focus(), Act::Swallow, "貰ふ先が無い");
    }

    #[test]
    fn 変換中の打鍵は確定してから次を積む() {
        let mut h = typed(HARE);
        h.convert();
        // 「あ」を打つ
        let act = h.key('0');
        assert_eq!(act, Act::CommitThenUpdate("今日は良き天氣なり".to_string()));
        assert_eq!(h.phase(), Phase::Kana);
        assert_eq!(h.preedit(), "あ", "打つた字は捨てない");
    }

    #[test]
    fn 注目文節の範囲が取れる() {
        let mut h = typed(HARE);
        h.convert();
        let (start, len) = h.focus_range();
        assert_eq!(start, 0);
        assert_eq!(len, h.segments()[0].surface().chars().count());
        h.focus_next();
        let (start2, _) = h.focus_range();
        assert_eq!(start2, h.segments()[0].surface().chars().count());
    }

    #[test]
    fn 未確定が無いとき原器外の鍵は素通しする() {
        let mut h = Henkan::new();
        assert!(!h.wants_key('z'));
        assert_eq!(h.key('z'), Act::Passthrough);
    }

    #[test]
    fn 変換中は原器外の鍵も受ける() {
        let mut h = typed(HARE);
        h.convert();
        assert!(h.wants_key('z'), "確定・取消の機会を殻に残す");
    }

    #[test]
    fn 仮名のまま確定すれば旧字だけが掛かる() {
        let mut h = typed(HARE);
        assert_eq!(h.commit(), Act::Commit("けふはよきてんきなり".to_string()));
    }

    /// 硝子の鍵盤は仮名を直に積む（原器の写像を経ない）。
    #[test]
    fn 硝子から仮名を直に積める() {
        let mut h = Henkan::new();
        for kana in ["け", "ふ", "は", "よ", "き", "て", "ん", "き", "な", "り"] {
            assert_eq!(h.insert_kana(kana), Act::Update);
        }
        assert_eq!(h.preedit(), "けふはよきてんきなり");
        h.convert();
        assert_eq!(h.commit(), Act::Commit("今日は良き天氣なり".to_string()));
    }

    #[test]
    fn 硝子の仮名も変換中なら先に確定させる() {
        let mut h = typed(HARE);
        h.convert();
        let act = h.insert_kana("あ");
        assert_eq!(act, Act::CommitThenUpdate("今日は良き天氣なり".to_string()));
        assert_eq!(h.preedit(), "あ");
    }

    #[test]
    fn 空の仮名は何も起こさない() {
        let mut h = Henkan::new();
        assert_eq!(h.insert_kana(""), Act::Swallow);
        assert!(!h.is_composing());
    }

    /// 硝子には前置シフトが無い。物理鍵盤で立てたシフトを持ち越さない。
    #[test]
    fn 硝子の仮名は前置シフトを降ろす() {
        let mut h = Henkan::new();
        h.key('^');
        assert!(h.is_shifted());
        h.insert_kana("さ");
        assert!(!h.is_shifted(), "硝子へ移つたらシフトは降りる");
        assert_eq!(h.preedit(), "さ");
    }

    #[test]
    fn 片付けで段も文節も戻る() {
        let mut h = typed(HARE);
        h.convert();
        h.reset();
        assert_eq!(h.phase(), Phase::Kana);
        assert!(!h.is_composing());
        assert!(h.segments().is_empty());
    }

    #[test]
    fn 遠くの候補は今の入力にだけ足す() {
        let mut h = Henkan::new();
        h.insert_kana("けふはよきてんきなり");
        // 変換前（Kana 段）には足さない
        assert_eq!(
            h.offer("けふはよきてんきなり", &[("けふは", vec!["京は"])]),
            0
        );
        h.convert();
        let focus = h.focus();
        let chosen = h.chosen();
        let preedit = h.preedit();
        // 要求を出した後に入力が変はつてゐたら足さない
        assert_eq!(h.offer("けふは", &[("けふは", vec!["京は"])]), 0);
        assert_eq!(
            h.offer("けふはよきてんきなり", &[("けふは", vec!["京は"])]),
            1
        );
        assert_eq!(h.candidates().last().unwrap().surface, "京は");
        assert_eq!(
            (h.focus(), h.chosen(), h.preedit()),
            (focus, chosen, preedit)
        );
        // 足した候補も選べて、確定で旧字が定まる
        let last = h.candidates().len() - 1;
        h.choose(last);
        assert_eq!(h.commit(), Act::Commit("京は良き天氣なり".into()));
    }

    fn kana(yomi: &str) -> Henkan {
        let mut h = Henkan::new();
        h.insert_kana(yomi);
        h
    }

    /// 読みを変換し、注目文節で `surface` を選んで確定する（打ち手の選び直し）。
    fn pick(h: &mut Henkan, yomi: &str, surface: &str) -> String {
        h.insert_kana(yomi);
        h.convert();
        let i = h
            .candidates()
            .iter()
            .position(|c| c.surface == surface)
            .unwrap_or_else(|| panic!("{surface} が候補に無い"));
        h.choose(i);
        match h.commit() {
            Act::Commit(t) => t,
            a => panic!("{a:?}"),
        }
    }

    #[test]
    fn 選び直した語を覚えて次から上に出す() {
        let mut h = Henkan::new();
        h.insert_kana("きしや");
        h.convert();
        assert_eq!(h.preedit(), "汽車", "覚えの無い既定");
        h.cancel();
        h.cancel();
        assert_eq!(pick(&mut h, "きしや", "記者"), "記者");
        assert!(h.take_oboe_dirty(), "殻に仕舞はせる合図が立つ");
        assert!(!h.take_oboe_dirty(), "読めば降りる");
        h.insert_kana("きしや");
        h.convert();
        assert_eq!(h.preedit(), "記者", "次からは覚えた方が既定");
        assert_eq!(h.candidates()[0].surface, "記者", "候補の頭に来る");
        assert!(h.chosen_is_learned());
    }

    /// 竝の字で打つた外來語は小書きの形（キャベツ）が先に立ち、竝の字の形（キヤベツ）も候補に在つて、選べば覺える。
    #[test]
    #[cfg(feature = "gendai")]
    fn 竝の字の片假名を選べば覺える() {
        let mut h = Henkan::new();
        h.insert_kana("きやべつ");
        h.convert();
        assert_eq!(h.preedit(), "キャベツ");
        h.cancel();
        h.cancel();
        assert_eq!(pick(&mut h, "きやべつ", "キヤベツ"), "キヤベツ");
        for (y, want) in [("きやべつ", "キヤベツ"), ("きやべつを", "キヤベツを")]
        {
            h.insert_kana(y);
            assert!(h.preedit().starts_with("きやべつ"), "打つた平假名は其の儘");
            h.convert();
            assert_eq!(h.preedit(), want, "次からは選んだ形");
            h.cancel();
            h.cancel();
            h.cancel();
        }
    }

    #[test]
    fn 既定のまま確定しても覚えない() {
        let mut h = kana("きしや");
        h.convert();
        h.commit();
        assert_eq!(h.oboe_count(), 0);
        assert!(!h.take_oboe_dirty());
    }

    #[test]
    fn 覚えは読みと字だけで文を持たない() {
        let mut h = Henkan::new();
        h.set_context("秘密の前の文");
        pick(&mut h, "きしや", "記者");
        let tsv = h.oboe_tsv();
        assert!(tsv.contains("きしや\t記者"), "{tsv}");
        assert!(!tsv.contains("秘密"), "前の文は仕舞はない: {tsv}");
    }

    #[test]
    fn 覚えない欄では覚えず使ひもしない() {
        let mut h = Henkan::new();
        pick(&mut h, "きしや", "記者");
        h.set_learning(false);
        h.insert_kana("きしや");
        h.convert();
        assert_eq!(h.preedit(), "汽車", "秘密の欄では覚えを使はない");
        h.cancel();
        h.cancel();
        let n = h.oboe_count();
        pick(&mut h, "きしや", "汽車");
        pick(&mut h, "かう", "香");
        assert_eq!(h.oboe_count(), n, "覚えない");
    }

    #[test]
    fn 覚えを仕舞つて別の核へ渡せる() {
        let mut a = Henkan::new();
        pick(&mut a, "きしや", "記者");
        let mut b = Henkan::new();
        b.load_oboe(&a.oboe_tsv());
        b.insert_kana("きしや");
        b.convert();
        assert_eq!(b.preedit(), "記者");
    }

    #[test]
    fn 忘れる手段がある() {
        let mut h = Henkan::new();
        pick(&mut h, "きしや", "記者");
        h.take_oboe_dirty();
        h.insert_kana("きしや");
        h.convert();
        assert_eq!(h.forget_chosen(), Act::Update);
        assert!(h.take_oboe_dirty());
        assert!(!h.chosen_is_learned());
        h.commit();
        assert_eq!(h.oboe_count(), 0, "忘れた直後の確定で覚え直さない");
        h.insert_kana("きしや");
        h.convert();
        assert_eq!(h.preedit(), "汽車", "元の既定へ戻る");
        assert_eq!(
            h.forget_chosen(),
            Act::Swallow,
            "覚えてゐなければ何もしない"
        );
        h.cancel();
        h.cancel();
        pick(&mut h, "きしや", "記者");
        h.clear_oboe();
        assert_eq!(h.oboe_count(), 0);
    }

    #[test]
    fn 覚えても現代仮名遣ひの読みから漢字へ届く道は開かない() {
        // 覚えは候補を並べ替へるだけ。現代仮名遣ひの読みの帳面を作つても、候補に無い字は上がらない
        let mut h = Henkan::new();
        h.load_oboe(
            "# yatate oboe v1\nこんごう\t金剛\t9\t1\nがっこう\t学校\t9\t2\nこんごう\t勝手な字\t9\t3\n",
        );
        // 歴史的仮名遣ひの読みで本当に選び直して覚えても、現代仮名遣ひの読みには効かない
        h.insert_kana("こむがう");
        h.convert();
        h.commit();
        let is_kanji = |s: &str| s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
        for yomi in ["こんごう", "がっこう"] {
            h.insert_kana(yomi);
            h.convert();
            let cs: Vec<String> = h.candidates().iter().map(|c| c.surface.clone()).collect();
            assert!(
                !cs.iter().any(|c| is_kanji(c)),
                "{yomi} は覚えがあつても漢字に届かない: {cs:?}"
            );
            h.cancel();
            h.cancel();
        }
    }

    #[test]
    fn 区切りを動かした文節にも覚えが効く() {
        let mut h = Henkan::new();
        pick(&mut h, "きしや", "記者");
        h.insert_kana("きしやのちから");
        h.convert();
        assert_eq!(
            h.segments()[0].surface(),
            "記者の",
            "頭の語の覚えが助詞の付いた文節に効く"
        );
        h.cancel();
        h.cancel();
        h.insert_kana("きしやの");
        h.convert();
        h.shrink_focus();
        assert_eq!(h.segments()[0].yomi, "きしや");
        assert_eq!(
            h.segments()[0].surface(),
            "記者",
            "縮めた文節の読みで当たる"
        );
    }

    #[test]
    fn 綴りの代案は変換中の注目文節にだけ立つ() {
        let mut h = kana("こんごう");
        assert!(h.daian().is_empty(), "仮名の段では立たない");
        assert_eq!(h.swap_yomi("こむがう"), Act::Swallow);
        h.convert();
        assert!(h.daian().iter().any(|d| d == "こむがう"), "{:?}", h.daian());
        assert!(
            !h.candidates().iter().any(|c| c.surface == "こむがう"),
            "代案は普通の候補に混ぜない"
        );
    }

    #[test]
    fn 代案を選ぶと確定せずに読みを差し替へて変換し直す() {
        let mut h = kana("こんごう");
        h.convert();
        assert_eq!(h.swap_yomi("こむがう"), Act::Update, "確定ではなく描き直し");
        assert_eq!(h.phase(), Phase::Henkan, "変換中のまま");
        assert_eq!(h.yomi(), "こむがう", "抱へてゐる読みも揃ふ");
        assert_eq!(h.preedit(), "金剛");
        assert!(h.daian().is_empty(), "もう歴史的仮名遣ひ");
        assert!(bunsetsu::coverage_error(h.yomi(), h.segments()).is_none());
        assert_eq!(h.commit(), Act::Commit("金剛".to_string()));
    }

    #[test]
    fn 差し替へは取り消しで元の読みへ戻る() {
        let mut h = kana("こんごう");
        h.convert();
        let before = h.preedit();
        assert!(!h.can_revert());
        assert_eq!(h.swapped_from(), None);
        h.swap_yomi("こむがう");
        assert!(h.can_revert());
        assert_eq!(h.swapped_from(), Some("こんごう"), "戻る鍵の名");
        assert_eq!(h.revert_yomi(), Act::Update);
        assert_eq!(h.yomi(), "こんごう");
        assert_eq!(h.preedit(), before);
        assert_eq!(h.phase(), Phase::Henkan);
        assert!(!h.can_revert());
        assert_eq!(h.revert_yomi(), Act::Swallow, "戻す物が無ければ何もしない");
    }

    #[test]
    fn 差し替へは注目文節だけに効く() {
        let mut h = kana("こんごうのちから");
        h.convert();
        assert_eq!(h.segments().len(), 2);
        // 後ろの文節を選び直しておく
        h.focus_next();
        h.next_candidate();
        let tail = (h.segments()[1].yomi.clone(), h.segments()[1].chosen);
        h.focus_prev();
        assert!(
            h.daian().iter().any(|d| d == "こむがうの"),
            "{:?}",
            h.daian()
        );
        h.swap_yomi("こむがうの");
        assert_eq!(h.swapped_from(), Some("こんごうの"));
        assert_eq!(h.yomi(), "こむがうのちから");
        assert_eq!(h.segments()[0].surface(), "金剛の");
        assert_eq!(
            (h.segments()[1].yomi.clone(), h.segments()[1].chosen),
            tail,
            "他の文節の読みも選びも動かない"
        );
        h.revert_yomi();
        assert_eq!(h.yomi(), "こんごうのちから");
        assert_eq!(h.segments()[1].chosen, tail.1);
    }

    #[test]
    fn 現代仮名遣ひの読みは代案を選んで初めて漢字に届く() {
        for (yomi, spelling, kanji) in [
            ("こんごう", "こむがう", "金剛"),
            ("がっこう", "がくかう", "学校"),
        ] {
            let mut h = kana(yomi);
            h.convert();
            let k = crate::kyuji::to_kyuji(kanji);
            let has = |h: &Henkan| {
                h.candidates()
                    .iter()
                    .any(|c| crate::kyuji::to_kyuji(&c.surface) == k)
            };
            assert!(!has(&h), "{yomi} のままでは {kanji} に届かない");
            assert_eq!(
                h.swap_yomi(spelling),
                Act::Update,
                "{yomi}: {:?}",
                h.daian()
            );
            assert!(
                has(&h),
                "{spelling} で {kanji} に届く: {:?}",
                h.candidates()
                    .iter()
                    .map(|c| &c.surface)
                    .collect::<Vec<_>>()
            );
        }
    }

    /// 候補窓の無い物理鍵盤（Windows・macOS・外付け鍵盤）の道 — Shift+↓ を押して代案を送る。
    #[test]
    fn 物理鍵盤は代案を送つて漢字に届く() {
        for (yomi, spelling, kanji) in [
            ("こんごう", "こむがう", "金剛"),
            ("がっこう", "がくかう", "學校"),
        ] {
            let mut h = kana(yomi);
            h.convert();
            let n = h.daian().len();
            let mut hit = false;
            for _ in 0..n {
                h.cycle_tsuzuri();
                if h.yomi() == spelling {
                    hit = true;
                    break;
                }
            }
            assert!(hit, "{yomi}: Shift+↓ で {spelling} まで送れる");
            let k = crate::kyuji::to_kyuji(kanji);
            let i = h
                .candidates()
                .iter()
                .position(|c| crate::kyuji::to_kyuji(&c.surface) == k)
                .expect(kanji);
            h.choose(i);
            assert_eq!(h.commit(), Act::Commit(k), "{yomi}");
        }
    }

    #[test]
    fn 代案に無い綴りへは差し替へない() {
        let mut h = kana("こんごう");
        h.convert();
        assert_eq!(
            h.swap_yomi("ちから"),
            Act::Swallow,
            "打つてゐない読みを作らない"
        );
        assert_eq!(h.yomi(), "こんごう");
    }

    #[test]
    fn 確定した文には差し替へが及ばない() {
        let mut h = kana("こんごう");
        h.convert();
        h.swap_yomi("こむがう");
        // 変換中に次の仮名を積む → いまの形で確定し、新しい未確定が立つ
        assert_eq!(
            h.insert_kana("の"),
            Act::CommitThenUpdate("金剛".to_string())
        );
        assert_eq!(h.yomi(), "の");
        assert!(!h.can_revert(), "確定した後は戻せない");
        assert_eq!(h.revert_yomi(), Act::Swallow);
        h.convert();
        assert_eq!(
            h.revert_yomi(),
            Act::Swallow,
            "前の入力の差し替へは残らない"
        );
        assert_eq!(h.yomi(), "の");
    }

    #[test]
    fn 変換を解くと差し替へた綴りで仮名へ戻る() {
        let mut h = kana("こんごう");
        h.convert();
        h.swap_yomi("こむがう");
        h.unconvert();
        assert_eq!(h.preedit(), "こむがう", "選んだ綴りは失はない");
        h.convert();
        assert!(!h.can_revert(), "解いたら取り消しの記録は空く");
    }

    #[test]
    fn 代案を送り続けると元の読みへ一巡する() {
        let mut h = kana("こう");
        h.convert();
        let ds = h.daian();
        assert!(ds.len() >= 2, "{ds:?}");
        let mut seen = Vec::new();
        for _ in 0..=ds.len() {
            assert_eq!(h.cycle_tsuzuri(), Act::Update);
            seen.push(h.yomi().to_string());
        }
        let mut want = ds.clone();
        want.push("こう".to_string());
        assert_eq!(seen, want, "尽きたら元へ");
        assert!(!h.can_revert(), "元へ戻つたら戻す物は無い");
        assert_eq!(h.cycle_tsuzuri(), Act::Update);
        assert_eq!(h.yomi(), ds[0], "また一つ目から");
    }

    #[test]
    fn 代案の無い文節では送らない() {
        let mut h = kana("ちから");
        h.convert();
        assert_eq!(h.cycle_tsuzuri(), Act::Swallow);
        assert_eq!(
            kana("こう").cycle_tsuzuri(),
            Act::Swallow,
            "仮名の段では送らない"
        );
    }

    #[test]
    fn 濁點の鍵は打ちかけの末尾だけを替へる() {
        let mut h = Henkan::new();
        assert_eq!(h.nigori(), Act::Swallow, "打ちかけが無い");
        h.insert_kana("あさか");
        assert_eq!(h.nigori(), Act::Update);
        assert_eq!(h.preedit(), "あさが");
        h.nigori();
        assert_eq!(h.preedit(), "あさか");
        h.insert_kana("な");
        assert_eq!(h.nigori(), Act::Swallow, "な は濁らない");
        assert_eq!(h.preedit(), "あさかな");
        h.backspace();
        h.convert();
        let mae = h.preedit();
        assert_eq!(h.nigori(), Act::Swallow, "變換中は觸らない");
        assert_eq!(h.preedit(), mae);
    }
}
