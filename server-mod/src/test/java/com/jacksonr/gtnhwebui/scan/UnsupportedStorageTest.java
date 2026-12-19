package com.jacksonr.gtnhwebui.scan;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class UnsupportedStorageTest {

    @Test
    public void reportsInventoriesWithoutAReader() {
        assertTrue(UnsupportedStorage.shouldReport(true, false));
    }

    @Test
    public void skipsHandledOrNonInventoryBlocks() {
        assertFalse(UnsupportedStorage.shouldReport(true, true));
        assertFalse(UnsupportedStorage.shouldReport(false, false));
    }
}
