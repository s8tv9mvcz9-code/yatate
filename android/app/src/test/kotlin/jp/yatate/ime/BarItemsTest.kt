package jp.yatate.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

// 作業帯の並び — 綴りの鍵（戻す・代案）を頭に、普通の候補と分けて置く。
// 押した場所から「何を押したか」を引くのもこの並びなので、ここがずれると
// 代案を押したのに候補を選んでしまふ（あるいはその逆）。
class BarItemsTest {

    @Test
    fun 代案は候補の前に別の種類で並ぶ() {
        val items = barItems(listOf("混合", "金剛", "こんごう"), listOf("こむがう"), "")
        assertEquals(BarItem.Kind.DAIAN, items[0].kind)
        assertEquals("綴 こむがう", items[0].label)
        assertEquals(0, items[0].index)
        assertEquals(listOf("混合", "金剛", "こんごう"), items.drop(1).map { it.label })
        assertTrue(items.drop(1).all { it.kind == BarItem.Kind.CANDIDATE })
        assertEquals("候補の番号は候補の中で数へる", listOf(0, 1, 2), items.drop(1).map { it.index })
    }

    @Test
    fun 差し替へた後は戻す鍵が頭に立つ() {
        val items = barItems(listOf("金剛", "混合"), emptyList(), "こんごう")
        assertEquals(BarItem("↶ こんごう", BarItem.Kind.REVERT, 0), items[0])
        assertEquals(BarItem("金剛", BarItem.Kind.CANDIDATE, 0), items[1])
    }

    @Test
    fun 候補は先頭の四つまで_綴りの鍵は数へない() {
        val cands = (1..9).map { "候$it" }
        val items = barItems(cands, listOf("かう", "くわう"), "")
        assertEquals(2, items.count { it.kind == BarItem.Kind.DAIAN })
        assertEquals(4, items.count { it.kind == BarItem.Kind.CANDIDATE })
    }

    @Test
    fun 何も無ければ空() {
        assertTrue(barItems(emptyList(), emptyList(), "").isEmpty())
    }
}
