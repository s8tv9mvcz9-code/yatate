package jp.yatate.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class IroTest {
    // 核（core/src/iro.rs の tsv）が返す形そのまま
    private val aishu = "iro\t#6C848D\t藍鼠\t0.900\tshima\t縞\njouchou\taishu\t哀愁\t1.000\n" +
        "some\thiru\t#B9D2DC\t#EBF4F7\t#A5C1CB\t#27424B\t#436A77\t#FFFFFF\t0.42\n" +
        "some\tyoru\t#15272E\t#2D3E44\t#1A2C33\t#B8D7E2\t#90B9C8\t#141210\t0.33\n"

    @Test
    fun 核の形を読む() {
        val i = parseIro(aishu)
        assertEquals("藍鼠", i.mei)
        assertEquals(listOf("哀愁"), i.jouchou)
        assertEquals(0xFF6C848D.toInt(), i.hex)
        assertEquals(0xFFB9D2DC.toInt(), i.hiru!!.ji)
        assertEquals(0xFF90B9C8.toInt(), i.yoru!!.sashi)
    }

    @Test
    fun 弱い信号と壊れた行は無地() {
        assertNull(parseIro("iro\t#F8FBF8\t白磁\t0.000\tplain\t無地\n").hiru)
        assertNull(parseIro("some\thiru\t#B9D2DC\t赤\t\t\t\t\t0.42\n").hiru)
        assertEquals(Iro.MUJI, parseIro(""))
    }

    @Test
    fun 控へは矢立の書いた段落だけ() {
        val k = Kakitome()
        k.kaku("悲しき")
        k.kaku("涙")
        k.kesu()
        assertEquals("悲しき", k.text)
        k.kaku("雨\n春")
        assertEquals("春", k.text)
        k.kaku("𠮷")
        k.kesu()
        assertEquals("春", k.text)
        k.aratameru(ireru = false)
        k.kaku("秘密")
        assertEquals("", k.text)
    }
}
