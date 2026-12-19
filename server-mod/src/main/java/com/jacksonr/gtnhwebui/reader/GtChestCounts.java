package com.jacksonr.gtnhwebui.reader;

import net.minecraft.item.ItemStack;

final class GtChestCounts {

    private GtChestCounts() {}

    static void add(ItemSink out, ItemStack main, long mainCount, ItemStack... extra) {
        if (main != null && mainCount > 0) {
            out.add(main, mainCount);
        }
        if (extra == null) {
            return;
        }
        for (ItemStack stack : extra) {
            if (stack != null && stack.stackSize > 0) {
                out.add(stack, stack.stackSize);
            }
        }
    }
}
