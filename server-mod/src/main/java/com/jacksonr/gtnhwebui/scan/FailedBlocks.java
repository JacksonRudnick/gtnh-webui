package com.jacksonr.gtnhwebui.scan;

import java.util.HashMap;
import java.util.Map;

final class FailedBlocks {

    private final Map<String, String> signatures = new HashMap<String, String>();
    private final Map<String, String> containerIds = new HashMap<String, String>();

    boolean shouldSkip(String blockKey, String signature) {
        String failedSignature = signatures.get(blockKey);
        if (failedSignature == null) {
            return false;
        }
        if (failedSignature.equals(signature)) {
            return true;
        }
        signatures.remove(blockKey);
        containerIds.remove(blockKey);
        return false;
    }

    void recordFailure(String blockKey, String signature) {
        recordFailure(blockKey, signature, blockKey);
    }

    void recordFailure(String blockKey, String signature, String containerId) {
        signatures.put(blockKey, signature);
        containerIds.put(blockKey, containerId);
    }

    String failedContainerId(String blockKey) {
        String id = containerIds.get(blockKey);
        return id != null ? id : blockKey;
    }

    void clearAll() {
        signatures.clear();
        containerIds.clear();
    }
}
