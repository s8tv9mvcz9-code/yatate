//! 足す語（`scripts/import_ipadic.py` の候補）を、歴史的假名遣ひの綴りが典據で決まる物だけに絞る。
//!
//!     cargo run --release --features kenkyu --example goi_shirabe -- 候補.tsv > goi.tsv
//!
//! 候補は `讀み（現代假名遣ひ）<TAB>表記<TAB>品詞ID<TAB>尻の動かない假名の數`。核の關門（`rekishi_ok`）は、違ふ綴りの證が
//! 無い語を其の儘通す。元からの語には其れで良いが、足す語では「分からない」を通すと、現代の綴りで漢字へ屆く語が
//! 紛れる。此處で一語づつ見て、分からない語は足さない。
//!
//! 採るのは次のどれか:
//! - 字音: 字音の表（『廣韻』と規則・例外の表）に綴りがちやうど適ふ漢語。綴りが現代と違へば、其の綴りでだけ立つ
//! - ルビ: 青空文庫のルビが、其の語を其の讀みで知つてゐる
//! - 同じ: 讀みに、舊い綴りと違ひ得る假名が無い
use std::collections::BTreeMap;
use yatate_core::jisho::{self, jion, rekishi_ok};
use yatate_core::kyuji::to_kyuji;

/// 並の字にした讀み。
fn nami(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'っ' => 'つ',
            'ゃ' => 'や',
            'ゅ' => 'ゆ',
            'ょ' => 'よ',
            c => c,
        })
        .collect()
}

/// 舊い綴りと違ひ得る假名が在るか。`o` は尻の、動かないと分かつてゐる假名の數。
fn yure(yomi: &str, hyouki: &str, o: usize) -> bool {
    let c: Vec<char> = yomi.chars().collect();
    let c = &c[..c.len() - o.min(c.len())];
    let kana = c.iter().enumerate().any(|(i, k)| match k {
        'い' | 'え' | 'お' | 'じ' | 'ず' | 'ぢ' | 'づ' => true,
        'わ' | 'う' => i > 0,
        _ => false,
    });
    // 字音の くわ・ぐわ と、-m の「む」（現代の か・が・ん に隱れる）
    kana || hyouki.chars().any(|k| {
        jion::readings(k).unwrap_or(&[]).iter().any(|r| {
            let gen = r
                .replace("くわ", "か")
                .replace("ぐわ", "が")
                .replace("くゑ", "け")
                .replace("ぐゑ", "げ");
            let gen = gen
                .strip_suffix('む')
                .filter(|g| !g.is_empty())
                .map_or(gen.clone(), |g| format!("{g}ん"));
            gen != **r && nami(yomi).contains(&gen)
        })
    })
}

fn main() {
    let path = std::env::args().nth(1).expect("候補の道を渡す");
    let mut kazu: BTreeMap<&str, usize> = BTreeMap::new();
    println!(
        "# IPADIC から、普段の言葉の辭書に無く、歴史的假名遣ひの綴りが典據で決まる語だけを足した表"
    );
    println!("# 讀み（現代假名遣ひ）・表記（新字体）・品詞 ID。引く時は歴史的假名遣ひの讀みでだけ立つ（jisho::rekishi_ok）");
    println!(
        "# 出所: PyPI の ipadic 1.0.0（mecab-ipadic 2.7.0-20070801）。許諾は同じ場所の COPYING。"
    );
    println!("# 作り方: scripts/import_ipadic.py → core/examples/goi_shirabe.rs");
    let miru = std::env::var_os("MIRU").is_some();
    for l in std::fs::read_to_string(path).unwrap().lines() {
        let p: Vec<&str> = l.split('\t').collect();
        let (yomi, hyouki, cid, o) = (p[0], p[1], p[2], p[3].parse::<usize>().unwrap());
        let nami_y = nami(yomi);
        let kanji = hyouki
            .chars()
            .all(|c| matches!(c, '\u{4E00}'..='\u{9FFF}' | '々'));
        let word = jisho::Word {
            yomi: "",
            surface: Box::leak(hyouki.to_string().into_boxed_str()),
            cost: 0,
            pos: jisho::Pos::Jiritsu,
            lcid: cid.parse().unwrap(),
            rcid: cid.parse().unwrap(),
            mid: jisho::gendai::NO_MID,
            bungo: false,
        };
        let fk = to_kyuji(hyouki);
        let na = if kanji && jion::judge(hyouki, &nami_y) == jion::Judge::Fit {
            "字音・同じ綴り"
        } else if kanji && !jion::tsuzuri(hyouki, yomi).is_empty() {
            // 現代の綴りを關門が塞ぐ物だけ
            if [yomi, &nami_y].iter().any(|y| rekishi_ok(&word, y)) {
                "×違ふ綴りだが塞がらない"
            } else {
                "字音・違ふ綴り"
            }
        } else if !yure(yomi, hyouki, o) {
            "違ひ得る假名が無い"
        } else if jisho::lookup_bungo(yomi)
            .iter()
            .any(|w| to_kyuji(w.surface) == fk)
        {
            "ルビ"
        } else if !rekishi_ok(&word, &nami_y) {
            "×關門が塞ぐ"
        } else {
            "×分からない"
        };
        *kazu.entry(na).or_default() += 1;
        if miru {
            println!("{na}\t{yomi}\t{hyouki}");
        } else if !na.starts_with('×') {
            println!("{yomi}\t{hyouki}\t{cid}");
        }
    }
    eprintln!("{kazu:#?}");
}
