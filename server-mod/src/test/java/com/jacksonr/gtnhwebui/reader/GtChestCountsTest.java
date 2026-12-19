package com.jacksonr.gtnhwebui.reader;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import net.minecraft.item.Item;
import net.minecraft.item.ItemStack;

import org.junit.Test;

public class GtChestCountsTest {

    private static ItemStack stack(int size) {
        ItemStack stack = new ItemStack((Item) null);
        stack.stackSize = size;
        return stack;
    }

    @Test
    public void sumsMainCountAndBothExtraSlots() {
        ItemCounts counts = new ItemCounts();
        GtChestCounts.add(counts, stack(1), 100L, stack(5), stack(7));

        assertEquals(
            Long.valueOf(112L),
            counts.counts()
                .get("unknown:0:0"));
    }

    @Test
    public void skipsNullMainAndEmptySlots() {
        ItemCounts counts = new ItemCounts();
        GtChestCounts.add(counts, null, 100L, stack(0), null);

        assertTrue(
            counts.counts()
                .isEmpty());
    }
}
