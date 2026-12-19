package com.jacksonr.gtnhwebui.ingest;

import java.util.LinkedHashMap;
import java.util.Map;

import com.jacksonr.gtnhwebui.data.ItemMetadata;
import com.jacksonr.gtnhwebui.scan.ContainerContents;

public final class IngestSnapshot {

    public final Map<String, ContainerContents> containers;
    public final Map<String, ItemMetadata> itemMetadata;
    public final Map<String, String> removals;
    public final Map<String, Long> carried;
    public final boolean rebase;
    public final int playersOnline;
    public final long timeMillis;
    public final Map<String, String> unsupported;

    public IngestSnapshot(Map<String, ContainerContents> containers, Map<String, ItemMetadata> itemMetadata,
        Map<String, String> removals, Map<String, Long> carried, boolean rebase, int playersOnline, long timeMillis) {
        this(
            containers,
            itemMetadata,
            removals,
            carried,
            rebase,
            playersOnline,
            timeMillis,
            java.util.Collections.<String, String>emptyMap());
    }

    public IngestSnapshot(Map<String, ContainerContents> containers, Map<String, ItemMetadata> itemMetadata,
        Map<String, String> removals, Map<String, Long> carried, boolean rebase, int playersOnline, long timeMillis,
        Map<String, String> unsupported) {
        this.containers = new LinkedHashMap<String, ContainerContents>();
        for (ContainerContents record : containers.values()) {
            this.containers.put(record.id, record.copy(false));
        }
        this.itemMetadata = new LinkedHashMap<String, ItemMetadata>(itemMetadata);
        this.removals = new LinkedHashMap<String, String>(removals);
        this.carried = new LinkedHashMap<String, Long>(carried);
        this.rebase = rebase;
        this.playersOnline = playersOnline;
        this.timeMillis = timeMillis;
        this.unsupported = new LinkedHashMap<String, String>(unsupported);
    }
}
