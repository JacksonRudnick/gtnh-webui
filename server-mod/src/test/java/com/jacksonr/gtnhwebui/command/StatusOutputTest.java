package com.jacksonr.gtnhwebui.command;

import static org.junit.Assert.assertEquals;

import java.time.Instant;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.junit.Test;

import com.jacksonr.gtnhwebui.ingest.IngestStatus;

public class StatusOutputTest {

    private static Map<String, Long> items(long iron, long gold) {
        Map<String, Long> map = new LinkedHashMap<String, Long>();
        map.put("minecraft:iron_ingot:0", iron);
        map.put("minecraft:gold_ingot:0", gold);
        return map;
    }

    @Test
    public void printsIdleStatusWithSectionsAndSortedItems() {
        StatusModel model = new StatusModel();
        model.lastRoundEpochMillis = Instant.parse("2026-12-27T02:14:00Z")
            .toEpochMilli();
        model.scanWorkMs = 2.345;
        model.roundDurationMs = 4000.0;
        model.loadedContainers = 2;
        model.unloadedContainers = 1;
        model.droppedUnclaimed = 0;
        model.items = items(1472, 28);

        List<String> lines = StatusOutput.lines(model, model.lastRoundEpochMillis + 65000L);

        assertEquals(
            Arrays.asList(
                "Status: idle",
                "Last round: 2026-12-27T02:14:00Z (65s ago)",
                "Scan time: 2.35 ms work, 4.00 s wall",
                "Ingest: off",
                "Containers: 3 total (2 loaded, 1 unloaded)",
                "Loaded claimed chunks: 2 containers",
                "Retained unloaded claimed chunks: 1 containers",
                "Unclaimed dropped: 0 containers",
                "Items: 2 types, 1500 total",
                "  minecraft:gold_ingot:0 x 28",
                "  minecraft:iron_ingot:0 x 1472"),
            lines);
    }

    @Test
    public void printsScanningProgressAndNeverRound() {
        StatusModel model = new StatusModel();
        model.scanning = true;
        model.chunksProcessed = 3;
        model.chunksTotal = 10;
        model.items = new LinkedHashMap<String, Long>();

        List<String> lines = StatusOutput.lines(model, 0L);

        assertEquals("Status: scanning (3/10 chunks)", lines.get(0));
        assertEquals("Last round: never", lines.get(1));
        assertEquals("Items: 0 types, 0 total", lines.get(8));
        assertEquals(9, lines.size());
    }

    @Test
    public void capsVeryLongItemLists() {
        StatusModel model = new StatusModel();
        Map<String, Long> map = new LinkedHashMap<String, Long>();
        for (int i = 0; i < 52; i++) {
            String suffix = i < 10 ? "0" + i : Integer.toString(i);
            map.put("item:" + suffix, 1L);
        }
        model.items = map;

        List<String> lines = StatusOutput.lines(model, 0L);

        assertEquals(9 + 50 + 1, lines.size());
        assertEquals("  item:00 x 1", lines.get(9));
        assertEquals("  item:49 x 1", lines.get(58));
        assertEquals("  ... and 2 more items", lines.get(59));
    }

    private static String ingestLine(IngestStatus status, long nowMillis) {
        StatusModel model = new StatusModel();
        model.ingest = status;
        for (String line : StatusOutput.lines(model, nowMillis)) {
            if (line.startsWith("Ingest: ")) {
                return line;
            }
        }
        return null;
    }

    @Test
    public void printsIngestStatusLine() {
        long now = 100000L;
        assertEquals("Ingest: off", ingestLine(IngestStatus.off(), now));
        assertEquals("Ingest: starting", ingestLine(IngestStatus.starting(), now));
        assertEquals("Ingest: ok (round 412, 12s ago)", ingestLine(IngestStatus.ok(412, now - 12000L), now));
        assertEquals(
            "Ingest: unreachable (round 412, HTTP 503)",
            ingestLine(IngestStatus.unreachable(412, 503, now - 12000L), now));
        assertEquals(
            "Ingest: unreachable (round 412, no response)",
            ingestLine(IngestStatus.unreachable(412, 0, now - 12000L), now));
    }

    @Test
    public void printsDisabledReasonOnly() {
        StatusModel model = new StatusModel();
        model.disabled = true;
        model.disabledReason = "No ServerUtilities teams exist";

        List<String> lines = StatusOutput.lines(model, 0L);

        assertEquals(Arrays.asList("Status: disabled: No ServerUtilities teams exist"), lines);
    }
}
