package com.jacksonr.gtnhwebui.command;

import static org.junit.Assert.assertEquals;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.junit.Test;

public class InspectOutputTest {

    @Test
    public void printsHeaderTotalAndItemLines() {
        Map<String, Long> counts = new LinkedHashMap<String, Long>();
        counts.put("minecraft:iron_ingot:0", 100L);

        List<String> lines = InspectOutput.lines("TileEntityChest", 10, 64, -20, null, counts);

        assertEquals(2, lines.size());
        assertEquals("Inspected TileEntityChest at 10, 64, -20: total 100 items", lines.get(0));
        assertEquals("  minecraft:iron_ingot:0 x 100", lines.get(1));
    }

    @Test
    public void printsSharedIdWhenPresent() {
        Map<String, Long> counts = new LinkedHashMap<String, Long>();
        counts.put("minecraft:iron_ingot:0", 9L);

        List<String> lines = InspectOutput.lines("TileEntityBarrel", 1, 2, 3, "ender:global:12", counts);

        assertEquals("Inspected TileEntityBarrel at 1, 2, 3 sharedId=ender:global:12: total 9 items", lines.get(0));
    }

    @Test
    public void emptyContainerPrintsZeroTotal() {
        List<String> lines = InspectOutput.lines("TileEntityChest", 0, 0, 0, null, new LinkedHashMap<String, Long>());

        assertEquals(1, lines.size());
        assertEquals("Inspected TileEntityChest at 0, 0, 0: total 0 items", lines.get(0));
    }

    @Test
    public void sumsAllItemCountsIntoTotal() {
        Map<String, Long> counts = new LinkedHashMap<String, Long>();
        counts.put("minecraft:iron_ingot:0", 1472L);
        counts.put("minecraft:gold_ingot:0", 28L);

        List<String> lines = InspectOutput.lines("TileEntityBarrel", 4, 5, 6, null, counts);

        assertEquals("Inspected TileEntityBarrel at 4, 5, 6: total 1500 items", lines.get(0));
        assertEquals("  minecraft:iron_ingot:0 x 1472", lines.get(1));
        assertEquals("  minecraft:gold_ingot:0 x 28", lines.get(2));
    }
}
