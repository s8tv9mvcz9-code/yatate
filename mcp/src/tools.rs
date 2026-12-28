//! 道具（MCP の tools）— 核を呼んで、模型に見せる文と画面に渡す構造の二つに包む。
//!
//! どの道具も**決定的**で、外へ通信しない・ファイルを書かない・言語モデルを呼ばない。
//! 結果は二つに分けて返す（MCP Apps の約束）:
//!
//! - `content` … 模型が読む短い文（画面を描けない客でもこれで足りる）
//! - `structuredContent` … 画面（`ui://yatate/fudezukue.html`）が描く構造。`kind` で場面を分ける
//!
//! 既定は**旧字旧仮名**。表記は核の確定と同じく旧字体へ定めてから返す
//! （`yatate_core::to_kyuji`）。新字体の字面が要るときだけ `shinji` を見る。

use serde_json::{json, Value};
use yatate_core::bunsetsu::{self, Bunsetsu};
use yatate_core::hokan::{self, Kanazukai};
use yatate_core::iro;
use yatate_core::jisho;
use yatate_core::kehai::{self, KeyId};
use yatate_core::kyuji::{is_ambiguous, to_kyuji};
use yatate_core::sakubun::{kaku, kenten, Buntai, Hyouki};
use yatate_core::seiji;
use yatate_core::yurai::{self, Yurai};

use crate::jigata;

/// 画面の資源。全ての道具が同じ一枚（文机）を指す——場面は `structuredContent.kind` で切り替へる。
pub const UI_URI: &str = "ui://yatate/fudezukue.html";

/// 変換に渡せる読みの長さの上限（字）。格子は読みの長さに比例して重くなるので、
/// 公開の口（LAN）で一度に張れる大きさを縛る。bungo-rag の `MAX_KANA_CHARS` と同じ値。
pub const MAX_YOMI: usize = 200;
/// 作文・検点・旧字に渡せる文の長さの上限（字）。bungo-rag の `MAX_MESSAGE_CHARS` と同じ値。
pub const MAX_TEXT: usize = 4000;
/// 補完の候補の本数の上限。
pub const MAX_LIMIT: usize = 20;

/// 道具の誤り（入力が約束に合はない）。`isError: true` の結果として返す
/// ——JSON-RPC の誤りにしないのは、模型が読んで直せるやうにするため（MCP の tools の約束）。
#[derive(Debug, PartialEq, Eq)]
pub struct ToolError(pub String);

type Out = Result<Value, ToolError>;

/// 道具の一覧（`tools/list`）。並びは固定（2026-07-28 は決定的な順を求める）。
pub fn list() -> Vec<Value> {
    let ui = json!({ "ui": { "resourceUri": UI_URI }, "ui/resourceUri": UI_URI });
    let ro = json!({
        "readOnlyHint": true,
        "destructiveHint": false,
        "idempotentHint": true,
        "openWorldHint": false
    });
    let mk = |name: &str, title: &str, desc: &str, schema: Value| {
        json!({
            "name": name,
            "title": title,
            "description": desc,
            "inputSchema": schema,
            "annotations": ro,
            "_meta": ui,
        })
    };
    vec![
        mk(
            "henkan",
            "変換（仮名→漢字仮名交じり）",
            "歴史的仮名遣ひの読み（ひらがな）を、旧字旧仮名の漢字仮名交じり文へ変換する。\
             文節ごとの候補を返すので、候補の選び直しと区切りの直しができる。\
             例: 「けふはよきてんきなり」→「今日は良き天氣なり」。字音仮名遣ひ（くわ・かう・む）も読む。",
            json!({
                "type": "object",
                "properties": {
                    "yomi": { "type": "string", "description": "歴史的仮名遣ひの読み（ひらがな。カタカナは平仮名へ寄せる）。200 字まで。" },
                    "context": { "type": "string", "description": "前に書いた文（任意）。同じ読みの語（同音の語）は、この文に在る方を選ぶ（「返還を求め」の後の へんくわん → 返還）。" },
                    "segmentation": {
                        "type": "array", "items": { "type": "string" },
                        "description": "区切りを固定するときの文節ごとの読み。繋げると yomi に一致しなければならない。"
                    }
                },
                "required": ["yomi"],
                "additionalProperties": false
            }),
        ),
        mk(
            "hokan",
            "補完（続きの予測）",
            "打ちかけの読みを語の頭とみて伸ばす（予測）。読みが空なら、確定した文の続きに来やすい語を出す。\
             書き手の仮名遣ひ（歴史的／現代）を文から見分け、歴史的仮名遣ひの書き手には口語の形を出さない。",
            json!({
                "type": "object",
                "properties": {
                    "context": { "type": "string", "description": "カーソルより前の確定した文。" },
                    "yomi": { "type": "string", "description": "打つてゐる読み（ひらがな）。無ければ空。" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_LIMIT, "description": "候補の本数（既定 8）。" }
                },
                "additionalProperties": false
            }),
        ),
        mk(
            "sakubun",
            "作文（文体と表記を選んで書く）",
            "文を、選んだ文体と表記で書き直す。文体（buntai）と表記（hyouki）は別の軸で、四通りのどれでもよい。\
             既定は文体そのまま・正字正かな（口語の文は口語のまま、仮名遣ひと字体だけ正字正かなへ。思います→思ひます、国→國）。\
             buntai に bungo を渡すと文語体へ（文末・語彙・連体も。思います→思ふ）。\
             hyouki に shinji を渡すと新字新かなへ — 正字正かなを読み慣れない人に渡すための対外向けのコンバータ\
             （「常用漢字表」の字体・「現代仮名遣い」。思ひます→思います、國→国。文体は変へない）。\
             直した箇所の一覧も返す。決定的な規則で書き直すので、意味の解釈はしない。",
            json!({
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "書き直す文（4000 字まで）。" },
                    "buntai": { "type": "string", "enum": ["mama", "bungo"], "description": "mama＝文体はそのまま（既定）、bungo＝文語体へ。" },
                    "hyouki": { "type": "string", "enum": ["seiji", "shinji"], "description": "seiji＝正字正かな（既定）、shinji＝新字新かな（対外向けのコンバータ）。" },
                    "ookaki": { "type": "boolean", "description": "正字正かなの時、平仮名の促音・拗音を並の字で書く（言つた・ちよつと）。既定 true。false で小書き（言った・ちょっと）のまま。片仮名の小書き（シャツ・チェック・ティー）はどちらでも書いた通りに残す。" },
                    "odoriji": { "type": "boolean", "description": "正字正かなの時、踊り字で書く（人々・こゝろ・たゞ・いろ〳〵。一語の中だけ、引用の中は触らない）。既定 true。false で開いたまま。" }
                },
                "required": ["text"],
                "additionalProperties": false
            }),
        ),
        mk(
            "kenten",
            "検点（文語の添削）",
            "文の中に残つた口語・新字体・現代仮名遣ひを位置つきで返す（bungo-rag のリンタと同じ判定）。\
             本物の旧字旧仮名は咎めない（精度優先）。",
            json!({
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "検める文（4000 字まで）。" }
                },
                "required": ["text"],
                "additionalProperties": false
            }),
        ),
        mk(
            "kyuji",
            "旧字（新字体→旧字体）",
            "新字体を旧字体へ置き換へる（国→國・学→學）。一つの新字が複数の正字に分かれる字\
             （弁・予・余・欠・芸）は國語の規則表の語に当たれば語の正字へ（弁護→辯護・予定→豫定）、\
             当たらなければ置き換へず、候補と注を返す。",
            json!({
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "置き換へる文（4000 字まで）。" }
                },
                "required": ["text"],
                "additionalProperties": false
            }),
        ),
        mk(
            "jibiki",
            "字引（読み→表記）",
            "読みちやうどで辞書を引き、表記を確からしい順に返す。文語の収穫辞書（青空文庫）と\
             普段の言葉の辞書（azooKey）を合はせて引き、歴史的仮名遣ひの読みは現代の綴りへ寄せても引く。",
            json!({
                "type": "object",
                "properties": {
                    "yomi": { "type": "string", "description": "読み（ひらがな）。" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "本数（既定 20）。" }
                },
                "required": ["yomi"],
                "additionalProperties": false
            }),
        ),
        mk(
            "yurai",
            "由來（ふりがなと出典）",
            "候補の由来を返す: 表記の字ごとのふりがな（歴史的仮名遣ひ）と、拠つた辞書・規則\
             （文語の辞書＝青空文庫のルビ／普段の言葉の辞書＝azooKey、契沖の仮名遣ひ、文語の活用、\
             宣長の字音仮名遣ひ＝『廣韻』の音韻地位と國語の規則表の行、新字体→旧字体の対応表）。\
             henkan・hokan・jibiki の候補にも同じものが `yurai` として付く。例: こむがう・金剛 → 金 こむ・剛 がう。",
            json!({
                "type": "object",
                "properties": {
                    "yomi": { "type": "string", "description": "読み（ひらがな。歴史的仮名遣ひのまま）。" },
                    "surface": { "type": "string", "description": "候補の表記（新字体でも旧字体でもよい）。" }
                },
                "required": ["yomi", "surface"],
                "additionalProperties": false
            }),
        ),
        mk(
            "kehai",
            "墨の氣配（次の一字の分布）",
            "打ちかけの文の次に來やすい仮名を、五十音の行ごとの墨の濃淡（0〜1）と、行の中の段の濃淡で返す。\
             正かなの讀みの並びから數へた決定的な分布で、鍵盤の「墨の氣配」と同じもの。\
             最も濃い行（筆脈の先）も返す。觀測が少なければ何も描かない（無地）。",
            json!({
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "カーソルより前の文（末尾の四字まで見る）。空なら文の書き出し。" }
                },
                "additionalProperties": false
            }),
        ),
        mk(
            "jouchou",
            "情調の色（共感覺）",
            "文の情調を 13 の情調（春光・月影・哀愁…）の分布として量り、日本の傳統色に寫す（Oklab で混ぜ、最も近い色の名を與へる）。\
             最も強い情調の和柄と、畫面を染める一揃ひ（some）も返す。情景の語が無ければ白磁・無地。bungo-rag の共感覺と同じ表と手順。",
            json!({
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "量る文（4000 字まで）。" }
                },
                "required": ["text"],
                "additionalProperties": false
            }),
        ),
        mk(
            "jigata",
            "字形（康熙字典の字形の畫像）",
            "字を康熙字典以來の活字の字形（一點明體）で描いた SVG の道を返す（漢の旁の上は廿）。\
             外の資源を讀めない畫面でも、この道を竝べれば同じ字形で出せる。書體はこの機械に在るときだけ使へる。",
            json!({
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "描く字（200 字まで）。" }
                },
                "required": ["text"],
                "additionalProperties": false
            }),
        ),
        mk(
            "fudezukue",
            "文机（画面を開く）",
            "矢立の文机（縦書き・升目の作業画面）を開く。変換・補完・作文・検点・旧字を画面の中で続けて使へる。\
             text を渡すとその文を載せて開く。",
            json!({
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "最初に載せる文（任意）。" }
                },
                "additionalProperties": false
            }),
        ),
    ]
}

