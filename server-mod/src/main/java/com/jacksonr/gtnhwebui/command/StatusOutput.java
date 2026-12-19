package com.jacksonr.gtnhwebui.command;

import java.time.Instant;
import java.time.temporal.ChronoUnit;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;

import com.jacksonr.gtnhwebui.ingest.IngestStatus;

public final class StatusOutput {

    private static final int MAX_ITEM_LINES = 50;

    private StatusOutput() {}

    public static List<String> lines(StatusModel model, long nowMillis) {
        List<String> lines = new ArrayList<String>();
        if (model.disabled) {
            lines.add("Status: disabled: " + model.disabledReason);
            return lines;
        }

        if (model.scanning) {
            lines.add("Status: scanning (" + model.chunksProcessed + "/" + model.chunksTotal + " chunks)");
        } else {
            lines.add("Status: idle");
        }

        if (model.lastRoundEpochMillis == null) {
            lines.add("Last round: never");
        } else {
            long last = model.lastRoundEpochMillis.longValue();
            long ageSeconds = Math.max(0L, (nowMillis - last) / 1000L);
            lines.add(
                "Last round: " + Instant.ofEpochMilli(last)
                    .truncatedTo(ChronoUnit.SECONDS) + " (" + ageSeconds + "s ago)");
        }

        lines.add(
            String.format(
                Locale.ROOT,
                "Scan time: %.2f ms work, %.2f s wall",
                model.scanWorkMs,
                model.roundDurationMs / 1000.0D));
        lines.add(ingestLine(model.ingest, nowMillis));

        int totalContainers = model.loadedContainers + model.unloadedContainers;
        lines.add(
            "Containers: " + totalContainers
                + " total ("
                + model.loadedContainers
                + " loaded, "
                + model.unloadedContainers
                + " unloaded)");
        lines.add("Loaded claimed chunks: " + model.loadedContainers + " containers");
        lines.add("Retained unloaded claimed chunks: " + model.unloadedContainers + " containers");
        lines.add("Unclaimed dropped: " + model.droppedUnclaimed + " containers");

        long totalItems = 0;
        for (Long count : model.items.values()) {
            totalItems += count.longValue();
        }
        lines.add("Items: " + model.items.size() + " types, " + totalItems + " total");
        List<Map.Entry<String, Long>> sorted = new ArrayList<Map.Entry<String, Long>>(
            new TreeMap<String, Long>(model.items).entrySet());
        int shown = Math.min(MAX_ITEM_LINES, sorted.size());
        for (int i = 0; i < shown; i++) {
            Map.Entry<String, Long> entry = sorted.get(i);
            lines.add("  " + entry.getKey() + " x " + entry.getValue());
        }
        int hidden = sorted.size() - shown;
        if (hidden > 0) {
            lines.add("  ... and " + hidden + " more items");
        }
        return lines;
    }

    private static String ingestLine(IngestStatus status, long nowMillis) {
        switch (status.state) {
            case OFF:
                return "Ingest: off";
            case STARTING:
                return "Ingest: starting";
            case OK:
                long ageSeconds = Math.max(0L, (nowMillis - status.lastOkMillis) / 1000L);
                return "Ingest: ok (round " + status.round + ", " + ageSeconds + "s ago)";
            default:
                String detail = status.httpStatus > 0 ? "HTTP " + status.httpStatus : "no response";
                return "Ingest: unreachable (round " + status.round + ", " + detail + ")";
        }
    }
}
