//! 矢立の Android 殻の橋 — Kotlin から核（`yatate_core`）を呼ぶ JNI。
//!
//! **ここに頭脳は無い。** 打鍵の意味も変換も旧字も、決めるのは核である。
//! この crate が引き受けるのは JNI の作法だけ——Kotlin と Rust の間で
//! 文字列と整数をやり取りする、それだけ。
//!
//! Android は JNI、Apple 版は C ABI を通して同じ核を呼ぶ。
//!
//! ## 受け渡しの形
//!
//! ```text
//!   Kotlin → Rust : 打鍵は **Unicode の符号位置**（int）一つ
//!   Rust → Kotlin : 指示は **int の合図**、文字列は別に問ひ合はせる
//! ```
//!
//! 文字列を返り値に混ぜないのは、`Act::Commit(String)` のやうな
//! 「合図＋文字列」を JNI の一つの返り値で表せないからである。
//! 合図だけ返し、中身は [`Java_jp_yatate_ime_Core_nativeCommitted`] で取りに来させる。

use yatate_core::gojuon;
use yatate_core::henkan::{Act, Henkan};
use yatate_core::yurai;

/// Kotlin と共有する合図。**この数は `Core.kt` の `ACT_*` と一致してゐなければならない。**
pub const ACT_UPDATE: i32 = 0;
pub const ACT_SWALLOW: i32 = 1;
pub const ACT_PASSTHROUGH: i32 = 2;
pub const ACT_COMMIT: i32 = 3;
pub const ACT_COMMIT_THEN_UPDATE: i32 = 4;
pub const ACT_CANCEL: i32 = 5;

/// 変換の状態機械と、直前に確定した文字列。
///
/// 確定文字列を持つのは、JNI の返り値が一つしか無いためである
/// （合図を返してから Kotlin が取りに来る）。
#[derive(Default)]
pub struct Bridge {
    henkan: Henkan,
    committed: String,
}

impl Bridge {
    pub fn new() -> Self {
        Self::default()
    }

    /// 核の返した指示を合図へ落とし、確定文字列を控へる。
    pub fn absorb(&mut self, act: Act) -> i32 {
        match act {
            Act::Update => ACT_UPDATE,
            Act::Swallow => ACT_SWALLOW,
            Act::Passthrough => ACT_PASSTHROUGH,
            Act::Commit(text) => {
                self.committed = text;
                ACT_COMMIT
            }
            Act::CommitThenUpdate(text) => {
                self.committed = text;
                ACT_COMMIT_THEN_UPDATE
            }
            Act::Cancel => ACT_CANCEL,
        }
    }

    pub fn preedit(&self) -> String {
        self.henkan.preedit()
    }

    pub fn committed(&self) -> &str {
        &self.committed
    }

    pub fn is_composing(&self) -> bool {
        self.henkan.is_composing()
    }

    pub fn focus(&self) -> usize {
        self.henkan.focus()
    }

    pub fn chosen(&self) -> usize {
        self.henkan.chosen()
    }

