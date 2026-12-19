package com.jacksonr.gtnhwebui.reader;

import static org.junit.Assert.assertEquals;

import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;

import org.junit.Test;

public class JabbaLinkIdsTest {

    @Test
    public void returnsLowestIdInLinkedGroup() {
        Map<Integer, HashSet<Integer>> links = new HashMap<Integer, HashSet<Integer>>();
        links.put(9, new HashSet<Integer>(Arrays.asList(4, 2)));

        assertEquals(2, JabbaLinkIds.canonical(9, links));
    }

    @Test
    public void returnsOwnIdWhenNotLinked() {
        assertEquals(9, JabbaLinkIds.canonical(9, Collections.emptyMap()));
    }

    @Test(expected = IllegalArgumentException.class)
    public void rejectsNonMapLinksValue() {
        JabbaLinkIds.canonical(9, "not a map");
    }

    @Test(expected = IllegalArgumentException.class)
    public void rejectsNonIterableGroup() {
        Map<Integer, Object> links = new HashMap<Integer, Object>();
        links.put(9, "not iterable");

        JabbaLinkIds.canonical(9, links);
    }
}
