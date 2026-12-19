package com.jacksonr.gtnhwebui.reader;

import static org.junit.Assert.assertEquals;

import org.junit.Test;

public class EnderSharedIdTest {

    @Test
    public void usesOwnerAndFrequency() {
        assertEquals("enderstorage:Steve:42", EnderSharedId.of("Steve", 42));
    }

    @Test
    public void treatsMissingOwnerAsGlobal() {
        assertEquals("enderstorage:global:7", EnderSharedId.of(null, 7));
        assertEquals("enderstorage:global:7", EnderSharedId.of("  ", 7));
    }
}