/// 道具を呼ぶ。`Ok` は CallToolResult（`isError` を含む）、`Err` は道具の名が無いとき。
pub fn call(name: &str, args: &Value) -> Option<Value> {
    let r = match name {
        "henkan" => henkan(args),
        "hokan" => hokan_tool(args),
        "sakubun" => sakubun(args),
        "kenten" => kenten_tool(args),
        "kyuji" => kyuji(args),
        "jibiki" => jibiki(args),
        "yurai" => yurai_tool(args),
        "kehai" => kehai_tool(args),
        "jouchou" => jouchou_tool(args),
        "jigata" => jigata_tool(args),
        "fudezukue" => fudezukue(args),
        _ => return None,
    };
    Some(match r {
        Ok(v) => v,
        Err(ToolError(msg)) => json!({
            "content": [{ "type": "text", "text": msg }],
            "isError": true
        }),
    })
}

fn result(text: String, structured: Value) -> Out {
    Ok(json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": structured,
        "isError": false
    }))
}

// ── 引数 ─────────────────────────────────────────────────────

fn str_arg<'a>(args: &'a Value, key: &str, required: bool) -> Result<&'a str, ToolError> {
    match args.get(key) {
        Some(Value::String(s)) => Ok(s),
        None | Some(Value::Null) if !required => Ok(""),
        None | Some(Value::Null) => Err(ToolError(format!("引数 {key} が要る。"))),
        Some(_) => Err(ToolError(format!("引数 {key} は文字列で渡す。"))),
    }
}

fn limit_arg(args: &Value, default: usize, max: usize) -> Result<usize, ToolError> {
    match args.get("limit") {
        None | Some(Value::Null) => Ok(default),
        Some(v) => match v.as_u64() {
            Some(n) if n >= 1 && n as usize <= max => Ok(n as usize),
            _ => Err(ToolError(format!("limit は 1 から {max} までの整数。"))),
        },
    }
}

fn check_len(s: &str, max: usize, what: &str) -> Result<(), ToolError> {
    let n = s.chars().count();
    if n > max {
        Err(ToolError(format!(
            "{what}が長すぎる（{n} 字。{max} 字まで）。"
        )))
    } else {
        Ok(())
    }
}

