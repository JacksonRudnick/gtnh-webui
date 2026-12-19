package com.jacksonr.gtnhwebui.ingest;

import static org.junit.Assert.assertEquals;

import org.junit.Test;

public class IngestUrlsTest {

    @Test
    public void derivesSiblingEndpointFromRoundUrl() {
        assertEquals(
            "http://gtnh-webui:8787/ingest/link",
            IngestUrls.sibling("http://gtnh-webui:8787/ingest/round", "link"));
        assertEquals("http://host:8787/link", IngestUrls.sibling("http://host:8787/", "link"));
        assertEquals("http://host:8787/link", IngestUrls.sibling("http://host:8787", "link"));
    }
}
