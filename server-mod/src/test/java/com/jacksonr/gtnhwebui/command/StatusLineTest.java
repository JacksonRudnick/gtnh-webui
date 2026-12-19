package com.jacksonr.gtnhwebui.command;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class StatusLineTest {

    @Test
    public void joinsRemainingArgsWithSpacesAndTrims() {
        assertEquals("mining titanium", StatusLine.join(new String[] { "me", "mining", "titanium" }, 1));
        assertEquals("", StatusLine.join(new String[] { "me" }, 1));
    }

    @Test
    public void enforcesSixtyCharacterLimit() {
        assertFalse(StatusLine.tooLong(repeat('a', 60)));
        assertTrue(StatusLine.tooLong(repeat('a', 61)));
        assertFalse(StatusLine.tooLong(""));
    }

    private static String repeat(char value, int count) {
        StringBuilder builder = new StringBuilder();
        for (int i = 0; i < count; i++) {
            builder.append(value);
        }
        return builder.toString();
    }
}