/// カタカナを平仮名へ寄せる（ヴ・ヵ・ヶ も）。長音「ー」はそのまま。
fn to_hira(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{30A1}'..='\u{30F6}' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// 読みとして受け付ける字か（平仮名・長音・踊り字）。踊り字は國語の規則表の「踊り字」の符号
/// （ゝゞヽヾ・くの字点 〳〵〴〵〱〲・横組みの ／＼ ／″＼）で、変換の前に核が開く。
fn is_yomi_char(c: char) -> bool {
    matches!(
        c,
        '\u{3041}'..='\u{3096}' | 'ー' | 'ゝ' | 'ゞ' | 'ヽ' | 'ヾ' | '〱'..='〵' | '／' | '＼' | '/' | '″'
    )
}

fn yomi_arg(args: &Value, key: &str, required: bool) -> Result<String, ToolError> {
    let raw = str_arg(args, key, required)?;
    let y: String = to_hira(raw.trim())
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    check_len(&y, MAX_YOMI, "読み")?;
    if let Some(bad) = y.chars().find(|&c| !is_yomi_char(c)) {
        return Err(ToolError(format!(
            "読みは仮名で渡す（「{bad}」は仮名でない）。漢字交じりの文は sakubun・kenten・kyuji へ。"
        )));
    }
    Ok(y)
}

// ── 由来 ─────────────────────────────────────────────────────

/// 候補の由来（ふりがなと出典）の構造。
fn yurai_json(y: &Yurai) -> Value {
    json!({
        "rubi": y.rubi.iter().map(|r| json!({ "moji": r.moji, "yomi": r.yomi })).collect::<Vec<_>>(),
        "shutten": y.shutten.iter().map(|s| json!({ "kind": s.kind, "mei": s.mei, "naiyou": s.naiyou })).collect::<Vec<_>>(),
    })
}

/// 由来を一行の文に（模型が読む `content` 用）。ふりがなは「金《こむ》剛《がう》」の形。
fn yurai_text(y: &Yurai) -> String {
    let rubi: String = y
        .rubi
        .iter()
        .map(|r| {
            if r.yomi.is_empty() {
                r.moji.clone()
            } else {
                format!("{}《{}》", r.moji, r.yomi)
            }
        })
        .collect();
    let mut lines = vec![rubi];
    for s in &y.shutten {
        lines.push(format!("・{}：{}", s.mei, s.naiyou));
    }
    lines.join("\n")
}

fn yurai_tool(args: &Value) -> Out {
    let yomi = yomi_arg(args, "yomi", true)?;
    let surface = str_arg(args, "surface", true)?.trim();
    if yomi.is_empty() || surface.is_empty() {
        return Err(ToolError("読みと表記の両方を渡す。".into()));
    }
    check_len(surface, MAX_YOMI, "表記")?;
    let y = yurai::shiraberu(&yomi, surface);
    let mut v = yurai_json(&y);
    v["kind"] = json!("yurai");
    v["yomi"] = json!(yomi);
    v["surface"] = json!(y.surface);
    result(yurai_text(&y), v)
}

// ── 変換 ─────────────────────────────────────────────────────

fn seg_json(s: &Bunsetsu) -> Value {
    json!({
        "yomi": s.yomi,
        "chosen": s.chosen,
        "candidates": s.candidates.iter().map(|c| json!({
            "surface": to_kyuji(&c.surface),
            "shinji": c.surface,
            "cost": c.cost,
            "in_jisho": c.in_jisho,
            "yurai": yurai_json(&yurai::shiraberu(&s.yomi, &c.surface)),
        })).collect::<Vec<_>>(),
    })
}

fn henkan(args: &Value) -> Out {
    let yomi = yomi_arg(args, "yomi", true)?;
    if yomi.is_empty() {
        return Err(ToolError("読みが空。".into()));
    }
    let context = str_arg(args, "context", false)?;
    check_len(context, MAX_TEXT, "文脈")?;
    let segs = match args.get("segmentation") {
        None | Some(Value::Null) => bunsetsu::segment_in(context, &yomi),
        Some(Value::Array(parts)) => {
            let mut ps = Vec::with_capacity(parts.len());
            for p in parts {
                let Some(p) = p.as_str() else {
                    return Err(ToolError("segmentation は文字列の配列で渡す。".into()));
                };
                ps.push(to_hira(p.trim()));
            }
            if ps.iter().any(|p| p.is_empty()) || ps.concat() != yomi {
                return Err(ToolError(
                    "segmentation を繋げると yomi に一致しなければならない（空の文節も不可）。"
                        .into(),
                ));
            }
            let refs: Vec<&str> = ps.iter().map(String::as_str).collect();
            bunsetsu::segment_fixed(&refs)
        }
        Some(_) => return Err(ToolError("segmentation は文字列の配列で渡す。".into())),
    };
    // 読みの完全被覆 — 落とした・捏造した字が無いことを核の検査で確かめてから返す
    if let Some(e) = bunsetsu::coverage_error(&yomi, &segs) {
        return Err(ToolError(format!("変換が読みを覆へなかつた: {e}")));
    }
    let text = bunsetsu::commit(&segs);
    let mut lines = vec![text.clone()];
    for s in &segs {
        let alts: Vec<String> = s
            .candidates
            .iter()
            .take(5)
            .map(|c| to_kyuji(&c.surface))
            .collect();
        lines.push(format!("・{}：{}", s.yomi, alts.join("／")));
    }
    result(
        lines.join("\n"),
        json!({
            "kind": "henkan",
            "yomi": yomi,
            "text": text,
            "segments": segs.iter().map(seg_json).collect::<Vec<_>>(),
        }),
    )
}

// ── 補完 ─────────────────────────────────────────────────────

fn kanazukai_tag(k: Kanazukai) -> &'static str {
    match k {
        Kanazukai::Kyu => "kyu",
        Kanazukai::Shin => "shin",
        Kanazukai::Fumei => "fumei",
    }
}

fn hokan_tool(args: &Value) -> Out {
    let context = str_arg(args, "context", false)?;
    check_len(context, MAX_TEXT, "文脈")?;
    let yomi = yomi_arg(args, "yomi", false)?;
    let limit = limit_arg(args, 8, MAX_LIMIT)?;
    let mode = hokan::kanazukai(&format!("{context}{yomi}"));
    let ys = hokan::yosoku(context, &yomi, limit);
    let cands: Vec<Value> = ys
        .iter()
        .map(|y| {
            json!({
                "yomi": y.yomi,
                "surface": to_kyuji(&y.surface),
                "shinji": y.surface,
                "cost": y.cost,
                "yurai": yurai_json(&yurai::shiraberu(&y.yomi, &y.surface)),
            })
        })
        .collect();
    let mode_ja = match mode {
        Kanazukai::Kyu => "歴史的仮名遣ひ",
        Kanazukai::Shin => "現代仮名遣ひ",
        Kanazukai::Fumei => "仮名遣ひ未定",
    };
    let list: Vec<String> = ys.iter().map(|y| to_kyuji(&y.surface)).collect();
    let text = if list.is_empty() {
        format!("候補なし（{mode_ja}）。")
    } else {
        format!("{}（{mode_ja}）", list.join("／"))
    };
    result(
        text,
        json!({
            "kind": "hokan",
            "context": context,
            "yomi": yomi,
            "kanazukai": kanazukai_tag(mode),
            "candidates": cands,
        }),
    )
}

