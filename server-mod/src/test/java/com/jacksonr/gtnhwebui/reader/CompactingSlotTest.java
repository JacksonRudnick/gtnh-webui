package com.jacksonr.gtnhwebui.reader;

import static org.junit.Assert.assertEquals;

import org.junit.Test;

public class CompactingSlotTest {

    @Test
    public void usesSecondSlotWhenEnabledAndPopulated() {
        assertEquals(1, CompactingSlot.choose(true, true, true));
    }

    @Test
    public void fallsBackToFirstSlotWhenSecondIsNotPopulated() {
        assertEquals(0, CompactingSlot.choose(true, false, true));
    }

    @Test
    public void fallsBackToFirstSlotWhenSecondIsDisabled() {
        assertEquals(0, CompactingSlot.choose(false, false, true));
    }

    @Test
    public void returnsNoSlotWhenNothingIsEnabled() {
        assertEquals(-1, CompactingSlot.choose(false, false, false));
        assertEquals(-1, CompactingSlot.choose(true, false, false));
    }
}
