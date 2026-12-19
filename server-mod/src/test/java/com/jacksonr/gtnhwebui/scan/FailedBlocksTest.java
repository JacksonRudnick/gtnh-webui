package com.jacksonr.gtnhwebui.scan;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class FailedBlocksTest {

    @Test
    public void skipsSamePositionAndSignatureAfterFailure() {
        FailedBlocks failed = new FailedBlocks();
        failed.recordFailure("0:1:2:3", "TileA|BlockA|0");

        assertTrue(failed.shouldSkip("0:1:2:3", "TileA|BlockA|0"));
        assertFalse(failed.shouldSkip("0:1:2:3", "TileB|BlockA|0"));
    }

    @Test
    public void changingSignatureClearsOldFailure() {
        FailedBlocks failed = new FailedBlocks();
        failed.recordFailure("0:1:2:3", "TileA|BlockA|0");

        assertFalse(failed.shouldSkip("0:1:2:3", "TileA|BlockB|0"));
        assertFalse(failed.shouldSkip("0:1:2:3", "TileA|BlockA|0"));
    }

    @Test
    public void remembersFailedContainerIdUntilSignatureChanges() {
        FailedBlocks failed = new FailedBlocks();
        failed.recordFailure("0:1:2:3", "TileA|BlockA|0", "ender:global:5");

        assertTrue(failed.shouldSkip("0:1:2:3", "TileA|BlockA|0"));
        assertEquals("ender:global:5", failed.failedContainerId("0:1:2:3"));

        assertFalse(failed.shouldSkip("0:1:2:3", "TileB|BlockA|0"));
        assertEquals("0:1:2:3", failed.failedContainerId("0:1:2:3"));
    }

    @Test
    public void differentPositionsAreIndependent() {
        FailedBlocks failed = new FailedBlocks();
        failed.recordFailure("0:1:2:3", "TileA|BlockA|0");

        assertFalse(failed.shouldSkip("0:4:5:6", "TileA|BlockA|0"));
    }
}