    /// 注目してゐる文節の候補を改行区切りで。候補窓を描く殻が使ふ。
    pub fn candidates(&self) -> String {
        self.henkan
            .candidates()
            .iter()
            .map(|c| c.surface.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// 墨の氣配 — 次の一打の濃淡（書式は核の `ActionField::to_tsv`。iOS の橋と同じ）。
    pub fn kehai(&self) -> String {
        self.henkan.field().to_tsv()
    }

    /// 注目文節の範囲（未確定文字列の何文字目から何文字か）を `start\tlen` で。
    pub fn focus_range(&self) -> String {
        let (start, len) = self.henkan.focus_range();
        format!("{start}\t{len}")
    }

    /// 注目文節の**綴りの代案**を改行区切りで（普通の候補とは別に見せる。漢字は含まない）。
    pub fn daian(&self) -> String {
        self.henkan.daian().join("\n")
    }

    /// 直前の綴りの差し替へで替へられた元の綴り（戻る鍵の名）。戻せないなら空。
    pub fn swapped_from(&self) -> String {
        self.henkan.swapped_from().unwrap_or("").to_string()
    }

    pub fn henkan_mut(&mut self) -> &mut Henkan {
        &mut self.henkan
    }

    /// 注目してゐる文節の `index` 番の候補の由来（[`yurai_tsv`] の形）。
    ///
    /// 読みは**その文節の読み**（打ち手の綴り）を使ふ。殻は候補の番号だけ渡せばよく、
    /// 文節の切れ目を Kotlin 側で持たずに済む。候補が無ければ空。
    pub fn candidate_yurai(&self, index: usize) -> String {
        let h = &self.henkan;
        let Some(seg) = h.segments().get(h.focus()) else {
            return String::new();
        };
        let Some(c) = seg.candidates.get(index) else {
            return String::new();
        };
        yurai_tsv(&seg.yomi, &c.surface)
    }
}

/// 候補の由来（ふりがなと出典）を TSV で吐く。**頭脳は核の `yurai` に在る。**
///
/// 形は Apple の殻の `yatate_yurai` と同じ:
///
/// ```text
///   表記（舊字體） \t 読み
///   ruby \t 字 \t 読み        読みが空なら仮名（振らない）
///   src  \t 種類 \t 出典の名 \t 中身
/// ```
///
/// 表記が空なら空を返す（殻は「見せるものが無い」と読む）。
pub fn yurai_tsv(yomi: &str, surface: &str) -> String {
    if surface.is_empty() {
        return String::new();
    }
    yurai::to_tsv(&yurai::shiraberu(yomi, surface))
}

/// 五十音の地図を TSV で吐く。**鍵盤の図は核の表を描くだけ**にするためである。
///
/// 殻が配列表を持たなければ「図と実際の打鍵がずれる」事故は起きやうが無い
/// （web の殻が `yatate_layout()` を描くだけなのと同じ）。
///
/// ```text
///   行の名 \t 面 \t 段0 \t 段1 \t 段2 \t 段3 \t 段4
///   面 = sei | daku | ko、空きスロットは空文字
/// ```
pub fn gojuon_tsv() -> String {
    gojuon::chizu_tsv()
}

/// 行の並び（第一の行・第二の行）。鍵盤の列を核の順で並べるために使ふ。
pub fn lines_tsv() -> String {
    gojuon::narabi_tsv()
}

/// 記号の面（常用・約物・符號・漢數・算用・半角）。一行一段: `頁の名\t字\t字…`（核の表をそのまま）。
pub fn kigou_tsv() -> String {
    yatate_core::yakumono::men_tsv()
}

// ── ここから下は Android でしか意味を持たない ─────────────────
#[cfg(target_os = "android")]
mod jni_bridge {
    use super::*;
    use jni::objects::JClass;
    use jni::sys::{jboolean, jint, jlong, jstring};
    use jni::JNIEnv;

    /// # Safety
    /// `ptr` は [`Java_jp_yatate_ime_Core_nativeNew`] が返したもので、
    /// まだ [`Java_jp_yatate_ime_Core_nativeFree`] へ渡してゐないこと。
    unsafe fn bridge<'a>(ptr: jlong) -> &'a mut Bridge {
        &mut *(ptr as *mut Bridge)
    }

    fn out(env: &mut JNIEnv, s: &str) -> jstring {
        match env.new_string(s) {
            Ok(j) => j.into_raw(),
            // 文字列が作れないのは記憶が尽きたとき。空を返して落とさない。
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_jp_yatate_ime_Core_nativeNew(
        _env: JNIEnv,
        _class: JClass,
    ) -> jlong {
        Box::into_raw(Box::new(Bridge::new())) as jlong
    }

    /// # Safety
    /// 同じ `ptr` を二度渡してはならない。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeFree(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) {
        if ptr != 0 {
            drop(Box::from_raw(ptr as *mut Bridge));
        }
    }

    /// 原器の一打。`cp` は Unicode の符号位置。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeKey(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
        cp: jint,
    ) -> jint {
        let b = bridge(ptr);
        let Some(ch) = char::from_u32(cp as u32) else {
            return ACT_PASSTHROUGH;
        };
        let act = b.henkan_mut().key(ch);
        b.absorb(act)
    }

    /// 硝子の鍵盤から仮名を直に入れる（二行配列は原器の写像を経ない）。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeKana(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
        kana: jni::objects::JString,
    ) -> jint {
        let b = bridge(ptr);
        let Ok(s) = env.get_string(&kana) else {
            return ACT_SWALLOW;
        };
        let s: String = s.into();
        let act = b.henkan_mut().insert_kana(&s);
        b.absorb(act)
    }

    /// 引数を取らぬ操作をまとめて呼ぶ（合図の番号で選ぶ）。
    ///
    /// JNI の関数を十個並べるより、殻と橋の食ひ違ひが起きにくい。
    /// 番号は `Core.kt` の `OP_*` と一致してゐなければならない。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeOp(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
        op: jint,
    ) -> jint {
        let b = bridge(ptr);
        let act = {
            let h = b.henkan_mut();
            match op {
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
                13 => h.forget_chosen(),
                14 => h.nigori(),
                11 => h.revert_yomi(),
                12 => h.cycle_tsuzuri(),
                _ => Act::Swallow,
            }
        };
        b.absorb(act)
    }

