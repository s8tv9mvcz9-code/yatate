package jp.yatate.ime;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

// Geometry only. Indices always refer to the original Rust candidate list.
final class ConversionBar {
    private ConversionBar() {}

    interface Measure {
        float width(String text);
    }

    static final class Slot {
        final int index;
        final float left, right;

        Slot(int index, float left, float right) {
            this.index = index;
            this.left = left;
            this.right = right;
        }
    }

    static List<Slot> slots(List<String> items, int chosen, float width, float gap, Measure measure) {
        if (items.isEmpty() || width <= 0) return Collections.emptyList();
        int active = chosen >= 0 && chosen < items.size() ? chosen : 0;
        int first = active - active % 4;
        int limit = Math.min(first + 4, items.size());
        float[] widths = new float[limit - first];
        for (int i = first; i < limit; ++i) {
            widths[i - first] = Math.min(width, measure.width(items.get(i)));
        }
        // Keep the page stable until the active item would fall outside it.
        int start = active;
        float used = widths[active - first];
        while (start > first && used + gap + widths[start - first - 1] <= width) {
            used += gap + widths[--start - first];
        }
        List<Slot> result = new ArrayList<>(4);
        float x = 0;
        for (int i = start; i < limit; ++i) {
            float end = x + widths[i - first];
            if (i > active && end > width) break;
            result.add(new Slot(i, x, Math.min(width, end)));
            x = end + gap;
        }
        return result;
    }

    static int hit(List<Slot> slots, float x) {
        for (Slot slot : slots) {
            if (x >= slot.left && x < slot.right) return slot.index;
        }
        return -1;
    }

    // Rust chars() counts Unicode scalar values. Canvas takes UTF-16 offsets.
    static int[] focus(String text, int start, int length) {
        int count = text.codePointCount(0, text.length());
        if (start < 0 || length <= 0 || start > count || length > count - start) return null;
        int left = text.offsetByCodePoints(0, start);
        return new int[] {left, text.offsetByCodePoints(left, length)};
    }
}
