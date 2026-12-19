package com.jacksonr.gtnhwebui.ingest;

import java.time.Instant;
import java.time.temporal.ChronoUnit;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Set;

import com.google.gson.Gson;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.JsonPrimitive;
import com.jacksonr.gtnhwebui.data.ItemMetadata;
import com.jacksonr.gtnhwebui.data.TeamMember;
import com.jacksonr.gtnhwebui.scan.ContainerContents;

public final class IngestProtocol {

    public enum Outcome {
        ACCEPTED,
        CONFLICT,
        FAILED
    }

    private final String sessionId;
    private int round;
    private boolean forceFull = true;
    private IngestSnapshot lastAccepted;

    public IngestProtocol(String sessionId) {
        this.sessionId = sessionId;
    }

    public void forceFull() {
        forceFull = true;
    }

    public void onResult(IngestPost post, Outcome outcome) {
        if (outcome == Outcome.ACCEPTED) {
            lastAccepted = post.snapshot;
            forceFull = false;
        } else {
            forceFull = true;
        }
    }

    public IngestPost nextPost(IngestSnapshot snapshot) {
        round++;
        boolean full = forceFull;
        JsonObject root = new JsonObject();
        root.addProperty("session", sessionId);
        root.addProperty("round", round);
        root.addProperty("full", full);
        root.addProperty(
            "time",
            Instant.ofEpochMilli(snapshot.timeMillis)
                .truncatedTo(ChronoUnit.SECONDS)
                .toString());
        root.addProperty("players_online", snapshot.playersOnline);
        Map<String, ContainerContents> containersToSend = full ? snapshot.containers : changedContainers(snapshot);
        root.add("containers", containersJson(containersToSend));
        root.add("removed", full ? new JsonArray() : removedJson(snapshot));
        root.add("carried", carriedJson(snapshot));
        root.addProperty("rebase", snapshot.rebase);
        root.add("new_items", newItemsJson(snapshot, newItemKeys(snapshot, full)));
        root.add("unsupported", unsupportedJson(snapshot));
        root.add("players", playersJson(snapshot));
        root.add("status_updates", statusUpdatesJson(snapshot));
        root.addProperty("complete", true);
        String json = new Gson().toJson(root);
        return new IngestPost(round, full, json, snapshot);
    }

    private static JsonArray containersJson(Map<String, ContainerContents> containers) {
        JsonArray array = new JsonArray();
        for (ContainerContents record : containers.values()) {
            JsonObject container = new JsonObject();
            container.addProperty("id", record.id);
            container.addProperty("type", record.type);
            container.addProperty("location", record.location());
            JsonArray items = new JsonArray();
            for (Map.Entry<String, Long> entry : record.items.entrySet()) {
                JsonObject item = new JsonObject();
                item.addProperty("key", entry.getKey());
                item.addProperty(
                    "count",
                    entry.getValue() == null ? 0L
                        : entry.getValue()
                            .longValue());
                items.add(item);
            }
            container.add("items", items);
            array.add(container);
        }
        return array;
    }

    private Map<String, ContainerContents> changedContainers(IngestSnapshot snapshot) {
        Map<String, ContainerContents> changed = new LinkedHashMap<String, ContainerContents>();
        for (ContainerContents record : snapshot.containers.values()) {
            ContainerContents previous = lastAccepted.containers.get(record.id);
            if (previous == null || !previous.type.equals(record.type)
                || !previous.items.equals(record.items)
                || !previous.location()
                    .equals(record.location())) {
                changed.put(record.id, record);
            }
        }
        return changed;
    }

    private static JsonArray playersJson(IngestSnapshot snapshot) {
        JsonArray array = new JsonArray();
        for (TeamMember player : snapshot.players) {
            JsonObject entry = new JsonObject();
            entry.addProperty("uuid", player.uuid);
            entry.addProperty("name", player.name);
            entry.addProperty("online", player.online);
            array.add(entry);
        }
        return array;
    }

    private JsonArray statusUpdatesJson(IngestSnapshot snapshot) {
        JsonArray array = new JsonArray();
        for (Map.Entry<String, String> entry : snapshot.statusUpdates.entrySet()) {
            Long revision = snapshot.statusRevisions.get(entry.getKey());
            Long previousRevision = lastAccepted == null ? null : lastAccepted.statusRevisions.get(entry.getKey());
            if (lastAccepted != null && revision != null && revision.equals(previousRevision)) {
                continue;
            }
            JsonObject update = new JsonObject();
            update.addProperty("uuid", entry.getKey());
            update.addProperty("status", entry.getValue());
            array.add(update);
        }
        return array;
    }

    private static JsonArray unsupportedJson(IngestSnapshot snapshot) {
        JsonArray array = new JsonArray();
        for (Map.Entry<String, String> entry : snapshot.unsupported.entrySet()) {
            JsonObject unsupported = new JsonObject();
            unsupported.addProperty("id", entry.getKey());
            unsupported.addProperty("class", entry.getValue());
            array.add(unsupported);
        }
        return array;
    }

    private static JsonArray carriedJson(IngestSnapshot snapshot) {
        JsonArray array = new JsonArray();
        for (Map.Entry<String, Long> entry : snapshot.carried.entrySet()) {
            JsonObject item = new JsonObject();
            item.addProperty("key", entry.getKey());
            item.addProperty(
                "count",
                entry.getValue() == null ? 0L
                    : entry.getValue()
                        .longValue());
            array.add(item);
        }
        return array;
    }

    private JsonArray removedJson(IngestSnapshot snapshot) {
        JsonArray array = new JsonArray();
        for (String id : lastAccepted.containers.keySet()) {
            if (snapshot.containers.containsKey(id)) {
                continue;
            }
            JsonObject removed = new JsonObject();
            removed.addProperty("id", id);
            String reason = snapshot.removals.get(id);
            removed.addProperty("reason", reason == null ? "broken" : reason);
            array.add(removed);
        }
        return array;
    }

    private Set<String> newItemKeys(IngestSnapshot snapshot, boolean full) {
        Set<String> acceptedKeys = new LinkedHashSet<String>();
        if (!full) {
            for (ContainerContents record : lastAccepted.containers.values()) {
                acceptedKeys.addAll(record.items.keySet());
            }
            acceptedKeys.addAll(lastAccepted.carried.keySet());
        }
        Set<String> keys = new LinkedHashSet<String>();
        for (ContainerContents record : snapshot.containers.values()) {
            for (String key : record.items.keySet()) {
                if (!acceptedKeys.contains(key)) {
                    keys.add(key);
                }
            }
        }
        for (String key : snapshot.carried.keySet()) {
            if (!acceptedKeys.contains(key)) {
                keys.add(key);
            }
        }
        return keys;
    }

    private static JsonArray newItemsJson(IngestSnapshot snapshot, Set<String> keys) {
        JsonArray array = new JsonArray();
        for (String key : keys) {
            ItemMetadata metadata = snapshot.itemMetadata.get(key);
            if (metadata == null) {
                metadata = new ItemMetadata(key, key, Collections.<String>emptyList());
            }
            JsonObject info = new JsonObject();
            info.addProperty("key", metadata.key);
            info.addProperty("name", metadata.name.isEmpty() ? metadata.key : metadata.name);
            JsonArray ore = new JsonArray();
            for (String entry : metadata.ore) {
                ore.add(new JsonPrimitive(entry));
            }
            info.add("ore", ore);
            array.add(info);
        }
        return array;
    }
}
