package com.jacksonr.gtnhwebui.scan;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;

final class UnsupportedReports {

    private final Map<String, Map<String, String>> byChunk = new LinkedHashMap<String, Map<String, String>>();

    void recordChunk(String chunkKey, Map<String, String> unsupported) {
        byChunk.put(chunkKey, new LinkedHashMap<String, String>(unsupported));
    }

    void removeChunk(String chunkKey) {
        byChunk.remove(chunkKey);
    }

    Map<String, String> snapshot(Set<String> claimedChunks) {
        Map<String, String> out = new LinkedHashMap<String, String>();
        for (Map.Entry<String, Map<String, String>> entry : byChunk.entrySet()) {
            if (claimedChunks.contains(entry.getKey())) {
                out.putAll(entry.getValue());
            }
        }
        return out;
    }

    void clear() {
        byChunk.clear();
    }
}
