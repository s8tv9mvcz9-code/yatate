//! 矢立の web 殻 — 核を wasm へ載せ、**素の C ABI** で JS へ出す。
//!
//! ## wasm-bindgen を使はない
//!
//! 核の入出力は「文字を入れる／文字列を貰ふ」だけである。
//! それだけなら `extern "C"` で足り、道具立ては **cargo だけ**で済む
//! （`wasm-pack` も `npm` も要らない）。CI は ubuntu（課金 1 倍）のまま増えない。
//! 殻がまた一つ増えても核は一つ、といふ `docs/ime/cross-platform.md` の骨格も崩れない。
//!
//! ## 文字列の渡し方
//!
//! wasm の線形メモリを JS と共有する。手順は二段だけである:
//!
//! ```text
//!   JS → wasm : yatate_alloc(len) で場所を貰ひ、UTF-8 を書き込んで渡す
//!   wasm → JS : 関数は長さを返す。中身は yatate_out_ptr() の先に UTF-8 で置いてある
//! ```
//!
//! 戻り値の文字列は**次の呼び出しまで**有効である（殻が持つ一枚の帯を使ひ回す）。
//!
//! ## 鍵は `code` で取る
//!
//! `KeyboardEvent` には `key`（出る文字）と `code`（物理位置）があり、**`code` を使ふ**。
//! 原器は指の位置の地図だからで、`key` を見ると JIS と US で意味の入れ替はる三鍵
//! （さ・し・前置シフト）が壊れる。とりわけ「し」は刻印も物理位置も同じなので、
//! 気づかぬまま「さ」が出る——例外も警告も出ない。
//!
//! 位置の地図は**核が持つ**（`yatate_core::kagi`）。Windows の殻も同じ地図に従ふので、
//! 一手で二つの殻の誤爆を同時に殺せる。ここに写しは置かない。

use std::slice;
use std::str;

use yatate_core::genki::{FIRST_PLANE, SECOND_PLANE, SHIFT};
use yatate_core::gojuon::{self, Deflect};
use yatate_core::henkan::naoshi::Naoshi;
use yatate_core::henkan::teian::Teian;
use yatate_core::henkan::{Act, Henkan, Phase};
use yatate_core::iro;
use yatate_core::kagi;
use yatate_core::kehai::KeyId;
use yatate_core::{onaji, sakubun, seiji, yakumono, yurai};

/// 正字正かなで書く（文體は其の儘）。平假名の促音・拗音は竝の字、一語の中の重なりは踊り字。
/// web の紙は縱書きなので、くの字點も使ふ。文と直した所の一覽が食ひ違はないやうに、入口は此處一つにする。
fn seikana(text: &str) -> sakubun::Sakubun {
    use sakubun::{Buntai, Hyouki};
    sakubun::kaku(text, Buntai::Mama, Hyouki::Seiji { ookaki: true }, true)
}

/// 一つの入力欄ぶんの状態。JS は不透明な手綱として持つ。
///
/// 仮名も変換も核の [`Henkan`] が持つ。iOS（`apple/`）・Android（`android/rust`）と
/// **同じ状態機械**なので、同じ読みからは同じ候補・同じ確定が出る。
#[derive(Default)]
pub struct Shell {
    henkan: Henkan,
    /// 直前に確定した文字列。[`yatate_committed`] で取りに来る。
    committed: String,
    /// 直前に並べた、打つてゐる間の候補（番号で採る）。
    teian: Vec<Teian>,
    /// 直前に並べた、打つてゐる間の綴りの代案。
    daian: Vec<(usize, String)>,
    /// 直前の呼び出しが書いた文字列。JS が `out_ptr`/`out_len` で読む。
    out: String,
}

impl Shell {
    fn put(&mut self, s: String) -> usize {
        self.out = s;
        self.out.len()
    }

    /// 核の指示を合図へ落とし、確定文字列を控へる。
    fn absorb(&mut self, act: Act) -> i32 {
        match act {
            Act::Passthrough => ACT_PASSTHROUGH,
            Act::Update => ACT_UPDATE,
            Act::Swallow => ACT_SWALLOW,
            Act::Commit(t) => {
                self.committed = t;
                ACT_COMMIT
            }
            Act::CommitThenUpdate(t) => {
                self.committed = t;
                ACT_COMMIT_THEN_UPDATE
            }
            Act::Cancel => ACT_CANCEL,
        }
    }
}

// ── 合図（番号は `apple/include/yatate_ffi.h` の `YATATE_ACT_*` と同じ）───────

/// 矢立の鍵ではない。殻は既定の動作に任せる。
pub const ACT_PASSTHROUGH: i32 = 0;
/// 未確定文字列が変はつた（殻は描き直す）。
pub const ACT_UPDATE: i32 = 1;
/// 呑んだ（前置シフトが立つた等）。
pub const ACT_SWALLOW: i32 = 2;
/// 確定した。[`yatate_committed`] で文字列を取る。
pub const ACT_COMMIT: i32 = 3;
/// 確定した上で、続けて新しい未確定が立つてゐる。
pub const ACT_COMMIT_THEN_UPDATE: i32 = 4;
/// 捨てて閉ぢる。
pub const ACT_CANCEL: i32 = 5;

// ── 手綱と記憶 ──────────────────────────────────────────────

/// 入力欄を一つ起こす。使ひ終へたら [`yatate_free`] へ渡すこと。
#[no_mangle]
pub extern "C" fn yatate_new() -> *mut Shell {
    let mut s = Shell::default();
    // web の紙は縱書きだけなので、くの字點の形（いろ〳〵）も先に出す
    s.henkan.set_tategaki(true);
    Box::into_raw(Box::new(s))
}