    /// 候補を番号で選ぶ。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeChoose(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
        index: jint,
    ) -> jint {
        let b = bridge(ptr);
        let act = b.henkan_mut().choose(index.max(0) as usize);
        b.absorb(act)
    }

    /// 注目文節の `index` 番の候補を覚えから忘れる（長押しした語を外す）。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeForget(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
        index: jint,
    ) -> jint {
        let b = bridge(ptr);
        let act = b.henkan_mut().forget_candidate(index.max(0) as usize);
        b.absorb(act)
    }

    /// 注目文節の `index` 番の候補を覚えてゐるか。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeIsLearned(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
        index: jint,
    ) -> jboolean {
        u8::from(
            index >= 0
                && bridge(ptr)
                    .henkan_mut()
                    .candidate_is_learned(index as usize),
        )
    }

    /// 覚えを仕舞ふ形で（殻は自分のファイルにだけ書く）。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeOboeTsv(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jstring {
        let s = bridge(ptr).henkan_mut().oboe_tsv();
        out(&mut env, &s)
    }

    /// 仕舞つておいた覚えを渡す。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeLoadOboe(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
        tsv: jni::objects::JString,
    ) {
        let Ok(s) = env.get_string(&tsv) else {
            return;
        };
        let s: String = s.into();
        bridge(ptr).henkan_mut().load_oboe(&s);
    }

    /// 覚えが変はつたか（読むと降りる）。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeOboeDirty(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jboolean {
        u8::from(bridge(ptr).henkan_mut().take_oboe_dirty())
    }

    /// 覚えてゐる対の数。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeOboeCount(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jint {
        bridge(ptr).henkan_mut().oboe_count() as jint
    }

    /// この欄で覚えるか（パスワード欄・覚えるなと言はれた欄では偽）。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeSetLearning(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
        on: jboolean,
    ) {
        bridge(ptr).henkan_mut().set_learning(on != 0);
    }

    /// 覚えを全部忘れる。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeClearOboe(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) {
        bridge(ptr).henkan_mut().clear_oboe();
    }

    /// 注目文節の読みを綴りの代案へ差し替へて変換し直す（確定はしない）。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeSwapYomi(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
        spelling: jni::objects::JString,
    ) -> jint {
        let b = bridge(ptr);
        let Ok(s) = env.get_string(&spelling) else {
            return ACT_SWALLOW;
        };
        let s: String = s.into();
        let act = b.henkan_mut().swap_yomi(&s);
        b.absorb(act)
    }

    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeDaian(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jstring {
        let s = bridge(ptr).daian();
        out(&mut env, &s)
    }

    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeSwappedFrom(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jstring {
        let s = bridge(ptr).swapped_from();
        out(&mut env, &s)
    }

    /// 入力欄が替はつた等で全部捨てる。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeReset(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) {
        bridge(ptr).henkan_mut().reset();
    }

    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativePreedit(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jstring {
        let s = bridge(ptr).preedit();
        out(&mut env, &s)
    }

    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeCommitted(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jstring {
        let s = bridge(ptr).committed().to_string();
        out(&mut env, &s)
    }

    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeCandidates(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jstring {
        let s = bridge(ptr).candidates();
        out(&mut env, &s)
    }

    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeFocusRange(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jstring {
        let s = bridge(ptr).focus_range();
        out(&mut env, &s)
    }

    /// 墨の氣配 — 次の一打の濃淡（TSV）。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeKehai(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jstring {
        let s = bridge(ptr).kehai();
        out(&mut env, &s)
    }

    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeIsComposing(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jboolean {
        u8::from(bridge(ptr).is_composing())
    }

    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeChosen(
        _env: JNIEnv,
        _class: JClass,
        ptr: jlong,
    ) -> jint {
        bridge(ptr).chosen() as jint
    }

    /// 候補の由来 — 読みと表記から（[`yurai_tsv`]）。状態を持たない。
    #[no_mangle]
    pub extern "system" fn Java_jp_yatate_ime_Core_nativeYurai(
        mut env: JNIEnv,
        _class: JClass,
        yomi: jni::objects::JString,
        surface: jni::objects::JString,
    ) -> jstring {
        let yomi: String = match env.get_string(&yomi) {
            Ok(s) => s.into(),
            Err(_) => String::new(),
        };
        let surface: String = match env.get_string(&surface) {
            Ok(s) => s.into(),
            Err(_) => String::new(),
        };
        out(&mut env, &yurai_tsv(&yomi, &surface))
    }

    /// 星の運筆 — 指が觸れた所から (dx, dy) へ動いた時の次の状態（`yatate_core::hoshi`）。初めは 0、
    /// 下の三ビットが段（0 = あ … 4 = お）。通つた點を殘らず順に渡す。
    #[no_mangle]
    pub extern "system" fn Java_jp_yatate_ime_Core_nativeHoshi(
        _env: JNIEnv,
        _class: JClass,
        joutai: jint,
        dx: jni::sys::jfloat,
        dy: jni::sys::jfloat,
    ) -> jint {
        yatate_core::hoshi::susumu(joutai, dx, dy)
    }

    /// 確定した時と同じ正字へ（`yatate_core::seiji::to_seiji`）。候補と打ちかけを確定の前から正字で見せる爲の口。
    #[no_mangle]
    pub extern "system" fn Java_jp_yatate_ime_Core_nativeSeiji(
        mut env: JNIEnv,
        _class: JClass,
        text: jni::objects::JString,
    ) -> jstring {
        let text: String = match env.get_string(&text) {
            Ok(s) => s.into(),
            Err(_) => String::new(),
        };
        out(&mut env, &yatate_core::seiji::to_seiji(&text))
    }

    /// 情緒の色（`yatate_core::iro::tsv`）。`kakareta` は矢立が自分で書いた文だけ。状態を持たない。
    #[no_mangle]
    pub extern "system" fn Java_jp_yatate_ime_Core_nativeIro(
        mut env: JNIEnv,
        _class: JClass,
        kakareta: jni::objects::JString,
        uchikake: jni::objects::JString,
        henkan_chu: jni::sys::jboolean,
    ) -> jstring {
        let kakareta: String = match env.get_string(&kakareta) {
            Ok(s) => s.into(),
            Err(_) => String::new(),
        };
        let uchikake: String = match env.get_string(&uchikake) {
            Ok(s) => s.into(),
            Err(_) => String::new(),
        };
        out(
            &mut env,
            &yatate_core::iro::tsv(&kakareta, &uchikake, henkan_chu != 0),
        )
    }

    /// 注目文節の `index` 番の候補の由来（長押しで見せる）。選びはしない。
    ///
    /// # Safety
    /// `ptr` が生きてゐること。
    #[no_mangle]
    pub unsafe extern "system" fn Java_jp_yatate_ime_Core_nativeCandidateYurai(
        mut env: JNIEnv,
        _class: JClass,
        ptr: jlong,
        index: jint,
    ) -> jstring {
        let s = if index < 0 {
            String::new()
        } else {
            bridge(ptr).candidate_yurai(index as usize)
        };
        out(&mut env, &s)
    }

    #[no_mangle]
    pub extern "system" fn Java_jp_yatate_ime_Core_nativeGojuon(
        mut env: JNIEnv,
        _class: JClass,
    ) -> jstring {
        out(&mut env, &gojuon_tsv())
    }

    #[no_mangle]
    pub extern "system" fn Java_jp_yatate_ime_Core_nativeLines(
        mut env: JNIEnv,
        _class: JClass,
    ) -> jstring {
        out(&mut env, &lines_tsv())
    }

    #[no_mangle]
    pub extern "system" fn Java_jp_yatate_ime_Core_nativeKigou(
        mut env: JNIEnv,
        _class: JClass,
    ) -> jstring {
        out(&mut env, &kigou_tsv())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 橋は合図を落とすだけで、判断は一つもしないこと。
    #[test]
    fn 合図の番号が重複してゐない() {
        let all = [
            ACT_UPDATE,
            ACT_SWALLOW,
            ACT_PASSTHROUGH,
            ACT_COMMIT,
            ACT_COMMIT_THEN_UPDATE,
            ACT_CANCEL,
        ];
        let mut seen = all;
        seen.sort_unstable();
        let n = seen.len();
        let mut dedup = seen.to_vec();
        dedup.dedup();
        assert_eq!(dedup.len(), n, "合図の番号が衝突してゐる");
    }

    fn typed(keys: &str) -> Bridge {
        let mut b = Bridge::new();
        for c in keys.chars() {
            let act = b.henkan_mut().key(c);
            b.absorb(act);
        }
        b
    }

    #[test]
    fn 打鍵から確定まで橋を通る() {
        let mut b = typed("udg^yo2^^ot^4");
        assert_eq!(b.preedit(), "けふはよきてんきなり");
        assert!(b.is_composing());

        // Space（op 0）で変換
        let act = b.henkan_mut().convert();
        assert_eq!(b.absorb(act), ACT_UPDATE);
        assert!(!b.candidates().is_empty(), "候補が取れる");

        // Enter（op 1）で確定 — **旧字はここで定まる**
        let act = b.henkan_mut().commit();
        assert_eq!(b.absorb(act), ACT_COMMIT);
        assert_eq!(b.committed(), "今日は良き天氣なり");
        assert!(!b.is_composing());
    }

    #[test]
    fn 確定文字列は合図の後に取りに来られる() {
        // JNI の返り値は一つなので、合図と文字列を分けてゐる。
        // 合図を返した後に取りに来ても中身が残つてゐること。
        let mut b = typed("0");
        let act = b.henkan_mut().commit();
        assert_eq!(b.absorb(act), ACT_COMMIT);
        assert_eq!(b.committed(), "あ");
        assert_eq!(b.committed(), "あ", "二度読んでも消えない");
    }

    #[test]
    fn 候補は改行区切りで並ぶ() {
        let mut b = typed("udg^yo2^^ot^4");
        let act = b.henkan_mut().convert();
        b.absorb(act);
        let joined = b.candidates();
        let cands: Vec<&str> = joined.split('\n').collect();
        assert!(cands.len() > 1, "控へを含めて二つ以上ある");
        assert!(
            cands.contains(&"けふは"),
            "全部仮名の控へが残つてゐる: {cands:?}"
        );
    }

    #[test]
    fn 覚えは橋を通つて仕舞ひ戻せる() {
        let mut b = Bridge::new();
        let h = b.henkan_mut();
        h.insert_kana("きしや");
        h.convert();
        let i = h
            .candidates()
            .iter()
            .position(|c| c.surface == "記者")
            .expect("記者");
        h.choose(i);
        let a = h.commit();
        b.absorb(a);
        assert_eq!(b.committed(), "記者");
        assert!(b.henkan_mut().take_oboe_dirty());
        let tsv = b.henkan_mut().oboe_tsv();
        let mut c = Bridge::new();
        c.henkan_mut().load_oboe(&tsv);
        c.henkan_mut().insert_kana("きしや");
        c.henkan_mut().convert();
        assert_eq!(c.preedit(), "記者");
        assert!(c.henkan_mut().candidate_is_learned(0));
        let a = c.henkan_mut().forget_candidate(0);
        assert_eq!(c.absorb(a), ACT_UPDATE);
        assert_eq!(c.henkan_mut().oboe_count(), 0);
    }

    #[test]
    fn 綴りの代案は橋を通つて差し替へられ戻せる() {
        let mut b = Bridge::new();
        let a = b.henkan_mut().insert_kana("こんごう");
        b.absorb(a);
        assert_eq!(b.daian(), "", "仮名の段では立たない");
        let a = b.henkan_mut().convert();
        b.absorb(a);
        assert!(b.daian().lines().any(|l| l == "こむがう"), "{}", b.daian());
        assert_eq!(b.swapped_from(), "");
        let a = b.henkan_mut().swap_yomi("こむがう");
        assert_eq!(b.absorb(a), ACT_UPDATE, "確定しない");
        assert_eq!(b.preedit(), "金剛");
        assert_eq!(b.committed(), "", "確定文字列は立たない");
        assert_eq!(b.swapped_from(), "こんごう");
        let a = b.henkan_mut().revert_yomi();
        assert_eq!(b.absorb(a), ACT_UPDATE);
        assert_eq!(b.henkan_mut().yomi(), "こんごう");
        assert_eq!(b.swapped_from(), "");
    }

    #[test]
    fn 注目文節の範囲が取れる() {
        let mut b = typed("udg^yo2^^ot^4");
        let act = b.henkan_mut().convert();
        b.absorb(act);
        let r = b.focus_range();
        let cols: Vec<&str> = r.split('\t').collect();
        assert_eq!(cols.len(), 2, "start\\tlen の形");
        assert_eq!(cols[0], "0", "注目は先頭から始まる");
        assert!(cols[1].parse::<usize>().unwrap() > 0);
    }

    #[test]
    fn 墨の氣配は打つた読みの続きを指す() {
        let mut b = Bridge::new();
        assert!(b.kehai().starts_with("peak\t"), "空でも文の頭の氣配が立つ");
        let act = b.henkan_mut().insert_kana("してゐ");
        b.absorb(act);
        let tsv = b.kehai();
        assert!(tsv.contains("peak\tgyo\tら\n"), "してゐ の次は る: {tsv}");
        assert!(tsv
            .lines()
            .filter(|l| l.starts_with("dan\t"))
            .all(|l| l.split('\t').count() == 7));
    }

    /// **鍵盤の図は核の表を描くだけ**にするための出口。
    #[test]
    fn 五十音の地図が吐ける() {
        let tsv = gojuon_tsv();
        assert!(tsv.contains("あ\tsei\tあ\tい\tう\tえ\tお"), "{tsv}");
        assert!(tsv.contains("か\tdaku\tが\tぎ\tぐ\tげ\tご"), "{tsv}");
        assert!(tsv.contains("は\tko\t"), "は行だけが半濁点を持つ");
        // ゐ・ゑ は第一級（わ行の 1・3 段目）。や行・わ行も五段を空けない
        assert!(tsv.contains("わ\tsei\tわ\tゐ\tう\tゑ\tを"), "{tsv}");
        assert!(tsv.contains("や\tsei\tや\tい\tゆ\tえ\tよ"), "{tsv}");
        // 全 10 行と踊り字の行が清音の面を持つ
        assert_eq!(tsv.lines().filter(|l| l.contains("\tsei\t")).count(), 11);
        // 踊り字の行 — 書き下ろしで ゝ・ヽ・〳〵、右へ逸らせば濁る
        assert!(tsv.contains("ゝ\tsei\tゝ\tヽ\t〳〵\t\t\n"), "{tsv}");
        assert!(tsv.contains("ゝ\tdaku\tゞ\tヾ\t〴〵\t\t\n"), "{tsv}");
    }

    /// 候補の由来 — Apple の殻の `yatate_yurai` と同じ形で吐くこと。
    #[test]
    fn 由来はふりがなと出典を返す() {
        let t = yurai_tsv("こむがう", "金剛");
        assert!(t.starts_with("金剛\tこむがう\n"), "{t}");
        assert!(t.contains("\nruby\t金\tこむ\n"), "{t}");
        assert!(t.contains("\nruby\t剛\tがう\n"), "{t}");
        assert!(t.contains("\nsrc\tjion\t"), "{t}");
        assert!(
            t.lines().filter(|l| l.starts_with("src\t")).count() >= 1,
            "出典が一行以上ある: {t}"
        );
    }

    #[test]
    fn 由来は表記が空なら空() {
        assert_eq!(yurai_tsv("", ""), "");
        assert_eq!(yurai_tsv("こむがう", ""), "");
        // 読みが空でも表記があれば、表記を丸ごと一つにして返す（落ちない）
        assert!(yurai_tsv("", "金剛").starts_with("金剛\t\n"));
    }

    /// 長押しした候補の由来は、**注目文節の読み**で引かれること。
    #[test]
    fn 変換中の候補の由来が取れる() {
        let mut b = Bridge::new();
        assert_eq!(b.candidate_yurai(0), "", "変換前は候補が無い");

        let act = b.henkan_mut().insert_kana("こむがう");
        b.absorb(act);
        let act = b.henkan_mut().convert();
        b.absorb(act);
        let joined = b.candidates();
        let cands: Vec<&str> = joined.split('\n').collect();
        let i = cands
            .iter()
            .position(|c| *c == "金剛")
            .unwrap_or_else(|| panic!("金剛が候補に無い: {cands:?}"));
        let t = b.candidate_yurai(i);
        assert!(t.starts_with("金剛\tこむがう\n"), "{t}");
        assert!(t.contains("\nruby\t剛\tがう\n"), "{t}");
        assert!(t.contains("\nsrc\t"), "{t}");

        assert_eq!(b.candidate_yurai(cands.len()), "", "範囲外は空");
    }

    #[test]
    fn 行の並びが核の順である() {
        let t = lines_tsv();
        assert!(t.contains("first\tあ\tか\tさ\tた\tな"), "{t}");
        assert!(t.contains("second\tは\tま\tや\tら\tわ"), "{t}");
        assert!(t.contains("extra\tゝ\n"), "{t}");
    }

    /// 硝子の踊り字の鍵で積んだ符号は、開いた読みで変換される（こ ゝ ろ → 心）。
    #[test]
    fn 踊り字を積んで変換できる() {
        let mut b = Bridge::new();
        for k in ["こ", "ゝ", "ろ"] {
            let act = b.henkan_mut().insert_kana(k);
            b.absorb(act);
        }
        let act = b.henkan_mut().convert();
        b.absorb(act);
        let joined = b.candidates();
        assert!(joined.split('\n').any(|c| c == "心"), "{joined}");
    }
}
