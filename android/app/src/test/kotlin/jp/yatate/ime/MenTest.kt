package jp.yatate.ime

import org.junit.Assert.assertEquals
import org.junit.Test

/** 面の切り替へ（iPhone・web と同じ）: 主は かな と 記號 だけを行き來する。 */
class MenTest {
    @Test
    fun mainKeyOnlySwapsKanaAndKigou() {
        assertEquals(Men.KIGOU, Men.KANA.next)
        assertEquals(Men.KANA, Men.KIGOU.next)
        assertEquals(Men.KANA, Men.EISU.next)
    }
}
