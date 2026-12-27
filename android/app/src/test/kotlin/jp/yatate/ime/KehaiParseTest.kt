package jp.yatate.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// 墨の氣配の TSV の読み取り。核が実際に吐く形との一致は android/rust の試験が縛る。
class KehaiParseTest {

    @Test
    fun `峰と墨と段が取れる`() {
        val k = parseKehai(
            "peak\tgyo\tら\nink\tgyo\tら\t1.0\nink\tmoji\t。\t0.25\ndan\tら\t0.0\t0.1\t1.0\t0.5\t0.0\n"
        )
        assertEquals("ら", k.peak)
        assertEquals(1f, k.ink["ら"]!!, 1e-6f)
        assertEquals(0.25f, k.ink["。"]!!, 1e-6f)
        assertEquals(listOf(0f, 0.1f, 1f, 0.5f, 0f), k.dan["ら"])
    }

    @Test
    fun `空や知らない行では無地`() {
        for (t in listOf("", "\n", "nazo\tx\t1\n", "ink\tgyo\tあ\tx\n")) {
            val k = parseKehai(t)
            assertNull(k.peak)
            assertTrue(k.ink.isEmpty() && k.dan.isEmpty())
        }
    }
}
