package com.jacksonr.gtnhwebui.command;

import java.util.LinkedHashMap;
import java.util.Map;

import com.jacksonr.gtnhwebui.ingest.IngestStatus;

public final class StatusModel {

    public boolean disabled;
    public String disabledReason;

    public boolean scanning;
    public int chunksProcessed;
    public int chunksTotal;

    public Long lastRoundEpochMillis;
    public double scanWorkMs;
    public double roundDurationMs;

    public int loadedContainers;
    public int unloadedContainers;
    public int droppedUnclaimed;

    public IngestStatus ingest = IngestStatus.off();

    public Map<String, Long> items = new LinkedHashMap<String, Long>();
}
