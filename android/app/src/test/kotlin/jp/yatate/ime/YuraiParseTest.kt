package jp.yatate.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// 候補の由来（ふりがなと出典）の TSV の読み取りを縛る。
//
// 由来を決めるのは核（core/src/yurai.rs）で、Kotlin が持つ論理はこの読み取りだけである。
// 核が実際に吐く形との一致は `android/rust` の `由来はふりがなと出典を返す` が縛る
// （ここに置いた手本は、その試験が見てゐる こむがう → 金剛 の形を写したもの）。

class YuraiParseTest {

    private val kongou = listOf(
        "金剛\tこむがう",
        "ruby\t金\tこむ",
        "ruby\t剛\tがう",
        "src\tjisho\t普段の言葉の辞書（azooKey 既定辞書）\tこんごう → 金剛",
        "src\tkanazukai\t歴史的仮名遣ひ（契沖『和字正濫鈔』）\t綴り「こむがう」を現代仮名遣ひ「こんごう」へ畳んで引き、綴りは書き手のまま",
        "src\tjion\t字音仮名遣ひ（本居宣長『字音仮字用格』・『廣韻』）\t剛 がう — 音韻地位「見開一唐平」",
    ).joinToString("\n", postfix = "\n")

    @Test
    fun `表記と読みと字ごとのふりがなが取れる`() {
        val y = parseYurai(kongou)!!
        assertEquals("金剛", y.surface)
        assertEquals("こむがう", y.yomi)
        assertEquals(listOf(Rubi("金", "こむ"), Rubi("剛", "がう")), y.rubi)
    }

    @Test
    fun `出典は種類と名と中身に分かれる`() {
        val y = parseYurai(kongou)!!
        assertEquals(listOf("jisho", "kanazukai", "jion"), y.shutten.map { it.kind })
        assertEquals("字音仮名遣ひ（本居宣長『字音仮字用格』・『廣韻』）", y.shutten[2].mei)
        assertTrue(y.shutten[2].naiyou.startsWith("剛 がう"))
    }

    /// 送り仮名・助詞は読みが空（振らない）。末尾の空の列を落とさないこと。
    @Test
    fun `仮名の区切りは読みが空`() {
        val y = parseYurai("今日は\tけふは\nruby\t今日\tけふ\nruby\tは\t\n")!!
        assertEquals(listOf(Rubi("今日", "けふ"), Rubi("は", "")), y.rubi)
        assertTrue(y.shutten.isEmpty())
    }

    @Test
    fun `空なら見せるものが無い`() {
        assertNull(parseYurai(""))
        assertNull(parseYurai("\n"))
        assertNull("一行目に読みの列が無い", parseYurai("金剛\n"))
    }

    @Test
    fun `知らない行と列の足りない行は黙つて捨てる`() {
        val y = parseYurai("學校\tがくかう\nruby\t學\nmystery\tx\ty\nsrc\tkyuji\t新字体→旧字体の対応表（bungo-rag）\t学→學\nsrc\tjisho\n")!!
        assertTrue(y.rubi.isEmpty())
        assertEquals(listOf(Shutten("kyuji", "新字体→旧字体の対応表（bungo-rag）", "学→學")), y.shutten)
    }

    /// 読みが空でも表記があれば由来は立つ（核は表記を丸ごと一つにして返す）。
    @Test
    fun `読みが空でも表記があれば読める`() {
        val y = parseYurai("金剛\t\nruby\t金剛\t\n")!!
        assertEquals("", y.yomi)
        assertEquals(listOf(Rubi("金剛", "")), y.rubi)
    }
}
