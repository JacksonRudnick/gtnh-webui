package com.jacksonr.gtnhwebui.scan;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Set;

public final class ContainerContents {

    public final String id;
    public final String type;
    public final Map<String, Long> items;
    public final Set<String> chunks;
    public final Map<String, String> locations;
    public boolean loaded;

    public ContainerContents(String id, String type, Map<String, Long> items, String chunkKey) {
        this(id, type, items, singletonChunk(chunkKey), Collections.<String, String>emptyMap(), true);
    }

    public ContainerContents(String id, String type, Map<String, Long> items, Set<String> chunks, boolean loaded) {
        this(id, type, items, chunks, Collections.<String, String>emptyMap(), loaded);
    }

    public ContainerContents(String id, String type, Map<String, Long> items, Map<String, String> locations,
        boolean loaded) {
        this(id, type, items, new LinkedHashSet<String>(locations.keySet()), locations, loaded);
    }

    public ContainerContents(String id, String type, Map<String, Long> items, Set<String> chunks,
        Map<String, String> locations, boolean loaded) {
        this.id = id;
        this.type = type == null ? "" : type;
        this.items = new LinkedHashMap<String, Long>(items);
        this.chunks = new LinkedHashSet<String>(chunks);
        this.locations = new LinkedHashMap<String, String>();
        if (locations != null) {
            for (String chunk : this.chunks) {
                String location = locations.get(chunk);
                if (location != null && !location.isEmpty()) {
                    this.locations.put(chunk, location);
                }
            }
        }
        this.loaded = loaded;
    }

    public ContainerContents(String id, Map<String, Long> items, String chunkKey) {
        this(id, "", items, chunkKey);
    }

    public ContainerContents(String id, Map<String, Long> items, Set<String> chunks, boolean loaded) {
        this(id, "", items, chunks, loaded);
    }

    public ContainerContents copy(boolean loaded) {
        return new ContainerContents(id, type, items, chunks, locations, loaded);
    }

    public String locationForChunk(String chunkKey) {
        String location = locations.get(chunkKey);
        return location != null ? location : id;
    }

    public String location() {
        String best = null;
        for (String chunk : chunks) {
            String candidate = locationForChunk(chunk);
            if (best == null || candidate.compareTo(best) < 0) {
                best = candidate;
            }
        }
        return best != null ? best : id;
    }

    public void putChunk(String chunkKey, String location) {
        chunks.add(chunkKey);
        if (location != null && !location.isEmpty()) {
            locations.put(chunkKey, location);
        }
    }

    public void removeChunk(String chunkKey) {
        chunks.remove(chunkKey);
        locations.remove(chunkKey);
    }

    private static Set<String> singletonChunk(String chunkKey) {
        Set<String> chunks = new LinkedHashSet<String>();
        chunks.add(chunkKey);
        return chunks;
    }
}
