package com.jacksonr.gtnhwebui.reader;

final class EnderSharedId {

    private EnderSharedId() {}

    static String of(String owner, int freq) {
        String safeOwner = owner == null ? "" : owner.trim();
        if (safeOwner.isEmpty()) {
            safeOwner = "global";
        }
        return "enderstorage:" + safeOwner + ":" + freq;
    }
}
