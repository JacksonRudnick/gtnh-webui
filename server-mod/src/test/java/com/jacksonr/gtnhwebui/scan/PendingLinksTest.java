package com.jacksonr.gtnhwebui.scan;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class PendingLinksTest {

    @Test
    public void allowsOneLinkRequestPerPlayerAtATime() {
        PendingLinks pending = new PendingLinks();
        assertTrue(pending.tryStart("u1"));
        assertFalse(pending.tryStart("u1"));
        assertTrue(pending.tryStart("u2"));
        pending.finish("u1");
        assertTrue(pending.tryStart("u1"));
    }
}
