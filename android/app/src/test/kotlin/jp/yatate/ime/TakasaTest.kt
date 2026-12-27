package jp.yatate.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TakasaTest {
    @Test
    fun 普通の電話では指に合ふ高さで_画面の半分を超えない() {
        assertEquals(893, Takasa.kimeru(1080, 2400, 2.625f)) // 411 x 914 dp
        assertEquals(640, Takasa.kimeru(720, 1280, 2f)) // 360 x 640 dp の小さい画面は半分まで
    }

    @Test
    fun 横に倒しても書く所が残る() {
        val h = Takasa.kimeru(2400, 1080, 2.625f)
        assertEquals(648, h)
        assertTrue(h < 1080)
    }

    @Test
    fun 大きい画面でも間延びしない() {
        assertEquals(680, Takasa.kimeru(1600, 2560, 2f)) // 800 x 1280 dp の板
    }
}
