package jp.yatate.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

// 作業帯の場所決め — 綴りの鍵（#87）と、四件づつの候補の組を一つの帯に並べる。
// 描くのも触れるのもこの並びなので、番号が元の候補の番号のままであることを縛る。
class BarSlotsTest {

    private val cands = listOf("甲", "乙", "丙", "丁", "戊", "己")

    private fun slots(
        chosen: Int, daian: List<String>, from: String, width: Float, c: List<String> = cands
    ) = barSlots(c, chosen, daian, from, width, 5f) { it.length * 10f }

    @Test
    fun 綴りの鍵の後に候補の組が続く() {
        val s = slots(4, listOf("こむがう"), "", 400f)
        assertEquals(BarItem("綴 こむがう", BarItem.Kind.DAIAN, 0), s[0].item)
        assertEquals("五件目からの組で、番号は元のまま", listOf(4, 5), s.drop(1).map { it.item.index })
        assertEquals(s[0].right + 5f, s[1].left, 0.001f)
    }

    @Test
    fun 綴りの鍵が無ければ左端から候補() {
        val s = slots(0, emptyList(), "", 400f)
        assertEquals(listOf("甲", "乙", "丙", "丁"), s.map { it.item.label })
        assertEquals(0f, s[0].left, 0f)
    }

    @Test
    fun 幅が足りなくても選択中の候補と最初の鍵は残り重ならない() {
        val c = cands.dropLast(1) + "とても長い候補の語"
        for (width in 20..400) for (chosen in c.indices) {
            val s = slots(chosen, listOf("こむがう", "こむごう"), "こんごう", width.toFloat(), c)
            assertEquals(BarItem.Kind.REVERT, s[0].item.kind)
            assertTrue(s.any { it.item.kind == BarItem.Kind.CANDIDATE && it.item.index == chosen })
            for (i in s.indices) {
                assertTrue(s[i].left < s[i].right && s[i].right <= width + 0.01f)
                if (i > 0) assertTrue(s[i - 1].right <= s[i].left)
            }
        }
    }

    @Test
    fun 何も無ければ空() {
        assertTrue(slots(0, emptyList(), "", 100f, emptyList()).isEmpty())
        assertTrue(slots(0, listOf("かう"), "", 0f).isEmpty())
    }
}
