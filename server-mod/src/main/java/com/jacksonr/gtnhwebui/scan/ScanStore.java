package com.jacksonr.gtnhwebui.scan;

import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

public final class ScanStore {

    private final Map<String, ContainerContents> containers = new LinkedHashMap<String, ContainerContents>();
    private final Map<String, Set<String>> containerIdsByChunk = new LinkedHashMap<String, Set<String>>();
    private final Set<String> ignored = new LinkedHashSet<String>();
    // shortcut: removals live for one server session, drained in Stage 4
    private final Map<String, String> removals = new LinkedHashMap<String, String>();
    private final Set<String> loadedChunks = new LinkedHashSet<String>();
    private int droppedUnclaimed;

    public void restore(Map<String, ContainerContents> saved, Set<String> ignoredIds) {
        containers.clear();
        containerIdsByChunk.clear();
        loadedChunks.clear();
        ignored.clear();
        removals.clear();
        ignored.addAll(ignoredIds);
        for (ContainerContents record : saved.values()) {
            if (ignored.contains(record.id)) {
                continue;
            }
            indexAdd(record.copy(false));
        }
    }

    public boolean ignore(String id) {
        if (!ignored.add(id)) {
            return false;
        }
        indexRemove(id);
        removals.put(id, "ignored");
        return true;
    }

    public boolean unignore(String id) {
        return ignored.remove(id);
    }

    public boolean isIgnored(String id) {
        return ignored.contains(id);
    }

    public Set<String> ignoredIds() {
        return new LinkedHashSet<String>(ignored);
    }

    public void completeRound(Map<String, ContainerContents> fresh, Set<String> claimedChunks,
        Set<String> scannedLoadedChunks) {
        completeRound(fresh, claimedChunks, scannedLoadedChunks, Collections.<String>emptySet());
    }

    public void completeRound(Map<String, ContainerContents> fresh, Set<String> claimedChunks,
        Set<String> scannedLoadedChunks, Set<String> unreadableIds) {
        Map<String, ContainerContents> next = new LinkedHashMap<String, ContainerContents>();
        for (ContainerContents record : fresh.values()) {
            if (ignored.contains(record.id)) {
                continue;
            }
            next.put(record.id, record.copy(false));
        }

        int dropped = 0;
        for (ContainerContents old : containers.values()) {
            Set<String> retainedChunks = new LinkedHashSet<String>();
            Map<String, String> retainedLocations = new LinkedHashMap<String, String>();
            boolean hadUnclaimed = false;
            boolean unreadable = unreadableIds.contains(old.id);
            for (String chunk : old.chunks) {
                if (!claimedChunks.contains(chunk)) {
                    hadUnclaimed = true;
                } else if (unreadable || !scannedLoadedChunks.contains(chunk)) {
                    retainedChunks.add(chunk);
                    retainedLocations.put(chunk, old.locationForChunk(chunk));
                }
            }
            if (!retainedChunks.isEmpty()) {
                ContainerContents existing = next.get(old.id);
                if (existing != null) {
                    for (String chunk : retainedChunks) {
                        existing.putChunk(chunk, retainedLocations.get(chunk));
                    }
                } else {
                    next.put(
                        old.id,
                        new ContainerContents(old.id, old.type, old.items, retainedChunks, retainedLocations, false));
                }
            } else if (hadUnclaimed && !next.containsKey(old.id)) {
                dropped++;
                removals.put(old.id, "unclaimed");
            } else if (!next.containsKey(old.id)) {
                removals.put(old.id, "broken");
            }
        }

        for (String id : next.keySet()) {
            removals.remove(id);
        }

        loadedChunks.clear();
        loadedChunks.addAll(scannedLoadedChunks);
        containers.clear();
        containerIdsByChunk.clear();
        for (ContainerContents record : next.values()) {
            indexAdd(record);
        }
        this.droppedUnclaimed = dropped;
    }

    public Set<String> reconcileChunkUnload(String chunkKey, Map<String, ContainerContents> fresh) {
        return reconcileChunkUnload(chunkKey, fresh, Collections.<String>emptySet());
    }

