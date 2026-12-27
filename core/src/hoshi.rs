//! 星の運筆 — 硝子の鍵盤で、五芒星を一筆でなぞつて段を選ぶ。
//!
//! 觸れた所が星の右下の角で、あ段。其処から一筆書きの線に沿ふ:
//!
//! ```text
//!         い            右下 → 上      … い　　其処から折り返して左下 … え
//!   う         お       右下 → 左上    … う　　其処から折り返して右　 … お
//!      え   あ
//! ```
//!
//! 五段を縱一列に竝べた前の形は、お段まで指を長く引かせ、下の行では畫面の外へ出た。指の向きを細かく
//! 測つて五つに分ける形も、親指ではそこまで狙へない。ゆゑに見るのは二つだけである——
//! 一畫目が上か左か、其の後に折り返したか。
//!
//! 三つの殼（iPhone・Android・web）は同じこれを呼ぶ。状態は一つの數に詰めて殼が持ち、
//! 指が動く度に渡す（手綱も後始末も要らない）。座標は觸れた所からの差、下と右が正、
//! 單位は pt（iPhone の pt・Android の dp・web の CSS px）。

use crate::gojuon;

/// 一畫目の向きを定める長さ。これより短ければ、觸れただけ（あ段）。
const HAJIME: f32 = 16.0;
/// 先端から此れだけ戻れば、折り返したと見る。
const ORI: f32 = 14.0;
/// 先端の座標を詰める細かさ（一 pt を四つに分ける）。
const KIZAMI: f32 = 4.0;

/// 觸れた時の状態。
pub const HAJIMARI: i32 = 0;

/// いまの段（0 = あ … 4 = お）。
pub fn dan(joutai: i32) -> usize {
    (joutai & 7) as usize
}

fn tsumeru(dan: i32, saki: f32) -> i32 {
    ((saki.clamp(-9999.0, 9999.0) * KIZAMI).round() as i32) << 3 | dan
}

/// 指が (dx, dy) へ動いた。次の状態を返す。**通つた點を殘らず順に渡すこと**
/// （間を拔くと、速い折り返しの先端を取り落とす）。
pub fn susumu(joutai: i32, dx: f32, dy: f32) -> i32 {
    if !(dx.is_finite() && dy.is_finite()) {
        return joutai;
    }
    match dan(joutai) {
        0 => {
            if dx.hypot(dy) < HAJIME {
                return joutai;
            }
            // 右が 0 度、上が 90 度
            let a = (-dy).atan2(dx).to_degrees().rem_euclid(360.0);
            match a {
                a if (126.0..250.0).contains(&a) => tsumeru(2, dx),
                // 下と右下は星の外。まだ定めない
                a if (250.0..330.0).contains(&a) => joutai,
                _ => tsumeru(1, dy),
            }
        }
        d @ (1 | 2) => {
            let v = if d == 1 { dy } else { dx };
            let saki = ((joutai >> 3) as f32 / KIZAMI).min(v);
            // 折り返した後は、もう動かさない（終筆の撥ねで段が戻らない）
            tsumeru(
                if v - saki >= ORI {
                    d as i32 + 2
                } else {
                    d as i32
                },
                saki,
            )
        }
        _ => joutai,
    }
}

