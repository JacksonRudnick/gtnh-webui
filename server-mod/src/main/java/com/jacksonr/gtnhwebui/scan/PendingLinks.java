package com.jacksonr.gtnhwebui.scan;

import java.util.Collections;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

final class PendingLinks {

    private final Set<String> inFlight = Collections.newSetFromMap(new ConcurrentHashMap<String, Boolean>());

    boolean tryStart(String uuid) {
        return inFlight.add(uuid);
    }

    void finish(String uuid) {
        inFlight.remove(uuid);
    }

    void clear() {
        inFlight.clear();
    }
}
