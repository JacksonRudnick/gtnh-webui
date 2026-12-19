package com.jacksonr.gtnhwebui.scan;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;

import org.junit.Test;

public class UnsupportedReportsTest {

    private static Map<String, String> report(String id, String className) {
        Map<String, String> map = new LinkedHashMap<String, String>();
        map.put(id, className);
        return map;
    }

    @Test
    public void keepsReportForUnloadedClaimedChunk() {
        UnsupportedReports reports = new UnsupportedReports();
        reports.recordChunk("0:1:2", report("0:1:64:2", "example.Barrel"));
        Set<String> claimed = new HashSet<String>(Collections.singletonList("0:1:2"));

        assertEquals(
            "example.Barrel",
            reports.snapshot(claimed)
                .get("0:1:64:2"));
    }

    @Test
    public void replacesChunkReportAndRemovesUnclaimedChunk() {
        UnsupportedReports reports = new UnsupportedReports();
        Set<String> claimed = new HashSet<String>(Collections.singletonList("0:1:2"));
        reports.recordChunk("0:1:2", report("0:1:64:2", "example.Barrel"));
        reports.recordChunk("0:1:2", Collections.<String, String>emptyMap());

        assertTrue(
            reports.snapshot(claimed)
                .isEmpty());

        reports.recordChunk("0:1:2", report("0:1:64:2", "example.Barrel"));
        reports.removeChunk("0:1:2");

        assertTrue(
            reports.snapshot(claimed)
                .isEmpty());
    }
}
