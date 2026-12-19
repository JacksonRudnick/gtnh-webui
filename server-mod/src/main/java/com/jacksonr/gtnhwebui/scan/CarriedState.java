package com.jacksonr.gtnhwebui.scan;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

public final class CarriedState {

    private final Map<String, Map<String, Long>> players = new LinkedHashMap<String, Map<String, Long>>();

    public void restore(Map<String, Map<String, Long>> saved) {
        players.clear();
        for (Map.Entry<String, Map<String, Long>> entry : saved.entrySet()) {
            players.put(entry.getKey(), new LinkedHashMap<String, Long>(entry.getValue()));
        }
    }

    public boolean observeMember(String uuid) {
        if (players.containsKey(uuid)) {
            return false;
        }
        players.put(uuid, new LinkedHashMap<String, Long>());
        return true;
    }

    public boolean keepMembers(Set<String> current) {
        boolean changed = false;
        for (String uuid : new ArrayList<String>(players.keySet())) {
            if (!current.contains(uuid)) {
                players.remove(uuid);
                changed = true;
            }
        }
        return changed;
    }

    public boolean putPlayer(String uuid, Map<String, Long> items) {
        Map<String, Long> copy = new LinkedHashMap<String, Long>(items);
        Map<String, Long> existing = players.get(uuid);
        if (existing != null && existing.equals(copy)) {
            return false;
        }
        players.put(uuid, copy);
        return true;
    }

    public boolean removePlayer(String uuid) {
        return players.remove(uuid) != null;
    }

    public Set<String> players() {
        return new LinkedHashSet<String>(players.keySet());
    }

    public Map<String, Long> totals() {
        Map<String, Long> totals = new TreeMap<String, Long>();
        for (Map<String, Long> items : players.values()) {
            for (Map.Entry<String, Long> entry : items.entrySet()) {
                long count = entry.getValue() == null ? 0L
                    : entry.getValue()
                        .longValue();
                Long previous = totals.get(entry.getKey());
                totals.put(entry.getKey(), previous == null ? count : previous.longValue() + count);
            }
        }
        return totals;
    }

    public Map<String, Map<String, Long>> snapshot() {
        Map<String, Map<String, Long>> copy = new LinkedHashMap<String, Map<String, Long>>();
        for (Map.Entry<String, Map<String, Long>> entry : players.entrySet()) {
            copy.put(entry.getKey(), new LinkedHashMap<String, Long>(entry.getValue()));
        }
        return copy;
    }
}
