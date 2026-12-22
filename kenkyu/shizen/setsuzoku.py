#!/usr/bin/env python3
"""文語の接続グラフ — 「どの活用形の後に、どの助動詞のどの形が来るか」の真のグラフから、
矢立で確かめる探り文を起こす。

研究の言葉で言へば、文語の文法は**隠れた疎なグラフ**（活用形 → 助動詞の形、係助詞 → 結びの形）で、
矢立の辞書と連接の表はそれを近似した**学んだグラフ**である。探り文一つが一本の辺の実験で、
矢立がその辺を通せなかった割合を**接続の距離**（真の辺のうち通らない辺の割合）として数へる。

    python3 kenkyu/shizen/setsuzoku.py > kenkyu/shizen/setsuzoku.tsv

辺の表は文法書の活用表そのもの（手で書く・作品は読まない）。採点表の文は一つも使はない。
"""

# 動詞 — 表記の漢字と、未然・連用・終止・連体・已然の読み（歴史的仮名遣ひ）
VERBS = [
    # 四段
    ("散", ["ちら", "ちり", "ちる", "ちる", "ちれ"]),
    ("書", ["かか", "かき", "かく", "かく", "かけ"]),
    ("咲", ["さか", "さき", "さく", "さく", "さけ"]),
    ("思", ["おもは", "おもひ", "おもふ", "おもふ", "おもへ"]),
    # 上二段
    ("落", ["おち", "おち", "おつ", "おつる", "おつれ"]),
    ("過", ["すぎ", "すぎ", "すぐ", "すぐる", "すぐれ"]),
    # 下二段
    ("絶", ["たえ", "たえ", "たゆ", "たゆる", "たゆれ"]),
    ("見", ["みえ", "みえ", "みゆ", "みゆる", "みゆれ"]),
]
MIZEN, RENYOU, SHUUSHI, RENTAI, IZEN = range(5)

# 辺 — (前の活用形, 助動詞の形, 名)。名は表の見出しにだけ使ふ。
EDGES = [
    (MIZEN, "ず", "ず終止"), (MIZEN, "ざる", "ず連体"), (MIZEN, "ざりけり", "ず連用+けり"),
    (MIZEN, "ね", "ず已然"), (MIZEN, "む", "む終止"), (MIZEN, "め", "む已然"),
    (MIZEN, "じ", "じ"), (MIZEN, "まし", "まし"), (MIZEN, "ましか", "まし已然"),
    (RENYOU, "き", "き終止"), (RENYOU, "しか", "き已然"),
    (RENYOU, "けり", "けり終止"), (RENYOU, "ける", "けり連体"), (RENYOU, "けれ", "けり已然"),
    (RENYOU, "つ", "つ終止"), (RENYOU, "つる", "つ連体"), (RENYOU, "つれ", "つ已然"),
    (RENYOU, "ぬ", "ぬ終止"), (RENYOU, "ぬる", "ぬ連体"), (RENYOU, "ぬれ", "ぬ已然"),
    (RENYOU, "にけり", "ぬ連用+けり"), (RENYOU, "にける", "ぬ連用+ける"),
    (RENYOU, "てけり", "つ連用+けり"),
    (RENYOU, "たり", "たり終止"), (RENYOU, "たる", "たり連体"), (RENYOU, "たれ", "たり已然"),
    (RENYOU, "けむ", "けむ"), (RENYOU, "けん", "けむ(ん)"),
    (SHUUSHI, "べし", "べし終止"), (SHUUSHI, "べき", "べし連体"), (SHUUSHI, "べけれ", "べし已然"),
    (SHUUSHI, "らむ", "らむ"), (SHUUSHI, "らん", "らむ(ん)"), (SHUUSHI, "らめ", "らむ已然"),
    (SHUUSHI, "まじ", "まじ"), (SHUUSHI, "めり", "めり"), (SHUUSHI, "める", "めり連体"),
]
# 四段の已然＋り（存続）
RI = [("り", "り終止"), ("る", "り連体"), ("れ", "り已然")]
# 係り結び — (主語の読み, 表記, 係助詞, 結びに使ふ辺の助動詞・形)
KAKARI = [
    ("はな", "花", "こそ", IZEN), ("つき", "月", "ぞ", RENTAI), ("ひと", "人", "なむ", RENTAI),
    ("かぜ", "風", "や", RENTAI), ("ゆめ", "夢", "か", RENTAI),
]


def okuri(yomi: str, stem_len: int) -> str:
    return yomi[stem_len:]


def surface(kanji: str, forms: list[str], form: int) -> str:
    # 漢字一字＋送り仮名。語幹の読みは五つの形の共通の頭。
    stem = forms[0]
    for f in forms[1:]:
        while not f.startswith(stem):
            stem = stem[:-1]
    if len(stem) > 1 and kanji == "思":
        stem = "おも"
    elif kanji in ("過", "落", "絶", "見"):
        stem = stem[:1] if kanji != "見" else ""
        if kanji == "見":
            return kanji + forms[form][1:]  # みえ → 見え
        return kanji + forms[form][len(stem):]
    return kanji + forms[form][len(stem):]


def main() -> None:
    print("# 文語の接続グラフの探り文 — 読み<TAB>期待<TAB>辺の名（kenkyu/shizen/setsuzoku.py が作る・手で直さない）")
    for kanji, forms in VERBS:
        for form, aux, name in EDGES:
            print(f"{forms[form]}{aux}\t{surface(kanji, forms, form)}{aux}\t{name}")
        if kanji in ("散", "書", "咲", "思"):
            for aux, name in RI:
                print(f"{forms[IZEN]}{aux}\t{surface(kanji, forms, IZEN)}{aux}\t{name}")
    # 係り結び: 結びは「けり」の連体・已然と、動詞そのものの連体・已然
    for y, s, k, form in KAKARI:
        for kanji, forms in VERBS:
            if form == IZEN:
                print(f"{y}{k}{forms[RENYOU]}けれ\t{s}{k}{surface(kanji, forms, RENYOU)}けれ\t係り結び{k}+けれ")
            else:
                print(f"{y}{k}{forms[RENYOU]}ける\t{s}{k}{surface(kanji, forms, RENYOU)}ける\t係り結び{k}+ける")


if __name__ == "__main__":
    main()
