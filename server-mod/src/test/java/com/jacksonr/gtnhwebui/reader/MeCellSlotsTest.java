package com.jacksonr.gtnhwebui.reader;

import static org.junit.Assert.assertArrayEquals;

import org.junit.Test;

public class MeCellSlotsTest {

    @Test
    public void chestReadsCellSlotOne() {
        assertArrayEquals(new int[] { 1 }, MeCellSlots.of(true, 1));
    }

    @Test
    public void driveReadsEveryCellSlot() {
        assertArrayEquals(new int[] { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9 }, MeCellSlots.of(false, 10));
    }

    @Test
    public void noCellsMeansNoSlots() {
        assertArrayEquals(new int[0], MeCellSlots.of(false, 0));
    }
}
