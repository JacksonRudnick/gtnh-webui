package com.jacksonr.gtnhwebui.reader;

import static org.junit.Assert.assertEquals;

import net.minecraft.item.Item;
import net.minecraft.item.ItemStack;

import org.junit.Test;

public class ItemKeysTest {

    @Test
    public void normalItemIncludesDamageIncludingZero() {
        assertEquals("minecraft:iron_ingot:0", ItemKeys.format("minecraft:iron_ingot", 265, 0, false));
        assertEquals("minecraft:wool:3", ItemKeys.format("minecraft:wool", 35, 3, false));
    }

    @Test
    public void wearItemDropsDamage() {
        assertEquals("minecraft:diamond_pickaxe", ItemKeys.format("minecraft:diamond_pickaxe", 278, 42, true));
    }

    @Test
    public void malformedStackWithNoItemGetsUnknownKey() {
        assertEquals("unknown:0:0", ItemKeys.of(new ItemStack((Item) null)));
    }

    @Test
    public void missingRegistryNameFallsBackToNumericId() {
        assertEquals("unknown:999:0", ItemKeys.format(null, 999, 0, false));
        assertEquals("unknown:999:7", ItemKeys.format(null, 999, 7, false));
        assertEquals("unknown:999", ItemKeys.format(null, 999, 7, true));
    }
}
