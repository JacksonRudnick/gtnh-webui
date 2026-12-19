package com.jacksonr.gtnhwebui.reader;

final class MeCellSlots {

    private MeCellSlots() {}

    static int[] of(boolean meChest, int cellCount) {
        if (meChest) {
            return new int[] { 1 };
        }
        int count = Math.max(0, cellCount);
        int[] slots = new int[count];
        for (int i = 0; i < count; i++) {
            slots[i] = i;
        }
        return slots;
    }
}
