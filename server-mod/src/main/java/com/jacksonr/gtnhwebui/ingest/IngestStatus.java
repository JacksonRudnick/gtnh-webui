package com.jacksonr.gtnhwebui.ingest;

public final class IngestStatus {

    public enum State {
        OFF,
        STARTING,
        OK,
        UNREACHABLE
    }

    public final State state;
    public final int round;
    public final int httpStatus;
    public final long lastOkMillis;

    private IngestStatus(State state, int round, int httpStatus, long lastOkMillis) {
        this.state = state;
        this.round = round;
        this.httpStatus = httpStatus;
        this.lastOkMillis = lastOkMillis;
    }

    public static IngestStatus off() {
        return new IngestStatus(State.OFF, 0, 0, 0L);
    }

    public static IngestStatus starting() {
        return new IngestStatus(State.STARTING, 0, 0, 0L);
    }

    public static IngestStatus ok(int round, long millis) {
        return new IngestStatus(State.OK, round, 200, millis);
    }

    public static IngestStatus unreachable(int round, int httpStatus, long lastOkMillis) {
        return new IngestStatus(State.UNREACHABLE, round, httpStatus, lastOkMillis);
    }
}