/// 「゛」の鍵 — 讀みの末尾の字を、次の形へ替へる（か→が→か、は→ば→ぱ→は、つ→づ→っ→つ、や→ゃ→や、
/// ゝ→ゞ→ゝ、〳〵→〴〵→〳〵）。`(末尾から消す字數, 替へた字)`。替へる形の無い字なら `None`。
pub fn meguru(yomi: &str) -> Option<(usize, &'static str)> {
    for gyo in gojuon::all().chain([&gojuon::ODORI]) {
        for dan in 0..5 {
            let katachi: Vec<&'static str> = [Some(&gyo.seion), gyo.daku.as_ref(), gyo.ko.as_ref()]
                .into_iter()
                .flatten()
                .filter_map(|men| men[dan])
                .collect();
            if katachi.len() < 2 {
                continue;
            }
            if let Some(i) = katachi.iter().position(|k| yomi.ends_with(k)) {
                return Some((katachi[i].chars().count(), katachi[(i + 1) % katachi.len()]));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 角を順に結ぶ線を、二 pt づつの點で辿る。
    fn nazoru(kado: &[(f32, f32)]) -> usize {
        let (mut s, mut x, mut y) = (HAJIMARI, 0.0f32, 0.0f32);
        for &(tx, ty) in kado {
            let n = ((tx - x).hypot(ty - y) / 2.0).ceil().max(1.0);
            let (x0, y0) = (x, y);
            for i in 1..=n as i32 {
                x = x0 + (tx - x0) * i as f32 / n;
                y = y0 + (ty - y0) * i as f32 / n;
                s = susumu(s, x, y);
            }
        }
        dan(s)
    }

    // 半徑 52 の星の角（右下の角から）
    const UE: (f32, f32) = (-30.6, -94.1);
    const HIDARI_SHITA: (f32, f32) = (-61.1, 0.0);
    const HIDARI_UE: (f32, f32) = (-80.0, -58.1);
    const MIGI_UE: (f32, f32) = (18.9, -58.1);

    #[test]
    fn 星の線をなぞれば五段が出る() {
        assert_eq!(nazoru(&[]), 0);
        assert_eq!(nazoru(&[UE]), 1);
        assert_eq!(nazoru(&[HIDARI_UE]), 2);
        assert_eq!(nazoru(&[UE, HIDARI_SHITA]), 3);
        assert_eq!(nazoru(&[HIDARI_UE, MIGI_UE]), 4);
    }

    #[test]
    fn 小さくも大きくも描ける() {
        for k in [0.4, 0.7, 1.0, 1.6] {
            let c = |p: (f32, f32)| (p.0 * k, p.1 * k);
            assert_eq!(nazoru(&[c(UE)]), 1, "{k}");
            assert_eq!(nazoru(&[c(HIDARI_UE)]), 2, "{k}");
            assert_eq!(nazoru(&[c(UE), c(HIDARI_SHITA)]), 3, "{k}");
            assert_eq!(nazoru(&[c(HIDARI_UE), c(MIGI_UE)]), 4, "{k}");
        }
    }

    #[test]
    fn 指の震へは觸れただけと見る() {
        assert_eq!(nazoru(&[(8.0, -9.0), (-10.0, 6.0), (0.0, 0.0)]), 0);
    }

    #[test]
    fn 一畫目は百二十六度で上と左に分かれる() {
        let muki = |a: f32| {
            let r = a.to_radians();
            nazoru(&[(60.0 * r.cos(), -60.0 * r.sin())])
        };
        assert_eq!((muki(123.0), muki(129.0)), (1, 2));
        assert_eq!((muki(60.0), muki(200.0)), (1, 2));
        assert_eq!((muki(270.0), muki(315.0)), (0, 0), "下は星の外");
    }

    #[test]
    fn 下へ外れてからでも描き直せる() {
        assert_eq!(nazoru(&[(5.0, 30.0), UE]), 1);
    }

    #[test]
    fn 折り返した後は段が戻らない() {
        assert_eq!(nazoru(&[UE, HIDARI_SHITA, UE]), 3);
        assert_eq!(nazoru(&[HIDARI_UE, MIGI_UE, HIDARI_UE]), 4);
    }

    #[test]
    fn 數に成らない座標は捨てる() {
        assert_eq!(susumu(HAJIMARI, f32::NAN, 3.0), HAJIMARI);
        assert_eq!(susumu(HAJIMARI, 0.0, f32::INFINITY), HAJIMARI);
    }

    #[test]
    fn 濁點の鍵は形を巡る() {
        let meguri = |hajime: &str, n: usize| {
            let mut t = hajime.to_string();
            let mut out = vec![];
            for _ in 0..n {
                let (kesu, k) = meguru(&t).expect("替はる形が在る");
                for _ in 0..kesu {
                    t.pop();
                }
                t.push_str(k);
                out.push(t.clone());
            }
            out.join(" ")
        };
        assert_eq!(meguri("か", 2), "が か");
        assert_eq!(meguri("は", 3), "ば ぱ は");
        assert_eq!(meguri("つ", 3), "づ っ つ");
        assert_eq!(meguri("や", 2), "ゃ や");
        assert_eq!(meguri("い", 2), "ぃ い");
        assert_eq!(meguri("う", 2), "ゔ う");
        assert_eq!(meguri("わ", 2), "ヷ わ");
        assert_eq!(meguri("こゝ", 2), "こゞ こゝ");
        assert_eq!(meguri("いよ〳〵", 2), "いよ〴〵 いよ〳〵");
        for k in ["", "ん", "な", "ら", "ー", "、", "る"] {
            assert_eq!(meguru(k), None, "{k}");
        }
    }

    /// 逸らしの面に在つた字は、一つも打てなくならない。
    #[test]
    fn 清音から濁りも小書きも皆出せる() {
        for gyo in gojuon::all().chain([&gojuon::ODORI]) {
            for dan in 0..5 {
                let men = [gyo.daku.as_ref(), gyo.ko.as_ref()];
                for k in men.into_iter().flatten().filter_map(|m| m[dan]) {
                    let mut t = gyo.seion[dan].expect("清音の無い濁りは無い");
                    let mut deta = false;
                    for _ in 0..3 {
                        t = meguru(t).expect("替はる").1;
                        deta |= t == k;
                    }
                    assert!(deta, "{} の {k}", gyo.name);
                }
            }
        }
    }
}
