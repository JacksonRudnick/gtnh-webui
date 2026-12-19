package com.jacksonr.gtnhwebui.ingest;

public final class IngestUrls {

    private IngestUrls() {}

    public static String sibling(String ingestUrl, String endpoint) {
        String url = ingestUrl == null ? "" : ingestUrl.trim();
        if (url.isEmpty()) {
            return "";
        }
        int scheme = url.indexOf("://");
        int slash = url.lastIndexOf('/');
        if (slash < 0 || (scheme >= 0 && slash <= scheme + 2)) {
            return (url.endsWith("/") ? url : url + "/") + endpoint;
        }
        return url.substring(0, slash + 1) + endpoint;
    }
}
