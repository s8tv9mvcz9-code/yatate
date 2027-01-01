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
use std::collections::{BTreeMap, HashMap};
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

/// 語の部分（漢字の竝び＋假名）の、典據の在る舊い讀み。
struct Bubun {
    /// 青空文庫のルビ（表記 → 讀み）
    rubi: HashMap<String, Vec<String>>,
    /// 用言の漢字の所（拂）→ 其の讀み（はら）と、續く送り假名の頭の字（ふ）
    miki: HashMap<String, Vec<(String, char)>>,
}

/// 送り假名の一字を、現代の綴りに。
fn tatamu(c: char) -> char {
    match c {
        'は' => 'わ',
        'ひ' | 'ゐ' => 'い',
        'ふ' => 'う',
        'へ' | 'ゑ' => 'え',
        'ほ' | 'を' => 'お',
        'ぢ' => 'じ',
        'づ' => 'ず',
        c => c,
    }
}

/// 重ねずに足す。
fn tasu(out: &mut Vec<String>, h: String) {
    let h = nami(&h);
    if !out.contains(&h) {
        out.push(h);
    }
}

fn kanji_ka(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '々')
}

/// 現代の綴りへ疊んで同じか。
fn onaji(kyu: &str, gen: &str) -> bool {
    let g = nami(gen);
    jisho::to_modern(kyu, true).iter().any(|m| nami(m) == g)
}

impl Bubun {
    fn new() -> Self {
        let mut rubi: HashMap<String, Vec<String>> = HashMap::new();
        jisho::bungo_for_each(&mut |w| {
            let v = rubi.entry(to_kyuji(w.surface)).or_default();
            if !v.iter().any(|x| x == w.yomi) {
                v.push(w.yomi.to_string());
            }
        });
        let mut miki: HashMap<String, Vec<(String, char)>> = HashMap::new();
        for (h, ys) in &rubi {
            let kan: String = h.chars().take_while(|&c| kanji_ka(c)).collect();
            let okuri = &h[kan.len()..];
            let Some(o) = okuri.chars().next() else {
                continue;
            };
            for m in ys.iter().filter_map(|y| y.strip_suffix(okuri)) {
                let v = miki.entry(kan.clone()).or_default();
                if !v.contains(&(m.to_string(), o)) {
                    v.push((m.to_string(), o));
                }
            }
        }
        Bubun { rubi, miki }
    }

    /// 連濁しない部分 `hyouki` を `yomi`（現代の綴り）と讀む時の、舊い綴り。典據が無ければ空。
    fn sei(&self, hyouki: &str, yomi: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let kanji = hyouki
            .chars()
            .all(|c| matches!(c, '\u{4E00}'..='\u{9FFF}' | '々'));
        if let Some(v) = self.rubi.get(&to_kyuji(hyouki)) {
            v.iter()
                .filter(|r| onaji(r, yomi))
                .for_each(|r| tasu(&mut out, r.clone()));
        }
        // ルビに在る語は、ルビに從ふ（字音の揺れを混ぜない）
        if kanji && jion::judge(hyouki, &nami(yomi)) == jion::Judge::Fit {
            tasu(&mut out, yomi.to_string());
        } else if kanji {
            jion::tsuzuri(hyouki, yomi)
                .into_iter()
                .for_each(|h| tasu(&mut out, h));
        }
        // 送り假名の在る語は、同じ漢字の用言のルビから幹の讀みと行を採る（拂ふ が在れば 拂わ・拂え は 拂は・拂へ）
        if out.is_empty() && !kanji {
            let kan: String = hyouki.chars().take_while(|&c| kanji_ka(c)).collect();
            let okuri: Vec<char> = nami(&hyouki[kan.len()..]).chars().collect();
            let y = nami(yomi);
            let gokei = |o: char| "はひふへ".contains(o);
            for (m, _) in self.miki.get(&to_kyuji(&kan)).into_iter().flatten() {
                let ato: String = okuri.iter().collect();
                let Some(mk) = y
                    .strip_suffix(&ato)
                    .filter(|k| !k.is_empty() && onaji(m, k))
                else {
                    continue;
                };
                let _ = mk;
                // 其の幹に續く送り假名の頭
                let gyou: Vec<char> = self.miki[&to_kyuji(&kan)]
                    .iter()
                    .filter(|x| x.0 == *m)
                    .map(|x| x.1)
                    .collect();
                let Some(&o) = okuri.first() else { continue };
                let ha = gyou.iter().any(|&g| gokei(g));
                let atama = if gyou.contains(&o) && !"いうえお".contains(o) {
                    o
                } else if let Some(&g) = gyou.iter().find(|&&g| g != o && tatamu(g) == o) {
                    g
                } else if ha && "わいうえ".contains(o) {
                    match o {
                        'わ' => 'は',
                        'い' => 'ひ',
                        'う' => 'ふ',
                        _ => 'へ',
                    }
                } else if gyou.contains(&o) || !"わいうえおじず".contains(o) {
                    o
                } else {
                    continue;
                };
                // 二字目からは、舊い綴りと違ひ得る假名の無い物だけ
                if okuri[1..].iter().any(|c| "わいうえおじず".contains(*c)) {
                    continue;
                }
                let ato: String = okuri[1..].iter().collect();
                tasu(&mut out, format!("{m}{atama}{ato}"));
            }
        }
        // 核が、典據の表と送り假名の規則で舊い綴りを知つてゐる語（拂う → 拂ふ・囘れ → まはれ・鹽 → しほ）
        if out.is_empty() {
            for w in jisho::gendai::lookup(yomi) {
                if to_kyuji(w.surface) == to_kyuji(hyouki) && !rekishi_ok(&w, yomi) {
                    if let Some(h) =
                        jisho::rekishi_yomi(&w).filter(|h| onaji(h, yomi) && nami(h) != nami(yomi))
                    {
                        tasu(&mut out, h);
                    }
                }
            }
        }
        // 舊い綴りと違ひ得る假名の無い語は、辭書に在れば其の儘
        let aru = jisho::gendai::lookup(yomi)
            .iter()
            .any(|w| to_kyuji(w.surface) == to_kyuji(hyouki));
        if out.is_empty() && aru && !yure(yomi, hyouki, 0) {
            out.push(nami(yomi));
        }
        out
    }