/// 入力欄を畳む。
///
/// # Safety
/// `h` は [`yatate_new`] が返した手綱で、まだ畳んでゐないものであること。
#[no_mangle]
pub unsafe extern "C" fn yatate_free(h: *mut Shell) {
    if !h.is_null() {
        drop(unsafe { Box::from_raw(h) });
    }
}

/// 星の運筆 — 指が觸れた所から (dx, dy) へ動いた時の次の状態（`yatate_core::hoshi`）。初めは 0、
/// 下の三ビットが段（0 = あ … 4 = お）。通つた點を殘らず順に渡す。
#[no_mangle]
pub extern "C" fn yatate_hoshi(joutai: i32, dx: f32, dy: f32) -> i32 {
    yatate_core::hoshi::susumu(joutai, dx, dy)
}

/// JS が文字列を書き込むための場所を借りる。
#[no_mangle]
pub extern "C" fn yatate_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// 借りた場所を返す。
///
/// # Safety
/// `ptr` と `len` は [`yatate_alloc`] へ渡した組と同じであること。
#[no_mangle]
pub unsafe extern "C" fn yatate_dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(unsafe { Vec::from_raw_parts(ptr, 0, len) });
    }
}

/// 直前の呼び出しが書いた文字列の先頭（UTF-8）。
///
/// # Safety
/// `h` は生きてゐる手綱であること。
#[no_mangle]
pub unsafe extern "C" fn yatate_out_ptr(h: *mut Shell) -> *const u8 {
    match unsafe { h.as_ref() } {
        Some(s) => s.out.as_ptr(),
        None => std::ptr::null(),
    }
}

/// 同、長さ（バイト）。
///
/// # Safety
/// `h` は生きてゐる手綱であること。
#[no_mangle]
pub unsafe extern "C" fn yatate_out_len(h: *mut Shell) -> usize {
    match unsafe { h.as_ref() } {
        Some(s) => s.out.len(),
        None => 0,
    }
}

/// # Safety
/// `ptr`/`len` は生きてゐる UTF-8 の並びを指すこと。
unsafe fn as_str<'a>(ptr: *const u8, len: usize) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    str::from_utf8(unsafe { slice::from_raw_parts(ptr, len) }).ok()
}

/// 手綱を借りて何かする。`NULL` なら既定値を返して**落ちない**（頁ごと死ぬのを防ぐ）。
///
/// # Safety
/// `h` は生きてゐる手綱か `NULL` であること。
unsafe fn with<T: Default>(h: *mut Shell, f: impl FnOnce(&mut Shell) -> T) -> T {
    match unsafe { h.as_mut() } {
        Some(s) => f(s),
        None => T::default(),
    }
}

