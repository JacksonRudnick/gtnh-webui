package com.jacksonr.gtnhwebui.scan;

final class UnsupportedStorage {

    private UnsupportedStorage() {}

    static boolean shouldReport(boolean isInventory, boolean hasReader) {
        return isInventory && !hasReader;
    }
}
