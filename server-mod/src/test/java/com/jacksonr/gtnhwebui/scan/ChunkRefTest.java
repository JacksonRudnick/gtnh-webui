package com.jacksonr.gtnhwebui.scan;

import static org.junit.Assert.assertEquals;

import org.junit.Test;

public class ChunkRefTest {

    @Test
    public void blockKeyConvertsChunkLocalCoordinatesToWorldCoordinates() {
        ChunkRef ref = new ChunkRef(0, 32, -4);

        assertEquals("0:517:64:-57", ref.blockKey(5, 64, 7));
    }
}