// ── 作文・検点 ───────────────────────────────────────────────

fn text_arg(args: &Value) -> Result<&str, ToolError> {
    let t = str_arg(args, "text", true)?;
    check_len(t, MAX_TEXT, "文")?;
    Ok(t)
}

fn kizu_json(text: &str) -> Vec<Value> {
    kenten(text)
        .into_iter()
        .map(|k| {
            json!({
                "rule": k.rule,
                "omosa": k.omosa.tag(),
                "start": k.start,
                "len": k.len,
                "found": k.found,
                "note": k.note,
            })
        })
        .collect()
}

fn sakubun(args: &Value) -> Out {
    let before = text_arg(args)?;
    // kougo は以前の名（口語のまま＝文体そのまま）
    let buntai = match args.get("buntai").and_then(Value::as_str) {
        None | Some("mama") | Some("kougo") => Buntai::Mama,
        Some("bungo") => Buntai::Bungo,
        Some(other) => {
            return Err(ToolError(format!(
                "buntai は mama か bungo（「{other}」は知らない）"
            )))
        }
    };
    // 大書きも踊り字も矢立の既定なので、false と書いた時だけ外す
    let flag = |k: &str| args.get(k).and_then(Value::as_bool) != Some(false);
    let hyouki = match args.get("hyouki").and_then(Value::as_str) {
        // 矢立の既定は並の字（言つて・ちよつと）。小書きで書きたい時は ookaki: false
        None | Some("seiji") => Hyouki::Seiji {
            ookaki: flag("ookaki"),
        },
        Some("shinji") => Hyouki::Shinji,
        Some(other) => {
            return Err(ToolError(format!(
                "hyouki は seiji か shinji（「{other}」は知らない）"
            )))
        }
    };
    let r = kaku(before, buntai, hyouki, flag("odoriji"));
    // 書き直した後になほ残る咎めも添へる — 正字正かなの時だけ（新字新かなは咎めの物差しの外）。
    // 文体そのままの時は、口語の文末・語彙（R10・R11）と敬体（Y2）は書き手の選んだ文体なので咎めない
    let kizu: Vec<Value> = match hyouki {
        Hyouki::Shinji => Vec::new(),
        Hyouki::Seiji { .. } => kizu_json(&r.text)
            .into_iter()
            .filter(|k| {
                buntai == Buntai::Bungo
                    || !matches!(k["rule"].as_str(), Some("R10" | "R10b" | "R11" | "Y2"))
            })
            .collect(),
    };
    let kaki: Vec<Value> = r
        .kaki
        .iter()
        .map(|k| {
            json!({ "rule": k.rule, "from": k.from, "to": k.to, "note": k.note, "count": k.count })
        })
        .collect();
    let mut lines = vec![r.text.clone()];
    for k in &r.kaki {
        lines.push(format!("・{}：{}→{}", k.note, k.from, k.to));
    }
    if !kizu.is_empty() {
        lines.push(format!(
            "（なほ残る咎め {} 件。kenten で見られる）",
            kizu.len()
        ));
    }
    result(
        lines.join("\n"),
        json!({
            "kind": "sakubun",
            "buntai": if buntai == Buntai::Bungo { "bungo" } else { "mama" },
            "hyouki": if hyouki == Hyouki::Shinji { "shinji" } else { "seiji" },
            "before": before,
            "text": r.text,
            "kaki": kaki,
            "kizu": kizu,
        }),
    )
}

fn kenten_tool(args: &Value) -> Out {
    let text = text_arg(args)?;
    let kizu = kizu_json(text);
    let mut lines = Vec::new();
    if kizu.is_empty() {
        lines.push("咎めなし。".to_string());
    }
    for k in &kizu {
        lines.push(format!(
            "・{}字目「{}」[{} {}] {}",
            k["start"].as_u64().unwrap_or(0) + 1,
            k["found"].as_str().unwrap_or(""),
            k["rule"].as_str().unwrap_or(""),
            k["omosa"].as_str().unwrap_or(""),
            k["note"].as_str().unwrap_or("")
        ));
    }
    result(
        lines.join("\n"),
        json!({ "kind": "kenten", "text": text, "kizu": kizu }),
    )
}

// ── 旧字 ─────────────────────────────────────────────────────

/// 一対多の新字体の候補と注。語の表（`ssot/kokugo.tsv` の正字語）に当たらなかつた字は
/// 置き換へずに書き手へ選ばせる。
fn ambiguous_note(c: char) -> (&'static [&'static str], &'static str) {
    match c {
        '弁' => (
            &["辨", "瓣", "辯", "辮", "辦"],
            "辨（わきまへる・辨當）／瓣（はなびら・花瓣）／辯（言ふ・辯論）／辮（あむ・辮髮）／辦（つとめる・合辦）。\
             「弁ず」は述べるなら辯、処理するなら辨",
        ),
        '予' => (
            &["豫", "予"],
            "豫（あらかじめ・豫定）／予（われ。もとから予）",
        ),
        '余' => (&["餘", "余"], "餘（あまり・餘白）／余（われ。もとから余）"),
        '欠' => (
            &["缺", "欠"],
            "缺（かける・缺席）／欠（あくび。もとから欠）",
        ),
        '芸' => (
            &["藝", "芸"],
            "藝（わざ・藝術）／芸（香草のうん。もとから芸）",
        ),
        _ => (&[], ""),
    }
}