    public Set<String> reconcileChunkUnload(String chunkKey, Map<String, ContainerContents> fresh,
        Set<String> unreadableIds) {
        Set<String> changed = new LinkedHashSet<String>();
        loadedChunks.remove(chunkKey);

        Set<String> affectedIds = containerIdsByChunk.get(chunkKey);
        List<String> affected = affectedIds == null ? Collections.<String>emptyList()
            : new ArrayList<String>(affectedIds);
        for (String id : affected) {
            ContainerContents existing = containers.get(id);
            if (existing == null) {
                continue;
            }
            if (unreadableIds.contains(id)) {
                existing.loaded = computeLoaded(existing.chunks);
                continue;
            }
            ContainerContents freshRecord = fresh.get(id);
            if (freshRecord != null) {
                String freshLocation = freshRecord.locationForChunk(chunkKey);
                if (!existing.items.equals(freshRecord.items) || !existing.locationForChunk(chunkKey)
                    .equals(freshLocation)) {
                    Map<String, String> locations = new LinkedHashMap<String, String>(existing.locations);
                    locations.put(chunkKey, freshLocation);
                    indexReplace(
                        new ContainerContents(id, existing.type, freshRecord.items, existing.chunks, locations, false));
                    changed.add(id);
                } else {
                    existing.loaded = computeLoaded(existing.chunks);
                }
            } else {
                Set<String> remaining = new LinkedHashSet<String>(existing.chunks);
                Map<String, String> locations = new LinkedHashMap<String, String>(existing.locations);
                remaining.remove(chunkKey);
                locations.remove(chunkKey);
                if (remaining.isEmpty()) {
                    indexRemove(id);
                    removals.put(id, "broken");
                    changed.add(id);
                } else {
                    indexReplace(new ContainerContents(id, existing.type, existing.items, remaining, locations, false));
                    changed.add(id);
                }
            }
        }

        for (ContainerContents record : fresh.values()) {
            if (ignored.contains(record.id) || unreadableIds.contains(record.id)) {
                continue;
            }
            ContainerContents existing = containers.get(record.id);
            if (existing == null) {
                Set<String> chunks = new LinkedHashSet<String>();
                Map<String, String> locations = new LinkedHashMap<String, String>();
                chunks.add(chunkKey);
                locations.put(chunkKey, record.locationForChunk(chunkKey));
                indexAdd(new ContainerContents(record.id, record.type, record.items, chunks, locations, false));
                changed.add(record.id);
            } else if (!existing.chunks.contains(chunkKey)) {
                Set<String> chunks = new LinkedHashSet<String>(existing.chunks);
                Map<String, String> locations = new LinkedHashMap<String, String>(existing.locations);
                chunks.add(chunkKey);
                locations.put(chunkKey, record.locationForChunk(chunkKey));
                indexReplace(new ContainerContents(record.id, record.type, record.items, chunks, locations, false));
                changed.add(record.id);
            }
            if (containers.containsKey(record.id)) {
                removals.remove(record.id);
            }
        }
        return changed;
    }

    public Set<String> onChunkUnclaimed(String chunkKey) {
        Set<String> changed = new LinkedHashSet<String>();
        loadedChunks.remove(chunkKey);
        Set<String> affectedIds = containerIdsByChunk.get(chunkKey);
        if (affectedIds == null) {
            return changed;
        }
        List<String> affected = new ArrayList<String>(affectedIds);
        for (String id : affected) {
            ContainerContents existing = containers.get(id);
            if (existing == null) {
                continue;
            }
            Set<String> remaining = new LinkedHashSet<String>(existing.chunks);
            Map<String, String> locations = new LinkedHashMap<String, String>(existing.locations);
            remaining.remove(chunkKey);
            locations.remove(chunkKey);
            if (remaining.isEmpty()) {
                indexRemove(id);
                removals.put(id, "unclaimed");
            } else {
                indexReplace(new ContainerContents(id, existing.type, existing.items, remaining, locations, false));
            }
            changed.add(id);
        }
        return changed;
    }

    public int containerCount() {
        return containers.size();
    }

    public int loadedContainerCount() {
        int count = 0;
        for (ContainerContents record : containers.values()) {
            if (record.loaded) {
                count++;
            }
        }
        return count;
    }

    public int unloadedContainerCount() {
        return containerCount() - loadedContainerCount();
    }

    public int droppedUnclaimed() {
        return droppedUnclaimed;
    }

    public Map<String, String> pendingRemovals() {
        return new LinkedHashMap<String, String>(removals);
    }

    public ContainerContents container(String id) {
        ContainerContents record = containers.get(id);
        if (record == null) {
            return null;
        }
        return record.copy(record.loaded);
    }

    public Map<String, ContainerContents> snapshot() {
        Map<String, ContainerContents> copy = new LinkedHashMap<String, ContainerContents>();
        for (ContainerContents record : containers.values()) {
            copy.put(record.id, record.copy(false));
        }
        return copy;
    }

    public Map<String, Long> itemTotals() {
        Map<String, Long> totals = new TreeMap<String, Long>();
        for (ContainerContents record : containers.values()) {
            for (Map.Entry<String, Long> entry : record.items.entrySet()) {
                Long previous = totals.get(entry.getKey());
                long value = entry.getValue() == null ? 0
                    : entry.getValue()
                        .longValue();
                totals.put(entry.getKey(), previous == null ? value : previous.longValue() + value);
            }
        }
        return totals;
    }

    private void indexAdd(ContainerContents record) {
        record.loaded = computeLoaded(record.chunks);
        containers.put(record.id, record);
        for (String chunk : record.chunks) {
            Set<String> ids = containerIdsByChunk.get(chunk);
            if (ids == null) {
                ids = new LinkedHashSet<String>();
                containerIdsByChunk.put(chunk, ids);
            }
            ids.add(record.id);
        }
    }

    private void indexReplace(ContainerContents record) {
        indexRemove(record.id);
        indexAdd(record);
    }

    private void indexRemove(String id) {
        ContainerContents removed = containers.remove(id);
        if (removed == null) {
            return;
        }
        for (String chunk : removed.chunks) {
            Set<String> ids = containerIdsByChunk.get(chunk);
            if (ids == null) {
                continue;
            }
            ids.remove(id);
            if (ids.isEmpty()) {
                containerIdsByChunk.remove(chunk);
            }
        }
    }

    private boolean computeLoaded(Set<String> chunks) {
        for (String chunk : chunks) {
            if (loadedChunks.contains(chunk)) {
                return true;
            }
        }
        return false;
    }
}
