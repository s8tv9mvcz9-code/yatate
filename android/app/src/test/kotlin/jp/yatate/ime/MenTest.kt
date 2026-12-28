package jp.yatate.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** 面の切り替へ（iPhone・web と同じ）: 主は かな と 記號、英數は記號の面の脇。 */
class MenTest {
    @Test
    fun mainKeyOnlySwapsKanaAndKigou() {
        assertEquals(Men.KIGOU, Men.KANA.next)
        assertEquals(Men.KANA, Men.KIGOU.next)
        assertEquals(Men.KANA, Men.EISU.next)
    }

    @Test
    fun eisuIsReachedFromKigou() {
        assertNull(Men.KANA.waki)
        assertEquals(Men.EISU, Men.KIGOU.waki)
        assertEquals(Men.KIGOU, Men.EISU.waki)
    }
}