fn kyuji(args: &Value) -> Out {
    let text = text_arg(args)?;
    // 一つの新字が分かれる字は、國語の規則表の語（正字語）に当たれば語の正字へ（弁護 → 辯護）
    let chars: Vec<char> = text.chars().collect();
    let naoshi = seiji::naoshi(&chars);
    let out: String = chars
        .iter()
        .zip(&naoshi)
        .map(|(&c, n)| n.map_or(c, |n| n.to))
        .collect();
    let mut changed: Vec<(char, char, usize)> = Vec::new();
    let mut ambiguous: Vec<(char, Vec<usize>)> = Vec::new();
    let mut words: Vec<usize> = Vec::new();
    let mut kumi: Vec<usize> = Vec::new();
    for (i, (&c, n)) in chars.iter().zip(&naoshi).enumerate() {
        if let Some(r) = n.and_then(|n| n.row) {
            if !words.contains(&r) {
                words.push(r);
            }
        } else if let Some(r) = n.and_then(|n| n.kumi) {
            if !kumi.contains(&r) {
                kumi.push(r);
            }
        } else if let Some(n) = n {
            let k = n.to;
            match changed.iter_mut().find(|(a, _, _)| *a == c) {
                Some(e) => e.2 += 1,
                None => changed.push((c, k, 1)),
            }
        } else if is_ambiguous(c) {
            match ambiguous.iter_mut().find(|(a, _)| *a == c) {
                Some(e) => e.1.push(i),
                None => ambiguous.push((c, vec![i])),
            }
        }
    }
    let mut lines = vec![out.clone()];
    for &r in &words {
        let (a, b, _) = seiji::row(r);
        lines.push(format!("・「{a}」は語に従ひ正字「{}」へ", to_kyuji(b)));
    }
    for &r in &kumi {
        let (go, _, _) = seiji::kumi_row(r);
        lines.push(format!("・「{go}」は係る語に従ひ正字へ"));
    }
    // 字体の整理で一つにされた字（台 → 臺・颱・台）は、1:1 で当てた字の外の候補も注に出す
    let mut seiri: Vec<(char, Vec<&str>, &str)> = Vec::new();
    for &(c, _, _) in &changed {
        if let Some((cands, note)) = seiji::seiri(c) {
            if cands.len() > 1 {
                seiri.push((c, cands, note));
            }
        }
    }
    for (c, cands, note) in &seiri {
        lines.push(format!(
            "・「{c}」は {} へ当てた（語によつては {}）: {note}",
            cands[0],
            cands[1..].join("・")
        ));
    }
    for (c, at) in &ambiguous {
        let (_, note) = ambiguous_note(*c);
        lines.push(format!(
            "・「{c}」は一対多のため置き換へず（{} 箇所）: {note}",
            at.len()
        ));
    }
    result(
        lines.join("\n"),
        json!({
            "kind": "kyuji",
            "before": text,
            "text": out,
            "changed": changed.iter().map(|(a, b, n)| json!({ "from": a.to_string(), "to": b.to_string(), "count": n })).collect::<Vec<_>>(),
            "seiji": words.iter().map(|&r| {
                let (a, b, src) = seiji::row(r);
                json!({ "from": a, "to": to_kyuji(b), "source": src })
            }).collect::<Vec<_>>(),
            "kumi": kumi.iter().map(|&r| {
                let (go, aite, ichi) = seiji::kumi_row(r);
                json!({ "to": go, "aite": aite, "ichi": ichi })
            }).collect::<Vec<_>>(),
            "seiri": seiri.iter().map(|(c, cands, note)| {
                json!({ "char": c.to_string(), "candidates": cands, "note": note })
            }).collect::<Vec<_>>(),
            "ambiguous": ambiguous.iter().map(|(c, at)| {
                let (cands, note) = ambiguous_note(*c);
                json!({ "char": c.to_string(), "at": at, "candidates": cands, "note": note })
            }).collect::<Vec<_>>(),
        }),
    )
}

// ── 字引 ─────────────────────────────────────────────────────

fn jibiki(args: &Value) -> Out {
    let yomi = yomi_arg(args, "yomi", true)?;
    if yomi.is_empty() {
        return Err(ToolError("読みが空。".into()));
    }
    let limit = limit_arg(args, 20, 50)?;
    // 読みの踊り字は開いてから引く（こゝろ → こころ、いろ〳〵 → いろいろ）。由来は打つた読みで調べる
    let mut words = jisho::lookup(&yatate_core::odoriji::hiraku(&yomi));
    words.sort_by(|a, b| a.cost.cmp(&b.cost).then(a.surface.cmp(b.surface)));
    // 同じ表記（旧字へ揃へて）は一つにまとめる——品詞 ID ごとに語が分かれて出るため
    let mut seen: Vec<String> = Vec::new();
    let mut items = Vec::new();
    for w in words {
        let k = to_kyuji(w.surface);
        if seen.contains(&k) {
            continue;
        }
        seen.push(k.clone());
        items.push(json!({
            "surface": k,
            "shinji": w.surface,
            "yomi": w.yomi,
            "cost": w.cost,
            "pos": w.pos.tag(),
            "source": if w.bungo { "aozora" } else { "azookey" },
            "yurai": yurai_json(&yurai::shiraberu(&yomi, w.surface)),
        }));
        if items.len() >= limit {
            break;
        }
    }
    let text = if items.is_empty() {
        format!("「{yomi}」は辞書に無い。")
    } else {
        items
            .iter()
            .map(|i| i["surface"].as_str().unwrap_or("").to_string())
            .collect::<Vec<_>>()
            .join("／")
    };
    result(
        text,
        json!({ "kind": "jibiki", "yomi": yomi, "words": items }),
    )
}

// ── 文机 ─────────────────────────────────────────────────────

fn key_name(k: &KeyId) -> String {
    match k {
        KeyId::Gyo(g) => (*g).to_string(),
        KeyId::Moji(c) => c.to_string(),
    }
}

/// 墨の氣配。文の末尾四字（片仮名は平仮名へ寄せ、踊り字は開く）から、次の一字の分布を行と段の墨で返す。
fn kehai_tool(args: &Value) -> Out {
    let text = str_arg(args, "text", false)?;
    check_len(text, MAX_TEXT, "文")?;
    let prev = text.chars().last();
    let f = kehai::field_after(text);
    let gyo: Vec<Value> = yatate_core::gojuon::all()
        .map(|g| {
            let kana: Vec<&str> = (0..5).filter_map(|d| g.kana(d, yatate_core::Deflect::None)).collect();
            json!({ "name": g.name, "kana": kana, "ink": f.ink_of(&KeyId::Gyo(g.name)), "dan": f.dan_of(g.name) })
        })
        .collect();
    let extra: Vec<Value> = kehai::EXTRA_KEYS
        .iter()
        .map(|c| json!({ "moji": c.to_string(), "ink": f.ink_of(&KeyId::Moji(*c)) }))
        .collect();
    let peak = f.peak.as_ref().map(key_name);
    let mut top: Vec<(String, f64)> = f.ink.iter().map(|(k, v)| (key_name(k), *v)).collect();
    top.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let text_out = if f.is_empty() {
        "氣配は立たない（觀測が少ない）。".to_string()
    } else {
        format!(
            "次の一字の氣配: {}",
            top.iter()
                .take(4)
                .map(|(k, v)| format!("{k}行 {:.2}", v))
                .collect::<Vec<_>>()
                .join("・")
        )
        .replace("ん行", "ん")
        .replace("、行", "、")
        .replace("。行", "。")
    };
    result(
        text_out,
        json!({ "kind": "kehai", "prev": prev.map(|c| c.to_string()), "empty": f.is_empty(),
                "gyo": gyo, "extra": extra, "peak": peak }),
    )
}

/// 情調の色。
fn jouchou_tool(args: &Value) -> Out {
    let text = text_arg(args)?;
    let j = iro::jouchou(text);
    let moods: Vec<Value> =
        j.moods.iter().map(|(id, label, p)| json!({ "id": id, "label": label, "p": (p * 1000.0).round() / 1000.0 })).collect();
    let t = if j.strength == 0.0 {
        "情調は立たない（白磁・無地）。".to_string()
    } else {
        format!(
            "情調: {}（{}、強さ {:.2}）",
            j.moods
                .iter()
                .take(3)
                .map(|m| m.1)
                .collect::<Vec<_>>()
                .join("・"),
            j.name,
            j.strength
        )
    };
    result(
        t,
        json!({ "kind": "jouchou", "text": text, "hex": j.fuda(), "name": j.name,
                "strength": (j.strength * 1000.0).round() / 1000.0, "moods": moods,
                "pattern": { "kind": j.pattern.0, "name": j.pattern.1 },
                "some": someiro(&j) }),
    )
}