    /// 後に付く部分は、頭が濁る事が在る（漬け つけ → づけ・縁 ふち → ぶち）。
    fn yomu(&self, hyouki: &str, yomi: &str, atama: bool) -> Vec<String> {
        let mut out = self.sei(hyouki, yomi);
        if !atama {
            const DAKU: &str =
                "がかぎきぐくげけごこざさじしずすぜせぞそだたじちずつでてどとばはびひぶふべへぼほ";
            const NARU: &str =
                "がかぎきぐくげけごこざさじしずすぜせぞそだたぢちづつでてどとばはびひぶふべへぼほ";
            let d: Vec<char> = DAKU.chars().collect();
            let n: Vec<char> = NARU.chars().collect();
            let Some(k) = yomi.chars().next() else {
                return out;
            };
            for i in (0..d.len()).step_by(2).filter(|&i| d[i] == k) {
                let sumi = format!("{}{}", d[i + 1], &yomi[k.len_utf8()..]);
                for h in self.sei(hyouki, &sumi) {
                    let mut c = h.chars();
                    c.next();
                    let h = format!("{}{}", n[i], c.as_str());
                    if !out.contains(&h) {
                        out.push(h);
                    }
                }
            }
        }
        out
    }

    /// 語を二つか三つに分け、どの部分にも典據が在つて、起こした綴りが一つに決まれば返す（綴りと、送り假名を直した表記）。
    fn okosu(&self, hyouki: &str, yomi: &str) -> Option<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        self.waru(hyouki, yomi, 0, String::new(), String::new(), &mut out);
        out.sort();
        out.dedup();
        match &out[..] {
            [x] => Some(x.clone()),
            _ => None,
        }
    }

    fn waru(
        &self,
        hyouki: &str,
        yomi: &str,
        n: usize,
        kyu: String,
        kaki: String,
        out: &mut Vec<(String, String)>,
    ) {
        let is_kanji = |c: char| matches!(c, '\u{4E00}'..='\u{9FFF}' | '々');
        if hyouki.is_empty() {
            if yomi.is_empty() && n > 1 {
                out.push((kyu, kaki));
            }
            return;
        }
        if n == 3 || yomi.is_empty() {
            return;
        }
        for (i, _) in hyouki.char_indices().skip(1).chain([(hyouki.len(), ' ')]) {
            let (a, ato) = hyouki.split_at(i);
            // 部分は漢字で始まる。送り假名の途中では切らない
            if !a.starts_with(is_kanji)
                || !(ato.is_empty() || ato.starts_with(is_kanji))
                || n == 0 && a == hyouki
            {
                continue;
            }
            for (j, _) in yomi.char_indices().skip(1).chain([(yomi.len(), ' ')]) {
                let (y, nokori) = yomi.split_at(j);
                if ato.is_empty() != nokori.is_empty() {
                    continue;
                }
                for h in self.yomu(a, y, n == 0) {
                    // 送り假名を舊い綴りに
                    let k = a.chars().rev().take_while(|&c| !is_kanji(c)).count();
                    let hc: Vec<char> = h.chars().collect();
                    if k > hc.len() {
                        continue;
                    }
                    let kan: String = a.chars().take(a.chars().count() - k).collect();
                    let okuri: String = hc[hc.len() - k..].iter().collect();
                    self.waru(
                        ato,
                        nokori,
                        n + 1,
                        format!("{kyu}{h}"),
                        format!("{kaki}{kan}{okuri}"),
                        out,
                    );
                }
            }
        }
    }
}

fn main() {
    let bubun = Bubun::new();
    // 部分から起こした語は、舊い綴りの讀みで別の表へ
    let mut kyu: Vec<String> = Vec::new();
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
            // 現代の綴りを關門が塞ぐ物だけ。字の境の促音を「つ」と打つだけの違ひ（卓見 たつけん）は現代の綴りではない
            let sokuon = jion::tsuzuri(hyouki, yomi)
                .iter()
                .any(|h| jisho::sokuon_onaji(&nami(h), &nami_y));
            if rekishi_ok(&word, yomi) || !sokuon && rekishi_ok(&word, &nami_y) {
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
        } else if let Some((h, k)) = bubun.okosu(hyouki, yomi) {
            kyu.push(format!("{h}\t{k}\t{cid}"));
            "×部分から"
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
    if let Some(p) = std::env::args().nth(2) {
        kyu.sort();
        kyu.dedup();
        std::fs::write(p, kyu.join("\n") + "\n").unwrap();
    }
}
