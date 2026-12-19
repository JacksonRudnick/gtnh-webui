package com.jacksonr.gtnhwebui.ingest;

import static org.junit.Assert.assertEquals;

import org.junit.Test;

public class LinkResponseTest {

    @Test
    public void reportsSuccessAndFailureReasons() {
        assertEquals("Account linked.", LinkResponse.message(200, "{\"ok\":true}"));
        assertEquals("Wrong code.", LinkResponse.message(400, "{\"ok\":false,\"reason\":\"Wrong code.\"}"));
        assertEquals("Code expired.", LinkResponse.message(410, "{\"ok\":false,\"reason\":\"Code expired.\"}"));
        assertEquals("Web app unreachable.", LinkResponse.message(0, ""));
    }

    @Test
    public void fallsBackToHttpStatus() {
        assertEquals("Link failed (HTTP 500).", LinkResponse.message(500, ""));
    }
}
