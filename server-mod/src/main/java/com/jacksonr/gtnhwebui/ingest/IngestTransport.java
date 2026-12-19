package com.jacksonr.gtnhwebui.ingest;

public interface IngestTransport {

    int post(String json) throws Exception;
}