/// 畫面を染める一揃ひ（明るい畫面・暗い畫面）。弱い信號では `null`（無地のまま）。鍵盤と同じ色が出る。
fn someiro(j: &iro::Jouchou) -> Value {
    let one = |yoru: bool| {
        iro::some(j, yoru).map(|s| {
            json!({ "ji": s.ji, "men": s.men, "fuchi": s.fuchi, "sumi": s.sumi,
                    "sashi": s.sashi, "sashi_moji": s.sashi_moji })
        })
    };
    match (one(false), one(true)) {
        (Some(hiru), Some(yoru)) => json!({ "hiru": hiru, "yoru": yoru }),
        _ => Value::Null,
    }
}

/// 字形の畫像（SVG の道）。
fn jigata_tool(args: &Value) -> Out {
    let text = str_arg(args, "text", true)?;
    check_len(text, MAX_YOMI, "字")?;
    let f = jigata::font().ok_or_else(|| {
        ToolError(format!(
            "書體が無い（{}）。ios/scripts/fetch-font.sh ~/yatate-fonts で一點明體を置くか、YATATE_FONT で場所を渡す。",
            jigata::font_path().display()
        ))
    })?;
    let glyphs: Vec<Value> = text
        .chars()
        .map(|c| {
            let g = f.glyph(c);
            json!({ "moji": c.to_string(), "d": g.d, "advance": g.advance })
        })
        .collect();
    let missing: String = text
        .chars()
        .filter(|c| f.glyph_id(*c) == 0 && !c.is_whitespace())
        .collect();
    let t = if missing.is_empty() {
        format!("{} 字を{}の字形で描いた。", text.chars().count(), f.name)
    } else {
        format!(
            "{} 字を{}の字形で描いた（書體に無い字: {missing}）。",
            text.chars().count(),
            f.name
        )
    };
    result(
        t,
        json!({ "kind": "jigata", "text": text, "font": f.name, "license": "IPA Font License v1.0",
                "unitsPerEm": f.units_per_em, "ascender": f.ascender, "descender": f.descender,
                "glyphs": glyphs }),
    )
}

