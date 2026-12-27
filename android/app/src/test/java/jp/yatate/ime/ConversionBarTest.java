package jp.yatate.ime;

import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import org.junit.Test;
import static org.junit.Assert.*;

public class ConversionBarTest {
    private final List<String> words = Arrays.asList("甲", "乙", "丙", "丁", "戊", "長い語");

    @Test public void pageUsesAbsoluteIndices() {
        List<ConversionBar.Slot> slots = ConversionBar.slots(words, 4, 60, 5, s -> s.length() * 10);
        assertEquals(4, ConversionBar.hit(slots, 0));
        assertEquals(-1, ConversionBar.hit(slots, 10));
        assertEquals(5, ConversionBar.hit(slots, 15));
        assertEquals(-1, ConversionBar.hit(slots, 45));
    }

    @Test public void narrowAndEmpty() {
        for (int width = 1; width <= 100; width++) {
            for (int i = 0; i < words.size(); i++) {
                List<ConversionBar.Slot> slots = ConversionBar.slots(words, i, width, 5, s -> s.length() * 10);
                boolean found = false;
                for (ConversionBar.Slot slot : slots) {
                    assertTrue(slot.left >= 0 && slot.right <= width);
                    assertEquals(slot.index, ConversionBar.hit(slots, (slot.left + slot.right) / 2));
                    found |= slot.index == i;
                }
                assertTrue(found);
            }
        }
        assertTrue(ConversionBar.slots(Collections.emptyList(), 0, 60, 5, s -> 10).isEmpty());
        assertTrue(ConversionBar.slots(words, 0, 0, 5, s -> 10).isEmpty());
    }

    @Test public void scalarOffsets() {
        assertArrayEquals(new int[]{2, 5}, ConversionBar.focus("𠮷野𠮷山", 1, 2));
        assertNull(ConversionBar.focus("今日", 0, 0));
        assertNull(ConversionBar.focus("今日", -1, 1));
        assertNull(ConversionBar.focus("今日", 1, Integer.MAX_VALUE));
    }
}
