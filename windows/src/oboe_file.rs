//! 覚えのファイル — 打ち手が選び直した変換（読みと字だけ・[`yatate_core::oboe`]）を
//! この端末だけの領域（`%LOCALAPPDATA%\Yatate\oboe.tsv`）に仕舞ふ。外へは送らない。
//! `%APPDATA%`（Roaming）は移動プロファイルで別の機械へ同期されるので使はない。
//!
//! TIP は入力欄を持つ**アプリのプロセスごと**に読み込まれるので、覚えはプロセスの数だけ
//! 写しができる。そこで変換を始める前にファイルが替はつてゐないかを見て読み直し、
//! 覚えが変はつたらすぐ書く。ファイルを消せば覚えは空に戻る（全部忘れる手段）。
//!
//! 書けない場所（隔離されたアプリ等）では黙つて諦める——覚えが残らないだけで、打鍵は止めない。
//! OS に依らない（`std::fs` だけ）ので Linux で試験できる。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use yatate_core::henkan::Henkan;

/// 覚えのファイル。最後に読んだ／書いた時の更新時刻を持つ。
#[derive(Debug)]
pub struct OboeFile {
    path: Option<PathBuf>,
    seen: Option<SystemTime>,
}

impl OboeFile {
    /// `%LOCALAPPDATA%\Yatate\oboe.tsv`（この端末だけ・移動プロファイルで同期されない）。
    /// `LOCALAPPDATA` が無ければ仕舞はない（`APPDATA` へは落ちない）。
    pub fn local_appdata() -> Self {
        Self::from_env(std::env::var_os("LOCALAPPDATA"))
    }

    fn from_env(dir: Option<std::ffi::OsString>) -> Self {
        let path = dir
            .filter(|d| !d.is_empty())
            .map(|d| PathBuf::from(d).join("Yatate").join("oboe.tsv"));
        Self { path, seen: None }
    }

    /// 決まつた場所（試験用）。
    pub fn at(path: &Path) -> Self {
        Self {
            path: Some(path.to_path_buf()),
            seen: None,
        }
    }

    fn mtime(&self) -> Option<SystemTime> {
        let p = self.path.as_ref()?;
        std::fs::metadata(p).and_then(|m| m.modified()).ok()
    }

    /// ファイルが前に見た時から替はつてゐれば（消されてゐれば空として）読み直して核へ渡す。
    /// 読み直したら `true`。
    pub fn refresh(&mut self, henkan: &mut Henkan) -> bool {
        if self.path.is_none() {
            return false;
        }
        let now = self.mtime();
        if now == self.seen {
            return false;
        }
        let text = self
            .path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        henkan.load_oboe(&text);
        self.seen = now;
        true
    }

    /// 覚えが変はつてゐれば書く。書けたら `true`。
    pub fn save_if_dirty(&mut self, henkan: &mut Henkan) -> bool {
        if !henkan.take_oboe_dirty() {
            return false;
        }
        let Some(p) = self.path.clone() else {
            return false;
        };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // 途中で切れても壊れないやう、隣に書いてから差し替へる
        let tmp = p.with_extension("tsv.tmp");
        let ok =
            std::fs::write(&tmp, henkan.oboe_tsv()).is_ok() && std::fs::rename(&tmp, &p).is_ok();
        if ok {
            self.seen = self.mtime();
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yatate_core::henkan::Act;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("yatate-oboe-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn pick(h: &mut Henkan, yomi: &str, surface: &str) {
        h.insert_kana(yomi);
        h.convert();
        let i = h
            .candidates()
            .iter()
            .position(|c| c.surface == surface)
            .expect(surface);
        h.choose(i);
        assert!(matches!(h.commit(), Act::Commit(_)));
    }

    #[test]
    fn 書いて別のプロセスの核が読み直せる() {
        let d = dir("share");
        let path = d.join("Yatate").join("oboe.tsv");
        let mut a = Henkan::new();
        let mut fa = OboeFile::at(&path);
        fa.refresh(&mut a);
        pick(&mut a, "こむがう", "混合");
        assert!(fa.save_if_dirty(&mut a));
        assert!(!fa.save_if_dirty(&mut a), "変はらなければ書かない");

        let mut b = Henkan::new();
        let mut fb = OboeFile::at(&path);
        assert!(fb.refresh(&mut b));
        assert!(!fb.refresh(&mut b), "替はつてゐなければ読まない");
        b.insert_kana("こむがう");
        b.convert();
        assert_eq!(b.preedit(), "混合");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ファイルを消せば覚えは空に戻る() {
        let d = dir("gone");
        let path = d.join("oboe.tsv");
        let mut a = Henkan::new();
        let mut fa = OboeFile::at(&path);
        pick(&mut a, "こむがう", "混合");
        fa.save_if_dirty(&mut a);
        std::fs::remove_file(&path).unwrap();
        assert!(fa.refresh(&mut a));
        assert_eq!(a.oboe_count(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 置き場はこの端末だけの領域で移動プロファイルへは置かない() {
        let f = OboeFile::from_env(Some(r"C:\Users\a\AppData\Local".into()));
        let p = f.path.unwrap();
        assert!(p.starts_with(r"C:\Users\a\AppData\Local"), "{p:?}");
        assert!(p.ends_with("oboe.tsv"));
        assert!(
            OboeFile::from_env(None).path.is_none(),
            "APPDATA へは落ちない"
        );
        assert!(OboeFile::from_env(Some("".into())).path.is_none());
        let src = include_str!("oboe_file.rs");
        let roaming = ["var_os(\"", "APPDATA\")"].concat();
        assert!(!src.contains(&roaming), "Roaming を読まない");
    }

    #[test]
    fn 置き場が無ければ何もしない() {
        let mut f = OboeFile {
            path: None,
            seen: None,
        };
        let mut h = Henkan::new();
        pick(&mut h, "こむがう", "混合");
        assert!(!f.save_if_dirty(&mut h));
        assert!(!f.refresh(&mut h));
    }
}
