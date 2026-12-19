package com.jacksonr.gtnhwebui.ingest;

public final class IngestPost {

    public final int round;
    public final boolean full;
    public final String json;
    final IngestSnapshot snapshot;

    IngestPost(int round, boolean full, String json, IngestSnapshot snapshot) {
        this.round = round;
        this.full = full;
        this.json = json;
        this.snapshot = snapshot;
    }
}
