package com.jacksonr.gtnhwebui.scan;

import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Set;

final class RoundState {

    private final Map<String, ContainerContents> fresh = new LinkedHashMap<String, ContainerContents>();
    private final Set<String> scannedLoadedChunks = new LinkedHashSet<String>();
    private final Set<String> unreadableIds = new LinkedHashSet<String>();

    void addChunk(String chunkKey, Map<String, ContainerContents> records, Set<String> unreadable) {
        scannedLoadedChunks.add(chunkKey);
        unreadableIds.addAll(unreadable);
        for (ContainerContents record : records.values()) {
            ContainerContents existing = fresh.get(record.id);
            if (existing == null) {
                fresh.put(record.id, record.copy(true));
            } else {
                for (String chunk : record.chunks) {
                    existing.chunks.add(chunk);
                    existing.locations.put(chunk, record.locationForChunk(chunk));
                }
            }
        }
    }

    void dropChunk(String chunkKey, Map<String, ContainerContents> finalRecords) {
        scannedLoadedChunks.remove(chunkKey);
        Iterator<Map.Entry<String, ContainerContents>> iterator = fresh.entrySet()
            .iterator();
        while (iterator.hasNext()) {
            Map.Entry<String, ContainerContents> entry = iterator.next();
            ContainerContents record = entry.getValue();
            if (!record.chunks.contains(chunkKey)) {
                continue;
            }
            record.removeChunk(chunkKey);
            ContainerContents latest = finalRecords.get(record.id);
            if (record.chunks.isEmpty()) {
                iterator.remove();
            } else if (latest != null) {
                entry.setValue(
                    new ContainerContents(record.id, record.type, latest.items, record.chunks, record.locations, true));
            }
        }
    }

    void finishInto(ScanStore store, Set<String> claimedChunks) {
        store.completeRound(fresh, claimedChunks, scannedLoadedChunks, unreadableIds);
    }

    void clear() {
        fresh.clear();
        scannedLoadedChunks.clear();
        unreadableIds.clear();
    }

}
