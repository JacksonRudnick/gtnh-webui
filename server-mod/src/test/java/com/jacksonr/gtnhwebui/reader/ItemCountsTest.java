package com.jacksonr.gtnhwebui.reader;

import static org.junit.Assert.assertEquals;

import java.util.Arrays;
import java.util.Map;

import net.minecraft.item.Item;
import net.minecraft.item.ItemStack;

import org.junit.Test;

public class ItemCountsTest {

    @Test
    public void mergesCountsForSameKey() {
        ItemCounts counts = new ItemCounts();
        counts.add("minecraft:iron_ingot:0", 32);
        counts.add("minecraft:iron_ingot:0", 32);

        assertEquals(
            Long.valueOf(64),
            counts.counts()
                .get("minecraft:iron_ingot:0"));
    }

    @Test
    public void ignoresZeroAndNegativeCounts() {
        ItemCounts counts = new ItemCounts();
        counts.add("minecraft:iron_ingot:0", 0);
        counts.add("minecraft:iron_ingot:0", -5);

        assertEquals(
            0,
            counts.counts()
                .size());
    }

    @Test
    public void sinkOverloadSkipsNullStacksAndUsesItemKeys() {
        ItemCounts counts = new ItemCounts();
        counts.add((ItemStack) null, 4);
        counts.add(new ItemStack((Item) null), 5);

        assertEquals(
            1,
            counts.counts()
                .size());
        assertEquals(
            Long.valueOf(5),
            counts.counts()
                .get("unknown:0:0"));
    }

    @Test
    public void keepsInsertionOrderAndSeparateKeys() {
        ItemCounts counts = new ItemCounts();
        counts.add("a:1", 1);
        counts.add("b:2", 2);
        counts.add("a:1", 3);

        assertEquals(
            Arrays.asList("a:1", "b:2"),
            Arrays.asList(
                counts.counts()
                    .keySet()
                    .toArray(new String[0])));
        Map<String, Long> map = counts.counts();
        assertEquals(Long.valueOf(4), map.get("a:1"));
        assertEquals(Long.valueOf(2), map.get("b:2"));
    }
}