/// 手綱だけを受ける出口を並べる（中身の一行だけを書く）。
macro_rules! deguchi {
    ($($(#[$m:meta])* $name:ident($s:ident $(, $a:ident: $t:ty)*) -> $r:ty $body:block)*) => {$(
        $(#[$m])*
        ///
        /// # Safety
        /// `h` は生きてゐる手綱か `NULL` であること。
        #[no_mangle]
        pub unsafe extern "C" fn $name(h: *mut Shell $(, $a: $t)*) -> $r {
            unsafe { with(h, |$s| $body) }
        }
    )*};
}

/// 手綱と文字列を一つ受ける出口を並べる。壊れた並びは空として扱ふ。
macro_rules! deguchi_str {
    ($($(#[$m:meta])* $name:ident($s:ident, $text:ident) -> $r:ty $body:block)*) => {$(
        $(#[$m])*
        ///
        /// # Safety
        /// `h` は生きてゐる手綱か `NULL`、`ptr`/`len` は [`yatate_alloc`] で借りた並びであること。
        #[no_mangle]
        pub unsafe extern "C" fn $name(h: *mut Shell, ptr: *const u8, len: usize) -> $r {
            let $text = unsafe { as_str(ptr, len) }.unwrap_or("");
            unsafe { with(h, |$s| $body) }
        }
    )*};
}

// ── 打鍵と変換 ──────────────────────────────────────────────

deguchi_str! {
    /// `KeyboardEvent.code` を一つ食はせる（原器・物理鍵盤）。
    ///
    /// 位置の地図は核が持つ（[`kagi`]）。原器の鍵でなければ [`ACT_PASSTHROUGH`] を返し、
    /// **状態に触れない**（Ctrl+C や Tab を食つてはいけない——判断は殻が先にする）。
    yatate_press(s, code) -> i32 {
        match kagi::genki_of_code(code) {
            Some(ch) => {
                let a = s.henkan.key(ch);
                s.absorb(a)
            }
            None => ACT_PASSTHROUGH,
        }
    }

    /// 仮名を直に積む（硝子の二行配列。原器の写像を経ない）。
    yatate_kana(s, kana) -> i32 {
        let a = s.henkan.insert_kana(kana);
        s.absorb(a)
    }

    /// 前に書いた文を渡す（同じ読みの語はこの文に在る方を選び、補完はこの続きを出す）。
    yatate_set_context(s, context) -> usize {
        s.henkan.set_context(context);
        0
    }

    /// 頁が別に持つ「教へた語」を、変換中の文節の末尾へ足す。一行一文節 `読み\t表記\t表記…`。
    /// 足した数を返す（核の並びと選びは動かさない）。
    yatate_offer(s, tsv) -> usize {
        let rows: Vec<(&str, Vec<&str>)> = tsv
            .lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                Some((c.next().filter(|y| !y.is_empty())?, c.collect()))
            })
            .collect();
        let yomi = s.henkan.yomi().to_string();
        s.henkan.offer(&yomi, &rows)
    }
}

deguchi! {
    /// 引数を取らぬ操作。**番号は Android の `Op`（`Core.kt`）と同じ。**
    yatate_op(s, op: i32) -> i32 {
        let h = &mut s.henkan;
        let a = match op {
            0 => h.convert(),
            1 => h.commit(),
            2 => h.cancel(),
            3 => h.backspace(),
            4 => h.focus_prev(),
            5 => h.focus_next(),
            6 => h.shrink_focus(),
            7 => h.grow_focus(),
            8 => h.prev_candidate(),
            9 => h.next_candidate(),
            10 => h.unconvert(),
            11 => h.revert_yomi(),
            12 => h.cycle_tsuzuri(),
            13 => h.forget_chosen(),
            14 => h.nigori(),
            _ => Act::Swallow,
        };
        s.absorb(a)
    }

    /// 注目文節の候補を番号で選ぶ（確定はしない）。
    yatate_choose(s, index: usize) -> i32 {
        let a = s.henkan.choose(index);
        s.absorb(a)
    }

    /// 全部捨てて仮名の段へ戻す。
    yatate_reset(s) -> usize {
        s.henkan.reset();
        0
    }

    /// 未確定文字列（仮名の段では仮名、変換中は新字体の表記）を `out` へ。
    yatate_preedit(s) -> usize {
        let t = s.henkan.preedit();
        s.put(t)
    }

    /// 抱へてゐる読み（段に依らず仮名）を `out` へ。
    yatate_yomi(s) -> usize {
        let t = s.henkan.yomi().to_string();
        s.put(t)
    }

    /// 直前に確定した文字列（旧字体）を `out` へ。
    yatate_committed(s) -> usize {
        let t = s.committed.clone();
        s.put(t)
    }

    /// 変換中か（1）、仮名を積んでゐる段か（0）。
    yatate_is_henkan(s) -> i32 {
        i32::from(s.henkan.phase() == Phase::Henkan)
    }

    /// 前置シフトが立つてゐるか（殻が面の表示を替へる手掛かり）。
    yatate_is_shifted(s) -> i32 {
        i32::from(s.henkan.is_shifted())
    }

    /// 変換中の文節。一行一文節 `読み\t選んでゐる表記`。
    yatate_segments(s) -> usize {
        let t = rows(s.henkan.segments().iter().map(|b| [b.yomi.as_str(), b.surface()]));
        s.put(t)
    }

    /// 注目してゐる文節の番号。
    yatate_focus(s) -> usize {
        s.henkan.focus()
    }

    /// 注目文節の候補。一行一候補 `表記\t覚えてゐるか(1|0)`。
    yatate_candidates(s) -> usize {
        let h = &s.henkan;
        let t = rows(h.candidates().iter().enumerate().map(|(i, c)| {
            [c.surface.as_str(), if h.candidate_is_learned(i) { "1" } else { "0" }]
        }));
        s.put(t)
    }

    /// 注目文節で選んでゐる候補の番号。
    yatate_chosen(s) -> usize {
        s.henkan.chosen()
    }

    /// 打つてゐる間・確定した直後の候補。一行一候補 `表記\t手(henkan|yosoku|kana)\t読み`。
    ///
    /// 並べ方は核が決める（`core/src/henkan/teian.rs`。iOS と黄金ベクトルで縛る）。
    yatate_teian(s) -> usize {
        s.teian = s.henkan.teian();
        let t = rows(s.teian.iter().map(|t| [t.surface.as_str(), t.te.tag(), &t.yomi]));
        s.put(t)
    }

    /// 直前の [`yatate_teian`] の `index` 番で確定する。
    yatate_take_teian(s, index: usize) -> i32 {
        let Some(t) = s.teian.get(index).cloned() else {
            return ACT_SWALLOW;
        };
        let a = s.henkan.take_teian(&t);
        s.absorb(a)
    }

    /// 綴りの代案（歴史的仮名遣ひの綴りだけ。漢字は含まない）。一行一つ。
    /// 変換中は注目文節の、仮名の段では打つてゐる読みの代案。
    yatate_daian(s) -> usize {
        s.daian = if s.henkan.phase() == Phase::Henkan {
            let f = s.henkan.focus();
            s.henkan.daian().into_iter().map(|d| (f, d)).collect()
        } else {
            s.henkan.daian_kana()
        };
        let t = rows(s.daian.iter().map(|(_, d)| [d.as_str()]));
        s.put(t)
    }

    /// 直前の [`yatate_daian`] の `index` 番へ読みを差し替へて変換し直す。確定はしない。
    yatate_take_daian(s, index: usize) -> i32 {
        let Some((segment, d)) = s.daian.get(index).cloned() else {
            return ACT_SWALLOW;
        };
        let a = if s.henkan.phase() == Phase::Henkan {
            s.henkan.swap_yomi(&d)
        } else {
            s.henkan.take_daian_kana(segment, &d)
        };
        s.absorb(a)
    }

    /// 差し替へる前の綴り（戻す鍵の名）。戻せないなら空。戻すのは [`yatate_op`] の 11。
    yatate_swapped_from(s) -> usize {
        let t = s.henkan.swapped_from().unwrap_or("").to_string();
        s.put(t)
    }
}

// ── 覚え（選び直した変換・読みと字だけ）─────────────────────
//
// 覚え方は核に一つ（`core/src/oboe.rs`）。頁は `localStorage` へ仕舞ふだけである。

deguchi! {
    /// 覚えを仕舞ふ形（`読み\t表記\t回数\t順`）で `out` へ。
    yatate_oboe_tsv(s) -> usize {
        let t = s.henkan.oboe_tsv();
        s.put(t)
    }

    /// 覚えが変はつたか（読むと降りる）。立つてゐたら頁が仕舞ひ直す。
    yatate_oboe_dirty(s) -> i32 {
        i32::from(s.henkan.take_oboe_dirty())
    }

    /// 覚えを全部忘れる。
    yatate_clear_oboe(s) -> usize {
        s.henkan.clear_oboe();
        0
    }

    /// 注目文節の `index` 番の候補を覚えから忘れる。
    yatate_forget(s, index: usize) -> i32 {
        let a = s.henkan.forget_candidate(index);
        s.absorb(a)
    }
}

deguchi_str! {
    /// 仕舞つておいた覚えを渡す（頁が開いたとき）。
    yatate_load_oboe(s, tsv) -> usize {
        s.henkan.load_oboe(tsv);
        0
    }

    /// `読み\t表記` の対を一つ忘れる（覚えの一覧から）。
    yatate_forget_pair(s, pair) -> i32 {
        let (yomi, surface) = pair.split_once('\t').unwrap_or((pair, ""));
        i32::from(s.henkan.forget_pair(yomi, surface))
    }

    /// 紙の上の手直し `読み\t書き直した字` を核へ渡す（`core/src/henkan/naoshi.rs`）。
    ///
    /// 1 = 候補に在る語なので覚えた／2 = 辞書に無い語（頁が「教へた語」に持つてよい）／
    /// 0 = 読みが現代仮名遣ひなので受けない（`out` に歴史的仮名遣ひの綴りを一行一つ）。
    yatate_naosu(s, pair) -> i32 {
        let (yomi, surface) = pair.split_once('\t').unwrap_or((pair, ""));
        match s.henkan.naosu(yomi, surface) {
            Naoshi::Oboeta => 1,
            Naoshi::JishoNiNai => 2,
            Naoshi::Gendai(daian) => {
                s.put(daian.join("\n"));
                0
            }
        }
    }
}

// ── 由来・作文・正字 ────────────────────────────────────────

deguchi_str! {
    /// 候補 `読み\t表記` の由来（ふりがなと出典）。形は iOS・Android の殻と同じ:
    /// `表記\t読み`、続いて `ruby\t字\t読み` と `src\t種類\t出典の名\t中身`。
    yatate_yurai(s, pair) -> usize {
        let (yomi, surface) = pair.split_once('\t').unwrap_or(("", pair));
        let t = if surface.is_empty() {
            String::new()
        } else {
            yurai::to_tsv(&yurai::shiraberu(yomi, surface))
        };
        s.put(t)
    }

    /// 情緒の色。`変換済みか(0/1)\t打ちかけ\t書いた段落` を受け、`yatate_core::iro::tsv` の形
    /// （`iro`・`jouchou`・`some` の行）で返す——iPhone・Android と同じ。
    yatate_iro(s, bun) -> usize {
        let mut c = bun.splitn(3, '\t');
        let (henkan, uchi, kaki) = (c.next(), c.next(), c.next());
        let t = iro::tsv(kaki.unwrap_or(""), uchi.unwrap_or(""), henkan == Some("1"));
        s.put(t)
    }

    /// 文を文語体へ書き直す（作文）。
    yatate_bungoka(s, text) -> usize {
        s.put(sakubun::bungoka_odoriji(text, true).text)
    }

    /// 文語化で直した所。一行一箇所 `段\t前\t後\t説明\t数`。
    yatate_bungoka_kaki(s, text) -> usize {
        let r = sakubun::bungoka_odoriji(text, true);
        let t = rows(r.kaki.iter().map(|k| {
            [k.rule.to_string(), cell(&k.from), cell(&k.to), cell(k.note), k.count.to_string()]
        }));
        s.put(t)
    }

    /// 正字正かなで書く。文体はそのまま（思います → 思ひます・言った → 言つた・ただ → たゞ・いろいろ → いろ〳〵）。
    yatate_seikana(s, text) -> usize {
        s.put(seikana(text).text)
    }

    /// 正字正かなへ直した所。形は `yatate_bungoka_kaki` と同じ。
    yatate_seikana_kaki(s, text) -> usize {
        let r = seikana(text);
        let t = rows(r.kaki.iter().map(|k| {
            [k.rule.to_string(), cell(&k.from), cell(&k.to), cell(k.note), k.count.to_string()]
        }));
        s.put(t)
    }

    /// 新字新かなへ（文體は其の儘）。機械の聲に讀ませる時の、讀みの支度に使ふ。
    yatate_shinkana(s, text) -> usize {
        use sakubun::{Buntai, Hyouki};
        s.put(sakubun::kaku(text, Buntai::Mama, Hyouki::Shinji, false).text)
    }

    /// 口語・新字体・現代仮名遣ひの残り（検点）。一行一つ `規則\t重さ\t始まり\t長さ\t形\t説明`。
    yatate_kenten(s, text) -> usize {
        let t = rows(sakubun::kenten(text).iter().map(|k| {
            [
                k.rule.to_string(),
                k.omosa.tag().to_string(),
                k.start.to_string(),
                k.len.to_string(),
                cell(&k.found),
                cell(&k.note),
            ]
        }));
        s.put(t)
    }

    /// 同じ音の語（聲から起こした文の直し）。`始まり\t終はり\t文`（字の位置）を受け、一行目に見附けた語の
    /// `始まり\t終はり`、続けて一行一つ `読み\t表記`。
    yatate_onaji(s, bun) -> usize {
        let mut c = bun.splitn(3, '\t');
        let mut n = || c.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let (a, b) = (n(), n());
        let o = onaji::hiku(c.next().unwrap_or(""), a, b);
        let mut t = vec![format!("{}\t{}", o.hajime, o.owari)];
        t.extend(o.kouho.iter().map(|(y, f)| format!("{y}\t{f}")));
        s.put(t.join("\n"))
    }

    /// 新字体を正字へ。確定のときに核が掛けるのと同じ直し方（弁護 → 辯護）。
    yatate_seiji(s, text) -> usize {
        s.put(seiji::to_seiji(text))
    }
}

// ── 鍵盤の図 ────────────────────────────────────────────────

deguchi! {
    /// 五十音の地図（硝子の行キーと梯子）。一行一面 `行\t面(sei|daku|ko)\t段0…段4`。
    yatate_gojuon(s) -> usize {
        s.put(gojuon::chizu_tsv())
    }

    /// 二行配列の列の並び。`first`・`second`・`extra` の三行。
    yatate_lines(s) -> usize {
        s.put(gojuon::narabi_tsv())
    }

    /// 記号の面（常用・約物・符號・漢數・算用・半角）。一行一段 `頁の名\t字\t字…`。
    yatate_kigou(s) -> usize {
        s.put(yakumono::men_tsv())
    }

    /// 墨の氣配を、硝子の鍵のまま返す（二行配列）。
    ///
    /// ```text
    ///   gyo  \t 行 \t 墨 \t 段0の墨 … 段4の墨
    ///   moji \t 字 \t 墨
    ///   peak \t gyo|moji \t 名        筆脈の先（弱信号なら無い）
    /// ```
    yatate_kehai(s) -> usize {
        let f = s.henkan.field();
        let mut out = String::new();
        for (id, ink) in &f.ink {
            match id {
                KeyId::Gyo(g) => {
                    out.push_str(&format!("gyo\t{g}\t{ink:.3}"));
                    for d in f.dan_of(g) {
                        out.push_str(&format!("\t{d:.3}"));
                    }
                    out.push('\n');
                }
                KeyId::Moji(c) => out.push_str(&format!("moji\t{c}\t{ink:.3}\n")),
            }
        }
        match f.peak {
            Some(KeyId::Gyo(g)) => out.push_str(&format!("peak\tgyo\t{g}\n")),
            Some(KeyId::Moji(c)) => out.push_str(&format!("peak\tmoji\t{c}\n")),
            None => {}
        }
        s.put(out)
    }
}

/// 欄を並べて TSV の行にする。
fn rows<T: AsRef<str>, const N: usize>(it: impl Iterator<Item = [T; N]>) -> String {
    let mut out = String::new();
    for r in it {
        for (i, c) in r.iter().enumerate() {
            if i > 0 {
                out.push('\t');
            }
            out.push_str(c.as_ref());
        }
        out.push('\n');
    }
    out
}

/// TSV の一欄に入れられるやう、タブと改行を空白へ。
fn cell(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

/// 原器の図を描くための表。一行一鍵の TSV: `code\t第一面\t第二面`。
///
/// **頁は配列表を持たない。** 稽古の図はここが返すものを描くだけなので、
/// 「頁の図と実際の打鍵がずれる」といふ事故がそもそも起きない。
/// 面に無い鍵（前置シフト・濁点・半濁点）は仮名の欄が空になる。
///
/// # Safety
/// `h` は生きてゐる手綱であること。
#[no_mangle]
pub unsafe extern "C" fn yatate_layout(h: *mut Shell) -> usize {
    let Some(shell) = (unsafe { h.as_mut() }) else {
        return 0;
    };
    let mut out = String::new();
    for k in kagi::KAGI.iter() {
        let find = |plane: &[(char, &'static str)]| {
            plane
                .iter()
                .find(|(key, _)| *key == k.genki)
                .map(|(_, kana)| *kana)
                .unwrap_or("")
        };
        out.push_str(k.code);
        out.push('\t');
        out.push_str(find(&FIRST_PLANE[..]));
        out.push('\t');
        out.push_str(find(&SECOND_PLANE[..]));
        out.push('\n');
    }
    shell.put(out)
}

/// 墨の氣配を、原器の鍵へ落として返す。一行一鍵の TSV（`code\t墨`）。
///
/// 核の氣配（`core/src/kehai.rs`）は**行の墨**と**行の中の段の墨**で来る
/// ——二行配列（硝子）では行が一つの鍵だからである。原器では一鍵が一字なので、
/// **行の墨 × 段の墨**を掛けて鍵へ落とす。掛けるだけで、新しい重みは発明しない。
///
/// 面の扱ひ:
///
/// - いまの面で打てる字は、その鍵へ
/// - 前置シフトの先にある字（ま・や・ら・わ行）は、**前置シフトの鍵**へ寄せる
///   ——「次は `^` らしい」が濃淡で見えるやうに
/// - 「ん」は行にも段にも属さず `^^` に住むので、同じく前置シフトの鍵へ
/// - 句読点は原器で置き場が**未定**なので、ここでも決めない（発明しない）
///
/// # Safety
/// `h` は生きてゐる手綱であること。
#[no_mangle]
pub unsafe extern "C" fn yatate_kehai_genki(h: *mut Shell) -> usize {
    let Some(shell) = (unsafe { h.as_mut() }) else {
        return 0;
    };
    let field = shell.henkan.field();
    let shifted = shell.henkan.is_shifted();

    // 挿入順のまま持つ（核の氣配が正準順序で来るので、出力も決定的になる）
    let mut acc: Vec<(&'static str, f64)> = Vec::new();
    for (id, gyo_ink) in field.ink.iter() {
        match id {
            KeyId::Moji(c) => {
                if *c == 'ん' {
                    if let Some(code) = kagi::code_of(SHIFT) {
                        soak(&mut acc, code, *gyo_ink);
                    }
                }
            }
            KeyId::Gyo(gyo) => {
                let Some(g) = gojuon::gyo_named(gyo) else {
                    continue;
                };
                for (dan, dan_ink) in field.dan_of(gyo).iter().enumerate() {
                    let ink = gyo_ink * dan_ink;
                    if ink <= 0.0 {
                        continue;
                    }
                    let Some(kana) = g.kana(dan, Deflect::None).and_then(|s| s.chars().next())
                    else {
                        continue;
                    };
                    match (key_of_kana(kana, false), key_of_kana(kana, true)) {
                        // いまの面で直に打てる
                        (Some(k), _) if !shifted => stroke(&mut acc, k, ink),
                        (_, Some(k)) if shifted => stroke(&mut acc, k, ink),
                        // 前置シフトの先にある — シフトの鍵を濃くする
                        (None, Some(_)) => {
                            if let Some(code) = kagi::code_of(SHIFT) {
                                soak(&mut acc, code, ink);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    let mut out = String::new();
    for (code, ink) in acc {
        out.push_str(code);
        out.push('\t');
        // 小数は 3 桁で切る（言語ごとの既定書式で揺れないやうに）
        out.push_str(&format!("{ink:.3}"));
        out.push('\n');
    }
    shell.put(out)
}

/// 鍵へ墨を置く（同じ鍵が二度来たら濃い方を採る）。
fn soak(acc: &mut Vec<(&'static str, f64)>, code: &'static str, ink: f64) {
    match acc.iter_mut().find(|(c, _)| *c == code) {
        Some((_, cur)) => {
            if ink > *cur {
                *cur = ink;
            }
        }
        None => acc.push((code, ink)),
    }
}

/// 原器の鍵を `code` へ直してから置く。
fn stroke(acc: &mut Vec<(&'static str, f64)>, key: char, ink: f64) {
    if let Some(code) = kagi::code_of(key) {
        soak(acc, code, ink);
    }
}

/// 仮名から、その面でそれを出す原器の鍵を引く。
///
/// 表は核（`genki`）のものをそのまま舐める。ここに写しは作らない。
fn key_of_kana(kana: char, shifted: bool) -> Option<char> {
    let plane: &[(char, &str)] = if shifted {
        &SECOND_PLANE[..]
    } else {
        &FIRST_PLANE[..]
    };
    let mut buf = [0u8; 4];
    let s: &str = kana.encode_utf8(&mut buf);
    plane.iter().find(|(_, k)| *k == s).map(|(key, _)| *key)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C ABI を JS から呼ぶのと同じ形でなぞる小道具。
    struct Peji(*mut Shell);

    type Moji = unsafe extern "C" fn(*mut Shell, *const u8, usize) -> i32;
    type MojiOut = unsafe extern "C" fn(*mut Shell, *const u8, usize) -> usize;
    type Yomidasu = unsafe extern "C" fn(*mut Shell) -> usize;

    impl Peji {
        fn new() -> Self {
            Peji(yatate_new())
        }
        fn send(&self, f: Moji, s: &str) -> i32 {
            unsafe { f(self.0, s.as_ptr(), s.len()) }
        }
        fn ask(&self, f: MojiOut, s: &str) -> String {
            unsafe { f(self.0, s.as_ptr(), s.len()) };
            self.out()
        }
        fn get(&self, f: Yomidasu) -> String {
            unsafe { f(self.0) };
            self.out()
        }
        fn op(&self, n: i32) -> i32 {
            unsafe { yatate_op(self.0, n) }
        }
        fn out(&self) -> String {
            unsafe {
                let (ptr, len) = (yatate_out_ptr(self.0), yatate_out_len(self.0));
                if len == 0 {
                    return String::new();
                }
                str::from_utf8(slice::from_raw_parts(ptr, len))
                    .unwrap()
                    .to_string()
            }
        }
        fn keys(&self, codes: &[&str]) {
            for c in codes {
                self.send(yatate_press, c);
            }
        }
        /// 一欄目だけを並べる。
        fn col0(&self, f: Yomidasu) -> Vec<String> {
            self.get(f)
                .lines()
                .map(|l| l.split('\t').next().unwrap().to_string())
                .collect()
        }
    }
    impl Drop for Peji {
        fn drop(&mut self) {
            unsafe { yatate_free(self.0) }
        }
    }

    /// けふはよきてんきなり = u d g ^y o 2 ^^ o t ^4
    const HARE: [&str; 13] = [
        "KeyU", "KeyD", "KeyG", "Equal", "KeyY", "KeyO", "Digit2", "Equal", "Equal", "KeyO",
        "KeyT", "Equal", "Digit4",
    ];

    #[test]
    fn 物理位置で原器が打てる() {
        let p = Peji::new();
        p.keys(&HARE);
        assert_eq!(p.get(yatate_preedit), "けふはよきてんきなり");
    }

    #[test]
    fn 配列で意味の変はる三鍵が位置で決まる() {
        // 「し」は刻印も物理位置も同じなのに配列で別物になる鍵。
        // key で引いてゐたら、ここが「さ」になる。
        for (code, want) in [("Quote", "さ"), ("Semicolon", "し")] {
            let p = Peji::new();
            p.keys(&[code]);
            assert_eq!(p.get(yatate_preedit), want, "{code}");
        }
        // Equal は前置シフト。単体では字を出さず、呑む
        let p = Peji::new();
        assert_eq!(p.send(yatate_press, "Equal"), ACT_SWALLOW);
        assert_eq!(unsafe { yatate_is_shifted(p.0) }, 1);
    }

    #[test]
    fn 原器に無い鍵は素通しする() {
        let p = Peji::new();
        for code in ["Space", "Enter", "Tab", "KeyZ", "ControlLeft"] {
            assert_eq!(p.send(yatate_press, code), ACT_PASSTHROUGH, "{code}");
        }
        assert_eq!(p.get(yatate_preedit), "", "素通しは状態に触れない");
    }

    /// 変換 → 文節を移す → 区切り → 確定。iOS・Android と同じ手がすべて通る。
    #[test]
    fn 変換の手が一通り通る() {
        let p = Peji::new();
        p.keys(&HARE);
        assert_eq!(p.op(0), ACT_UPDATE);
        assert_eq!(unsafe { yatate_is_henkan(p.0) }, 1);
        assert_eq!(p.col0(yatate_segments), ["けふは", "よき", "てんきなり"]);
        assert!(p.get(yatate_candidates).starts_with("今日は\t0\n"));
        p.op(5);
        assert_eq!(unsafe { yatate_focus(p.0) }, 1, "注目を移す");
        p.op(7);
        assert_eq!(p.col0(yatate_segments)[1], "よきて", "区切りを伸ばす");
        p.op(6);
        p.op(4);
        assert_eq!(p.op(1), ACT_COMMIT);
        assert_eq!(
            p.get(yatate_committed),
            "今日は良き天氣なり",
            "旧字は確定で定まる"
        );
        assert_eq!(p.get(yatate_preedit), "");
    }

    #[test]
    fn 打つてゐる間の候補を採れる() {
        let p = Peji::new();
        p.send(yatate_kana, "きしやの");
        let ts = p.col0(yatate_teian);
        assert_eq!(ts.last().unwrap(), "きしやの", "仮名のままが末尾");
        let i = ts.iter().position(|t| t == "記者の").unwrap();
        assert_eq!(unsafe { yatate_take_teian(p.0, i) }, ACT_COMMIT);
        assert_eq!(p.get(yatate_committed), "記者の");
        // 確定した文を渡せば、続きが並ぶ
        p.ask(yatate_set_context, "雨が");
        assert!(p
            .get(yatate_teian)
            .lines()
            .all(|l| l.contains("\tyosoku\t")));
        assert_eq!(unsafe { yatate_take_teian(p.0, 99) }, ACT_SWALLOW);
    }

    #[test]
    fn 現代仮名遣ひは綴りの代案を通つて漢字へ届く() {
        let p = Peji::new();
        p.send(yatate_kana, "こんごう");
        assert!(!p.get(yatate_teian).contains("金剛"), "直には届かない");
        let i = p
            .col0(yatate_daian)
            .iter()
            .position(|d| d == "こむがう")
            .unwrap();
        assert_eq!(
            unsafe { yatate_take_daian(p.0, i) },
            ACT_UPDATE,
            "確定はしない"
        );
        assert_eq!(p.get(yatate_preedit), "金剛");
        assert_eq!(p.get(yatate_swapped_from), "こんごう");
        assert_eq!(p.op(11), ACT_UPDATE);
        assert_eq!(p.get(yatate_yomi), "こんごう");
    }

    #[test]
    fn 語の途中で割れる綴りも代案から届く() {
        let p = Peji::new();
        p.send(yatate_kana, "がっこう");
        let i = p
            .col0(yatate_daian)
            .iter()
            .position(|d| d == "がくかう")
            .unwrap();
        assert_eq!(unsafe { yatate_take_daian(p.0, i) }, ACT_UPDATE);
        // 候補の間は辞書の字體の儘。旧字は確定で定まる
        assert_eq!(p.get(yatate_preedit), "学校");
        assert_eq!(p.op(1), ACT_COMMIT);
        assert_eq!(p.get(yatate_committed), "學校");
    }

    #[test]
    fn 覚えを仕舞つて渡し忘れられる() {
        let p = Peji::new();
        assert_eq!(p.send(yatate_naosu, "きしや\t記者"), 1);
        assert_eq!(unsafe { yatate_oboe_dirty(p.0) }, 1);
        assert_eq!(unsafe { yatate_oboe_dirty(p.0) }, 0, "読むと降りる");
        let tsv = p.get(yatate_oboe_tsv);
        let q = Peji::new();
        q.ask(yatate_load_oboe, &tsv);
        q.send(yatate_kana, "きしや");
        q.op(0);
        assert!(q.get(yatate_candidates).starts_with("記者\t1\n"));
        assert_eq!(unsafe { yatate_forget(q.0, 0) }, ACT_UPDATE);
        assert_eq!(p.send(yatate_forget_pair, "きしや\t記者"), 1);
        assert_eq!(p.send(yatate_forget_pair, "きしや\t記者"), 0);
        // 現代仮名遣ひは受けず、綴りを返す。辞書に無い語は頁へ任せる
        assert_eq!(p.send(yatate_naosu, "きょう\t今日"), 0);
        assert!(p.out().lines().any(|l| l == "けふ"), "{}", p.out());
        assert_eq!(p.send(yatate_naosu, "ひろ\t緋呂"), 2);
    }

    #[test]
    fn 情緒の色は核の答へのまま() {
        let p = Peji::new();
        let haru = p.ask(yatate_iro, "1\t\t春風に櫻の花びら散る");
        assert!(haru.starts_with("iro\t#FDEFF2\t桜色\t"), "{haru}");
        assert_eq!(haru.matches("\nsome\t").count(), 2);
        // 打ちかけの仮名は変換した形で量り、段落に在る字切りにも崩れない
        let aki = p.ask(yatate_iro, "0\tなみだ\t秋雨\tに");
        assert!(aki.contains("\t藍鼠\t"), "{aki}");
        // 情景の無い文は無地（`some` が無い）
        let muji = p.ask(yatate_iro, "1\t\t明日の会議の資料");
        assert!(!muji.contains("some\t"), "{muji}");
    }

    #[test]
    fn 教へた語は変換の候補の末尾へ足せる() {
        let p = Peji::new();
        p.send(yatate_kana, "ひろ");
        p.op(0);
        assert_eq!(p.ask(yatate_offer, "ひろ\t緋呂\n"), "");
        assert_eq!(p.col0(yatate_candidates).last().unwrap(), "緋呂");
    }

    #[test]
    fn 由来と作文と検点が出る() {
        let p = Peji::new();
        let y = p.ask(yatate_yurai, "こむがう\t金剛");
        assert!(y.starts_with("金剛\tこむがう\nruby\t金\tこむ\n"), "{y}");
        assert!(y.contains("\nsrc\t"), "{y}");
        assert_eq!(p.ask(yatate_yurai, "こむがう\t"), "");
        let src = "今日はいい天気です。";
        let b = p.ask(yatate_bungoka, src);
        assert!(b.contains("天氣") && !b.contains("です"), "{b}");
        assert!(p
            .ask(yatate_bungoka_kaki, src)
            .lines()
            .all(|l| l.split('\t').count() == 5));
        assert!(p
            .ask(yatate_kenten, src)
            .lines()
            .all(|l| l.split('\t').count() == 6));
        assert_eq!(p.ask(yatate_seiji, "弁護の予定"), "辯護の豫定");
        // 文体はそのまま、表記だけ
        assert_eq!(
            p.ask(yatate_seikana, "学校へ行っていたと思います。"),
            "學校へ行つてゐたと思ひます。"
        );
        assert_eq!(
            p.ask(yatate_shinkana, "けふは學校へ行つてゐたと思ひます。"),
            "きょうは学校へ行っていたと思います。"
        );
        let kaki = p.ask(yatate_seikana_kaki, "学校へ行っていたと思います。");
        assert!(kaki.contains("思い\t思ひ"), "{kaki}");
    }

    #[test]
    fn 墨の氣配が硝子と原器の両方へ落ちる() {
        let p = Peji::new();
        p.keys(&["KeyT"]); // な
        let k = p.get(yatate_kehai);
        assert!(
            k.lines()
                .any(|l| l.starts_with("gyo\t") && l.split('\t').count() == 8),
            "{k}"
        );
        assert!(k.lines().any(|l| l.starts_with("peak\t")), "{k}");
        let g = p.get(yatate_kehai_genki);
        assert!(!g.is_empty());
        for line in g.lines() {
            let (code, ink) = line.split_once('\t').expect("code\\tink");
            assert!(kagi::genki_of_code(code).is_some(), "原器に無い鍵: {code}");
            assert!(ink.parse::<f64>().is_ok(), "{ink}");
        }
    }

    #[test]
    fn 図と面が核から出る() {
        let p = Peji::new();
        let text = p.get(yatate_layout);
        assert_eq!(text.lines().count(), kagi::KAGI.len());
        assert!(text.lines().all(|l| l.split('\t').count() == 3));
        // 図が実際の打鍵と食ひ違はないこと（頁が写しを持たない理由がここ）
        assert!(text.contains("Quote\tさ\t") && text.contains("Semicolon\tし\t"));
        assert!(text.contains("Equal\t\t\n"), "前置シフトは面に字を持たない");
        assert!(p.get(yatate_gojuon).contains("わ\tsei\tわ\tゐ\tう\tゑ\tを"));
        assert!(p.get(yatate_lines).starts_with("first\tあ\tか"));
        assert!(p.get(yatate_kigou).lines().count() > 4);
    }

    #[test]
    fn 手綱が無くても壊れた並びでも落ちない() {
        // JS 側の取り回しを誤つても wasm を落とさない（頁ごと死ぬのを防ぐ）
        let null: *mut Shell = std::ptr::null_mut();
        unsafe {
            assert_eq!(yatate_preedit(null), 0);
            assert_eq!(yatate_out_len(null), 0);
            assert_eq!(yatate_op(null, 0), ACT_PASSTHROUGH);
            yatate_free(null);
        }
        let p = Peji::new();
        let bad: [u8; 2] = [0xff, 0xfe];
        unsafe {
            assert_eq!(yatate_press(p.0, bad.as_ptr(), 2), ACT_PASSTHROUGH);
            assert_eq!(yatate_bungoka(p.0, bad.as_ptr(), 2), 0);
            assert_eq!(yatate_press(p.0, std::ptr::null(), 0), ACT_PASSTHROUGH);
        }
        assert_eq!(p.op(99), ACT_SWALLOW);
    }
}