fn fudezukue(args: &Value) -> Out {
    let text = str_arg(args, "text", false)?;
    check_len(text, MAX_TEXT, "文")?;
    result(
        "文机を開いた。変換・補完・作文・検点・旧字を画面の中で使へる。".into(),
        json!({ "kind": "fudezukue", "text": text }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(v: &Value) -> &Value {
        &v["structuredContent"]
    }

    #[test]
    fn list_is_fixed_and_points_at_ui() {
        let names: Vec<String> = list()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            names,
            [
                "henkan",
                "hokan",
                "sakubun",
                "kenten",
                "kyuji",
                "jibiki",
                "yurai",
                "kehai",
                "jouchou",
                "jigata",
                "fudezukue"
            ]
        );
        for t in list() {
            assert_eq!(t["_meta"]["ui"]["resourceUri"], UI_URI);
            assert_eq!(t["annotations"]["readOnlyHint"], true);
            assert_eq!(t["annotations"]["openWorldHint"], false);
        }
    }

    #[test]
    fn henkan_returns_kyuji_and_segments() {
        let r = call("henkan", &json!({ "yomi": "けふはよきてんきなり" })).unwrap();
        assert_eq!(r["isError"], false);
        assert_eq!(sc(&r)["text"], "今日は良き天氣なり");
        let segs = sc(&r)["segments"].as_array().unwrap();
        let yomi: String = segs.iter().map(|s| s["yomi"].as_str().unwrap()).collect();
        assert_eq!(yomi, "けふはよきてんきなり");
        // 候補の表記は旧字体へ定めてある
        assert!(segs[2]["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| !c["surface"].as_str().unwrap().contains('気')));
    }

    #[test]
    fn henkan_reads_jion_kanazukai() {
        // 字音仮名遣ひ・撥音を「む」と書く綴り（核の字音の表と照合）
        for (yomi, want) in [("かむがへる", "考へる"), ("こむがう", "金剛")] {
            let r = call("henkan", &json!({ "yomi": yomi })).unwrap();
            assert_eq!(sc(&r)["text"], want, "{yomi}");
        }
    }

    #[test]
    fn henkan_accepts_katakana_and_segmentation() {
        let r = call(
            "henkan",
            &json!({ "yomi": "ケフハ", "segmentation": ["けふ", "は"] }),
        )
        .unwrap();
        assert_eq!(r["isError"], false);
        assert_eq!(sc(&r)["segments"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn yurai_gives_furigana_and_sources() {
        let r = call("yurai", &json!({ "yomi": "こむがう", "surface": "金剛" })).unwrap();
        let s = sc(&r);
        assert_eq!(s["kind"], "yurai");
        assert_eq!(s["rubi"][0]["moji"], "金");
        assert_eq!(s["rubi"][0]["yomi"], "こむ");
        assert_eq!(s["rubi"][1]["yomi"], "がう");
        let kinds: Vec<&str> = s["shutten"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|x| x["kind"].as_str())
            .collect();
        assert!(kinds.contains(&"jion"), "{kinds:?}");
        assert!(r["content"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("金《こむ》剛《がう》"));
        // 変換の候補にも同じ由来が付く
        let r = call("henkan", &json!({ "yomi": "がくかう" })).unwrap();
        let c = &sc(&r)["segments"][0]["candidates"][0];
        assert_eq!(c["surface"], "學校");
        assert_eq!(c["yurai"]["rubi"][0]["moji"], "學");
        assert!(call("yurai", &json!({ "yomi": "こむがう" })).unwrap()["isError"] == true);
    }

    #[test]
    fn henkan_reads_context_for_homophones() {
        let r = call("henkan", &json!({ "yomi": "へんくわん" })).unwrap();
        assert_eq!(sc(&r)["text"], "變換");
        let r = call(
            "henkan",
            &json!({ "yomi": "へんくわん", "context": "領土の返還を求め、" }),
        )
        .unwrap();
        assert_eq!(sc(&r)["text"], "返還");
    }

    #[test]
    fn henkan_rejects_bad_input() {
        for args in [
            json!({}),
            json!({ "yomi": "" }),
            json!({ "yomi": "漢字" }),
            json!({ "yomi": "あ".repeat(MAX_YOMI + 1) }),
            json!({ "yomi": "けふは", "segmentation": ["けふ"] }),
            json!({ "yomi": "けふは", "segmentation": ["けふは", ""] }),
            json!({ "yomi": 3 }),
        ] {
            let r = call("henkan", &args).unwrap();
            assert_eq!(r["isError"], true, "{args}");
        }
    }

    #[test]
    fn unknown_tool_is_none() {
        assert!(call("nope", &json!({})).is_none());
    }

    #[test]
    fn hokan_sees_kanazukai() {
        let r = call("hokan", &json!({ "context": "我思ふ、ゆゑに", "yomi": "" })).unwrap();
        assert_eq!(r["isError"], false);
        assert_eq!(sc(&r)["kanazukai"], "kyu");
        let r = call("hokan", &json!({ "yomi": "かんがへ", "limit": 3 })).unwrap();
        let c = sc(&r)["candidates"].as_array().unwrap();
        assert!(c.len() <= 3);
        assert!(call("hokan", &json!({ "limit": 0 })).unwrap()["isError"] == true);
    }

    #[test]
    fn sakubun_writes_odoriji_by_default() {
        let src = "人人はいろいろの花を見た。";
        let r = call("sakubun", &json!({ "text": src })).unwrap();
        let t = sc(&r)["text"].as_str().unwrap();
        assert!(t.contains("人々"), "{t}");
        assert!(t.contains("いろ〳〵"), "{t}");
        let kaki = sc(&r)["kaki"].as_array().unwrap();
        assert!(kaki.iter().any(|k| k["rule"] == "odoriji"), "{kaki:?}");
        // 片假名の小書きと引用の中は書いた通り。外したい時は false、新字新かなでは開く
        for (args, want) in [
            (
                json!({ "text": "シャツをただ「ただ」と" }),
                "シャツをたゞ「ただ」と",
            ),
            (
                json!({ "text": "ただ人人に", "odoriji": false }),
                "ただ人人に",
            ),
            (
                json!({ "text": "たゞいろ〳〵と", "hyouki": "shinji" }),
                "ただいろいろと",
            ),
        ] {
            assert_eq!(sc(&call("sakubun", &args).unwrap())["text"], want);
        }
    }

    #[test]
    fn sakubun_chooses_buntai_and_hyouki_apart() {
        // 既定は文体そのまま・正字正かな
        let r = call(
            "sakubun",
            &json!({ "text": "私はそう思います。国へ帰ろう。" }),
        )
        .unwrap();
        assert_eq!(sc(&r)["text"], "私はさう思ひます。國へ歸らう。");
        assert_eq!(sc(&r)["buntai"], "mama");
        assert_eq!(sc(&r)["hyouki"], "seiji");
        assert!(sc(&r)["kizu"].as_array().unwrap().is_empty(), "{r}");
        // 既定は並の字（ちよつと・言つた）。ookaki: false で小書きのまま
        let r = call("sakubun", &json!({ "text": "ちょっと言った。" })).unwrap();
        assert_eq!(sc(&r)["text"], "ちよつと言つた。");
        let r = call(
            "sakubun",
            &json!({ "text": "ちょっと言った。", "ookaki": false }),
        )
        .unwrap();
        assert_eq!(sc(&r)["text"], "ちょっと言った。");
        let r = call(
            "sakubun",
            &json!({ "text": "ちょっと言った。", "buntai": "bungo" }),
        )
        .unwrap();
        assert!(!sc(&r)["text"].as_str().unwrap().contains('っ'), "{r}");
        // 対外向けの新字新かなは小書き
        let r = call(
            "sakubun",
            &json!({ "text": "言つた。", "hyouki": "shinji" }),
        )
        .unwrap();
        assert_eq!(sc(&r)["text"], "言った。");
        // 対外向けのコンバータ: 正字正かな → 新字新かな、文体はそのまま
        let r = call(
            "sakubun",
            &json!({ "text": "私はさう思ひます。國へ歸らう。", "hyouki": "shinji" }),
        )
        .unwrap();
        assert_eq!(sc(&r)["text"], "私はそう思います。国へ帰ろう。");
        // 文語体・新字新かな
        let r = call(
            "sakubun",
            &json!({ "text": "私はそう思います。", "buntai": "bungo", "hyouki": "shinji" }),
        )
        .unwrap();
        assert!(sc(&r)["text"].as_str().unwrap().contains("思う"), "{r}");
        for bad in [
            json!({ "text": "a", "buntai": "x" }),
            json!({ "text": "a", "hyouki": "x" }),
        ] {
            assert_eq!(call("sakubun", &bad).unwrap()["isError"], true);
        }
    }

    #[test]
    fn henkan_opens_odoriji_in_the_reading() {
        let r = call("henkan", &json!({ "yomi": "いろ〳〵" })).unwrap();
        assert!(r.to_string().contains("色々"), "{r}");
    }

    #[test]
    fn sakubun_rewrites_and_lists_changes() {
        let r = call(
            "sakubun",
            &json!({ "text": "私は昨日、学校へ行きました。", "buntai": "bungo" }),
        )
        .unwrap();
        let t = sc(&r)["text"].as_str().unwrap();
        assert!(t.contains("學校"), "{t}");
        assert!(!t.contains("ました"), "{t}");
        assert!(!sc(&r)["kaki"].as_array().unwrap().is_empty());
    }

    #[test]
    fn kenten_finds_kogo() {
        let r = call("kenten", &json!({ "text": "考えている" })).unwrap();
        let k = sc(&r)["kizu"].as_array().unwrap();
        assert!(k.iter().any(|k| k["rule"] == "R2"));
        let r = call("kenten", &json!({ "text": "我思ふ、故に我在り。" })).unwrap();
        assert!(sc(&r)["kizu"].as_array().unwrap().is_empty());
    }

    #[test]
    fn kyuji_leaves_ambiguous() {
        // 表に無い語の曖昧な字（一人称の予・単独の弁）は置き換へず、候補と注を返す
        let r = call("kyuji", &json!({ "text": "国の予と弁" })).unwrap();
        assert_eq!(sc(&r)["text"], "國の予と弁");
        let a = sc(&r)["ambiguous"].as_array().unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[0]["char"], "予");
        assert_eq!(a[0]["candidates"][0], "豫");
        assert_eq!(a[1]["at"], json!([4]));
    }

    #[test]
    fn kyuji_notes_merged_chars_and_kumi() {
        // 字体の整理で一つにされた字は候補を注に、「弁ず」は係る語で
        let r = call("kyuji", &json!({ "text": "舞台で一席弁ずる" })).unwrap();
        assert_eq!(sc(&r)["text"], "舞臺で一席辯ずる");
        assert_eq!(sc(&r)["seiri"][0]["candidates"], json!(["臺", "颱", "台"]));
        assert_eq!(sc(&r)["kumi"][0]["to"], "辯ず");
    }

    #[test]
    fn kyuji_resolves_words() {
        // 語の表（正字語）に当たる語は語の正字へ
        let r = call("kyuji", &json!({ "text": "国の予定と弁当" })).unwrap();
        assert_eq!(sc(&r)["text"], "國の豫定と辨當");
        assert!(sc(&r)["ambiguous"].as_array().unwrap().is_empty());
        let s = sc(&r)["seiji"].as_array().unwrap();
        assert_eq!(s[0]["from"], "予定");
        assert_eq!(s[0]["to"], "豫定");
        assert_eq!(s[1]["to"], "辨當");
    }

    #[test]
    fn jibiki_dedups_by_kyuji() {
        let r = call("jibiki", &json!({ "yomi": "てんき" })).unwrap();
        let w = sc(&r)["words"].as_array().unwrap();
        assert!(w.iter().any(|w| w["surface"] == "天氣"));
        let mut s: Vec<&str> = w.iter().map(|w| w["surface"].as_str().unwrap()).collect();
        let n = s.len();
        s.sort();
        s.dedup();
        assert_eq!(s.len(), n);
    }

    #[test]
    fn fudezukue_echoes_text() {
        let r = call("fudezukue", &json!({ "text": "春はあけぼの" })).unwrap();
        assert_eq!(sc(&r)["kind"], "fudezukue");
        assert_eq!(sc(&r)["text"], "春はあけぼの");
    }

    #[test]
    fn kehai_after_ke_inks_ra_gyo() {
        let r = call("kehai", &json!({ "text": "け" })).unwrap();
        assert_eq!(r["isError"], false);
        assert_eq!(sc(&r)["empty"], false);
        assert_eq!(sc(&r)["gyo"].as_array().unwrap().len(), 10);
        assert!(sc(&r)["peak"].is_string());
    }

    #[test]
    fn jouchou_colours_and_falls_back() {
        let r = call("jouchou", &json!({ "text": "悲しき涙の秋雨" })).unwrap();
        assert_eq!(sc(&r)["moods"][0]["id"], "aishu");
        assert!(r["structuredContent"]["some"]["hiru"]["ji"]
            .as_str()
            .unwrap()
            .starts_with('#'));
        let r = call("jouchou", &json!({ "text": "會議の資料" })).unwrap();
        assert!(r["structuredContent"]["some"].is_null());
        assert_eq!(sc(&r)["name"], "白磁");
        assert_eq!(sc(&r)["pattern"]["kind"], "plain");
    }

    /// 約物（踊り字・くの字点・二の字点）は文を返す道具を素通りする（落とさず、書き換へず、並びも崩さない）
    const YAKUMONO: &str = "いよ〳〵花の咲きにけり。こゝろゞゝし、ミヽヾ、人々〻、ます〴〵〱〲。";

    #[test]
    fn yakumono_pass_through_text_tools() {
        for name in ["kyuji", "kenten", "sakubun", "fudezukue", "jouchou"] {
            let r = call(name, &json!({ "text": YAKUMONO })).unwrap();
            assert_eq!(r["isError"], false, "{name}");
            assert_eq!(sc(&r)["text"], YAKUMONO, "{name}");
        }
        // 檢點は約物を咎めない
        let r = call("kenten", &json!({ "text": YAKUMONO })).unwrap();
        assert_eq!(sc(&r)["kizu"], json!([]));
        // 舊字にしても約物はそのまま（字の數も同じ）
        let r = call("kyuji", &json!({ "text": "国々の学びいよ〳〵" })).unwrap();
        assert_eq!(sc(&r)["text"], "國々の學びいよ〳〵");
        let r = call("kehai", &json!({ "text": "いよ〳〵" })).unwrap();
        assert_eq!(r["isError"], false);
    }

    /// 讀みを受ける道具は、讀みの踊り字を開いて引く（字引・補完・墨の氣配）
    #[test]
    fn yomi_tools_open_odoriji() {
        let r = call("jibiki", &json!({ "yomi": "こゝろ" })).unwrap();
        assert_eq!(sc(&r)["yomi"], "こゝろ", "打つた讀みのまま返す");
        assert!(sc(&r)["words"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["surface"] == "心"));
        let r = call("jibiki", &json!({ "yomi": "いろ〳〵" })).unwrap();
        assert!(sc(&r)["words"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["surface"] == "色々"));
        let r = call("hokan", &json!({ "yomi": "こゝ" })).unwrap();
        assert!(
            !sc(&r)["candidates"].as_array().unwrap().is_empty(),
            "こゝ → ここ… の候補"
        );
        // こゝ の次は ここ の次と同じ氣配
        let a = call("kehai", &json!({ "text": "こゝ" })).unwrap();
        let b = call("kehai", &json!({ "text": "ここ" })).unwrap();
        assert_eq!(sc(&a)["gyo"], sc(&b)["gyo"]);
    }

    /// 一點明體はくの字点の上下を em の枠の端まで描く — 縱に一字分づつ隙間なく積めば一つに繋がる。
    /// 頁（書記・文机）はこれを頼りに、くの字点を二字分の高さの一つの升に積む
    #[test]
    fn jigata_kunoji_halves_meet_at_em_edges() {
        if crate::jigata::font().is_none() {
            return; // 書體の無い所（CI の mcp の段）では測れない。shots の段が書體を取つて頁で見る
        }
        let r = call("jigata", &json!({ "text": "ゝゞヽヾ〻〳〴〵〱〲々〆" })).unwrap();
        let gs = sc(&r)["glyphs"].as_array().unwrap().clone();
        assert!(
            gs.iter().all(|g| g["d"].as_str().unwrap().starts_with('M')),
            "書體に約物の字形がある"
        );
        let ys = |c: &str| -> (f64, f64) {
            let g = gs.iter().find(|g| g["moji"] == c).unwrap();
            let nums: Vec<f64> = g["d"]
                .as_str()
                .unwrap()
                .split(|ch: char| !(ch.is_ascii_digit() || ch == '.' || ch == '-'))
                .filter_map(|t| t.parse().ok())
                .collect();
            let y: Vec<f64> = nums.iter().skip(1).step_by(2).copied().collect();
            (
                y.iter().cloned().fold(f64::MAX, f64::min),
                y.iter().cloned().fold(f64::MIN, f64::max),
            )
        };
        let (asc, desc) = (
            sc(&r)["ascender"].as_f64().unwrap(),
            sc(&r)["descender"].as_f64().unwrap(),
        );
        // SVG の y は下向き（-asc が枠の上、-desc が枠の下）
        for upper in ["〳", "〴"] {
            assert!(
                (ys(upper).1 - -desc).abs() < 1.0,
                "{upper} の下の端が枠の下に屆く: {:?}",
                ys(upper)
            );
        }
        assert!(
            (ys("〵").0 - -asc).abs() < 1.0,
            "〵 の上の端が枠の上に屆く: {:?}",
            ys("〵")
        );
    }

    #[test]
    fn jigata_needs_font_or_says_where() {
        let r = call("jigata", &json!({ "text": "漢" })).unwrap();
        if crate::jigata::font().is_some() {
            assert_eq!(sc(&r)["glyphs"][0]["moji"], "漢");
            assert!(sc(&r)["glyphs"][0]["d"].as_str().unwrap().starts_with('M'));
        } else {
            assert_eq!(r["isError"], true);
            assert!(r["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("fetch-font.sh"));
        }
    }
}
