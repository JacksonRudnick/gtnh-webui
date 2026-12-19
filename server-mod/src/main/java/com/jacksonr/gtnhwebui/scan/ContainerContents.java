package com.jacksonr.gtnhwebui.scan;

import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Set;

public final class ContainerContents {

    public final String id;
    public final String type;
    public final Map<String, Long> items;
    public final Set<String> chunks;
    public boolean loaded;

    public ContainerContents(String id, String type, Map<String, Long> items, String chunkKey) {
        this(id, type, items, singletonChunk(chunkKey), true);
    }

    public ContainerContents(String id, String type, Map<String, Long> items, Set<String> chunks, boolean loaded) {
        this.id = id;
        this.type = type == null ? "" : type;
        this.items = new LinkedHashMap<String, Long>(items);
        this.chunks = new LinkedHashSet<String>(chunks);
        this.loaded = loaded;
    }

    public ContainerContents(String id, Map<String, Long> items, String chunkKey) {
        this(id, "", items, chunkKey);
    }

    public ContainerContents(String id, Map<String, Long> items, Set<String> chunks, boolean loaded) {
        this(id, "", items, chunks, loaded);
    }

    private static Set<String> singletonChunk(String chunkKey) {
        Set<String> chunks = new LinkedHashSet<String>();
        chunks.add(chunkKey);
        return chunks;
    }
}
