package com.jacksonr.gtnhwebui.ingest;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.time.Instant;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

import org.junit.Test;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.jacksonr.gtnhwebui.data.ItemMetadata;
import com.jacksonr.gtnhwebui.data.TeamMember;
import com.jacksonr.gtnhwebui.scan.ContainerContents;

public class IngestProtocolTest {

    private static Map<String, Long> items(String key, long count) {
        Map<String, Long> map = new LinkedHashMap<String, Long>();
        map.put(key, count);
        return map;
    }

    private static ContainerContents container(String id, String type, String key, long count) {
        return new ContainerContents(id, type, items(key, count), "chunkA");
    }

    private static Map<String, ContainerContents> containers(ContainerContents... records) {
        Map<String, ContainerContents> map = new LinkedHashMap<String, ContainerContents>();
        for (ContainerContents record : records) {
            map.put(record.id, record);
        }
        return map;
    }

    private static ItemMetadata meta(String key, String name, String... ore) {
        return new ItemMetadata(key, name, Arrays.asList(ore));
    }

    private static Map<String, ItemMetadata> metadata(ItemMetadata... entries) {
        Map<String, ItemMetadata> map = new LinkedHashMap<String, ItemMetadata>();
        for (ItemMetadata entry : entries) {
            map.put(entry.key, entry);
        }
        return map;
    }

    private static IngestSnapshot snapshot(Map<String, ContainerContents> containers,
        Map<String, ItemMetadata> metadata, Map<String, String> removals, int playersOnline, String timeIso) {
        return snapshot(
            containers,
            metadata,
            removals,
            Collections.<String, Long>emptyMap(),
            false,
            playersOnline,
            timeIso);
    }

    private static IngestSnapshot snapshot(Map<String, ContainerContents> containers,
        Map<String, ItemMetadata> metadata, Map<String, String> removals, Map<String, Long> carried, boolean rebase,
        int playersOnline, String timeIso) {
        return new IngestSnapshot(
            containers,
            metadata,
            removals,
            carried,
            rebase,
            playersOnline,
            Instant.parse(timeIso)
                .toEpochMilli());
    }

    private static JsonObject parse(IngestPost post) {
        return new JsonParser().parse(post.json)
            .getAsJsonObject();
    }

    @Test
    public void unchangedRoundAfterAcceptedFullIsEmptyHeartbeat() {
        IngestProtocol protocol = new IngestProtocol("b7c1");
        Map<String, ContainerContents> containers = containers(
            container("0:118:64:-233", "jabba_barrel", "minecraft:iron_ingot:0", 1472));
        Map<String, ItemMetadata> metadata = metadata(meta("minecraft:iron_ingot:0", "Iron Ingot", "ingotIron"));
        IngestPost first = protocol.nextPost(
            snapshot(containers, metadata, Collections.<String, String>emptyMap(), 3, "2026-12-27T02:14:00Z"));
        protocol.onResult(first, IngestProtocol.Outcome.ACCEPTED);

        IngestPost second = protocol.nextPost(
            snapshot(containers, metadata, Collections.<String, String>emptyMap(), 2, "2026-12-27T02:15:00Z"));

        assertEquals(2, second.round);
        assertFalse(second.full);
        JsonObject json = parse(second);
        assertEquals(
            2,
            json.get("round")
                .getAsInt());
        assertFalse(
            json.get("full")
                .getAsBoolean());
        assertEquals(
            0,
            json.get("containers")
                .getAsJsonArray()
                .size());
        assertEquals(
            0,
            json.get("removed")
                .getAsJsonArray()
                .size());
        assertEquals(
            0,
            json.get("new_items")
                .getAsJsonArray()
                .size());
        assertEquals(
            2,
            json.get("players_online")
                .getAsInt());
        assertEquals(
            "2026-12-27T02:15:00Z",
            json.get("time")
                .getAsString());
        assertTrue(
            json.get("complete")
                .getAsBoolean());
    }

    @Test
    public void deltaSendsChangedAndNewContainersRemovedReasonsAndNewItemMetadata() {
        IngestProtocol protocol = new IngestProtocol("b7c1");
        Map<String, ItemMetadata> metadata = metadata(
            meta("minecraft:iron_ingot:0", "Iron Ingot", "ingotIron"),
            meta("minecraft:gold_ingot:0", "Gold Ingot", "ingotGold"),
            meta("minecraft:diamond:0", "Diamond", "gemDiamond"));
        Map<String, ContainerContents> firstContainers = containers(
            container("0:1:64:2", "vanilla_chest", "minecraft:iron_ingot:0", 1472),
            container("0:2:64:2", "vanilla_chest", "minecraft:gold_ingot:0", 10),
            container("0:3:64:2", "vanilla_chest", "minecraft:diamond:0", 32));
        IngestPost first = protocol.nextPost(
            snapshot(firstContainers, metadata, Collections.<String, String>emptyMap(), 3, "2026-12-27T02:14:00Z"));
        protocol.onResult(first, IngestProtocol.Outcome.ACCEPTED);

        Map<String, ItemMetadata> nextMetadata = metadata(
            meta("minecraft:iron_ingot:0", "Iron Ingot", "ingotIron"),
            meta("minecraft:gold_ingot:0", "Gold Ingot", "ingotGold"),
            meta("minecraft:copper_ingot:0", "Copper Ingot", "ingotCopper"));
        Map<String, String> removals = new LinkedHashMap<String, String>();
        removals.put("0:3:64:2", "broken");
        Map<String, ContainerContents> nextContainers = containers(
            container("0:1:64:2", "vanilla_chest", "minecraft:iron_ingot:0", 1400),
            container("0:2:64:2", "vanilla_chest", "minecraft:gold_ingot:0", 10),
            container("0:4:64:2", "vanilla_chest", "minecraft:copper_ingot:0", 5));
        IngestPost second = protocol
            .nextPost(snapshot(nextContainers, nextMetadata, removals, 3, "2026-12-27T02:15:00Z"));

        assertEquals(2, second.round);
        assertFalse(second.full);
        JsonObject json = parse(second);
        JsonArray sent = json.get("containers")
            .getAsJsonArray();
        assertEquals(2, sent.size());
        JsonObject changed = sent.get(0)
            .getAsJsonObject();
        assertEquals(
            "0:1:64:2",
            changed.get("id")
                .getAsString());
        assertEquals(
            1400,
            changed.get("items")
                .getAsJsonArray()
                .get(0)
                .getAsJsonObject()
                .get("count")
                .getAsLong());
        assertEquals(
            "0:4:64:2",
            sent.get(1)
                .getAsJsonObject()
                .get("id")
                .getAsString());

        JsonArray removed = json.get("removed")
            .getAsJsonArray();
        assertEquals(1, removed.size());
        assertEquals(
            "0:3:64:2",
            removed.get(0)
                .getAsJsonObject()
                .get("id")
                .getAsString());
        assertEquals(
            "broken",
            removed.get(0)
                .getAsJsonObject()
                .get("reason")
                .getAsString());

        JsonArray newItems = json.get("new_items")
            .getAsJsonArray();
        assertEquals(1, newItems.size());
        assertEquals(
            "minecraft:copper_ingot:0",
            newItems.get(0)
                .getAsJsonObject()
                .get("key")
                .getAsString());
    }

    @Test
    public void failedPostAndConflictBothForceFullRoundNext() {
        IngestProtocol protocol = new IngestProtocol("b7c1");
        Map<String, ItemMetadata> metadata = metadata(meta("minecraft:iron_ingot:0", "Iron Ingot", "ingotIron"));
        Map<String, ContainerContents> first = containers(
            container("0:1:64:2", "vanilla_chest", "minecraft:iron_ingot:0", 100));
        IngestPost initial = protocol
            .nextPost(snapshot(first, metadata, Collections.<String, String>emptyMap(), 1, "2026-12-27T02:14:00Z"));
        protocol.onResult(initial, IngestProtocol.Outcome.ACCEPTED);

        Map<String, ContainerContents> second = containers(
            container("0:1:64:2", "vanilla_chest", "minecraft:iron_ingot:0", 90));
        IngestPost delta = protocol
            .nextPost(snapshot(second, metadata, Collections.<String, String>emptyMap(), 1, "2026-12-27T02:15:00Z"));
        assertFalse(delta.full);
        protocol.onResult(delta, IngestProtocol.Outcome.FAILED);

        IngestPost afterFailure = protocol
            .nextPost(snapshot(second, metadata, Collections.<String, String>emptyMap(), 1, "2026-12-27T02:16:00Z"));
        assertTrue(afterFailure.full);
        assertEquals(3, afterFailure.round);
        JsonObject failureJson = parse(afterFailure);
        assertEquals(
            1,
            failureJson.get("containers")
                .getAsJsonArray()
                .size());
        assertEquals(
            1,
            failureJson.get("new_items")
                .getAsJsonArray()
                .size());
        assertEquals(
            0,
            failureJson.get("removed")
                .getAsJsonArray()
                .size());
        protocol.onResult(afterFailure, IngestProtocol.Outcome.ACCEPTED);

        Map<String, ContainerContents> third = containers(
            container("0:1:64:2", "vanilla_chest", "minecraft:iron_ingot:0", 80));
        IngestPost secondDelta = protocol
            .nextPost(snapshot(third, metadata, Collections.<String, String>emptyMap(), 1, "2026-12-27T02:17:00Z"));
        assertFalse(secondDelta.full);
        protocol.onResult(secondDelta, IngestProtocol.Outcome.CONFLICT);

        IngestPost afterConflict = protocol
            .nextPost(snapshot(third, metadata, Collections.<String, String>emptyMap(), 1, "2026-12-27T02:18:00Z"));
        assertTrue(afterConflict.full);
        assertEquals(5, afterConflict.round);
        JsonObject conflictJson = parse(afterConflict);
        assertEquals(
            1,
            conflictJson.get("containers")
                .getAsJsonArray()
                .size());
        assertEquals(
            1,
            conflictJson.get("new_items")
                .getAsJsonArray()
                .size());
    }

    @Test
    public void firstPostOfSessionIsFullRoundWithSpecPayload() {
        IngestProtocol protocol = new IngestProtocol("b7c1");
        IngestSnapshot snapshot = snapshot(
            containers(container("0:118:64:-233", "jabba_barrel", "minecraft:iron_ingot:0", 1472)),
            metadata(meta("minecraft:iron_ingot:0", "Iron Ingot", "ingotIron")),
            Collections.<String, String>emptyMap(),
            3,
            "2026-12-27T02:14:00Z");

        IngestPost post = protocol.nextPost(snapshot);

        assertEquals(1, post.round);
        assertTrue(post.full);
        JsonObject json = parse(post);
        assertEquals(
            "b7c1",
            json.get("session")
                .getAsString());
        assertEquals(
            1,
            json.get("round")
                .getAsInt());
        assertTrue(
            json.get("full")
                .getAsBoolean());
        assertEquals(
            "2026-12-27T02:14:00Z",
            json.get("time")
                .getAsString());
        assertEquals(
            3,
            json.get("players_online")
                .getAsInt());
        assertTrue(
            json.get("removed")
                .getAsJsonArray()
                .size() == 0);
        assertTrue(
            json.get("carried")
                .getAsJsonArray()
                .size() == 0);
        assertFalse(
            json.get("rebase")
                .getAsBoolean());
        assertTrue(
            json.get("complete")
                .getAsBoolean());

        JsonArray array = json.get("containers")
            .getAsJsonArray();
        assertEquals(1, array.size());
        JsonObject chest = array.get(0)
            .getAsJsonObject();
        assertEquals(
            "0:118:64:-233",
            chest.get("id")
                .getAsString());
        assertEquals(
            "jabba_barrel",
            chest.get("type")
                .getAsString());
        JsonObject item = chest.get("items")
            .getAsJsonArray()
            .get(0)
            .getAsJsonObject();
        assertEquals(
            "minecraft:iron_ingot:0",
            item.get("key")
                .getAsString());
        assertEquals(
            1472,
            item.get("count")
                .getAsLong());

        JsonArray newItems = json.get("new_items")
            .getAsJsonArray();
        assertEquals(1, newItems.size());
        JsonObject info = newItems.get(0)
            .getAsJsonObject();
        assertEquals(
            "minecraft:iron_ingot:0",
            info.get("key")
                .getAsString());
        assertEquals(
            "Iron Ingot",
            info.get("name")
                .getAsString());
        JsonArray ore = info.get("ore")
            .getAsJsonArray();
        assertEquals(1, ore.size());
        assertEquals(
            "ingotIron",
            ore.get(0)
                .getAsString());
    }

    @Test
    public void carriedTotalsRebaseAndCarriedOnlyItemsAreSent() {
        IngestProtocol protocol = new IngestProtocol("b7c1");
        Map<String, ItemMetadata> metadata = metadata(meta("minecraft:iron_ingot:0", "Iron Ingot", "ingotIron"));
        Map<String, ContainerContents> containers = containers(
            container("0:1:64:2", "vanilla_chest", "minecraft:iron_ingot:0", 1472));
        IngestPost first = protocol.nextPost(
            snapshot(containers, metadata, Collections.<String, String>emptyMap(), 1, "2026-12-27T02:14:00Z"));
        protocol.onResult(first, IngestProtocol.Outcome.ACCEPTED);

        Map<String, ItemMetadata> nextMetadata = metadata(
            meta("minecraft:iron_ingot:0", "Iron Ingot", "ingotIron"),
            meta("minecraft:diamond:0", "Diamond", "gemDiamond"));
        Map<String, Long> carried = new LinkedHashMap<String, Long>();
        carried.put("minecraft:iron_ingot:0", 64L);
        carried.put("minecraft:diamond:0", 2L);
        IngestPost second = protocol.nextPost(
            snapshot(
                containers,
                nextMetadata,
                Collections.<String, String>emptyMap(),
                carried,
                true,
                2,
                "2026-12-27T02:15:00Z"));

        assertFalse(second.full);
        JsonObject json = parse(second);
        assertTrue(
            json.get("rebase")
                .getAsBoolean());
        JsonArray carriedJson = json.get("carried")
            .getAsJsonArray();
        assertEquals(2, carriedJson.size());
        assertEquals(
            "minecraft:iron_ingot:0",
            carriedJson.get(0)
                .getAsJsonObject()
                .get("key")
                .getAsString());
        assertEquals(
            64,
            carriedJson.get(0)
                .getAsJsonObject()
                .get("count")
                .getAsLong());
        JsonArray newItems = json.get("new_items")
            .getAsJsonArray();
        assertEquals(1, newItems.size());
        assertEquals(
            "minecraft:diamond:0",
            newItems.get(0)
                .getAsJsonObject()
                .get("key")
                .getAsString());
        assertEquals(
            "Diamond",
            newItems.get(0)
                .getAsJsonObject()
                .get("name")
                .getAsString());

        protocol.onResult(second, IngestProtocol.Outcome.ACCEPTED);
        IngestPost third = protocol.nextPost(
            snapshot(
                containers,
                nextMetadata,
                Collections.<String, String>emptyMap(),
                carried,
                false,
                2,
                "2026-12-27T02:16:00Z"));
        assertEquals(
            0,
            parse(third).get("new_items")
                .getAsJsonArray()
                .size());
        assertFalse(
            parse(third).get("rebase")
                .getAsBoolean());
    }

    @Test
    public void fullRoundIncludesCarriedItemsAndMetadata() {
        IngestProtocol protocol = new IngestProtocol("b7c1");
        Map<String, ItemMetadata> metadata = metadata(meta("minecraft:diamond:0", "Diamond", "gemDiamond"));
        Map<String, Long> carried = new LinkedHashMap<String, Long>();
        carried.put("minecraft:diamond:0", 5L);
        IngestPost post = protocol.nextPost(
            snapshot(
                Collections.<String, ContainerContents>emptyMap(),
                metadata,
                Collections.<String, String>emptyMap(),
                carried,
                false,
                1,
                "2026-12-27T02:14:00Z"));

        assertTrue(post.full);
        JsonObject json = parse(post);
        assertEquals(
            1,
            json.get("carried")
                .getAsJsonArray()
                .size());
        JsonArray newItems = json.get("new_items")
            .getAsJsonArray();
        assertEquals(1, newItems.size());
        assertEquals(
            "minecraft:diamond:0",
            newItems.get(0)
                .getAsJsonObject()
                .get("key")
                .getAsString());
    }

    @Test
    public void unsupportedListIsIncludedOnEveryRound() {
        IngestProtocol protocol = new IngestProtocol("b7c1");
        Map<String, String> unsupported = new LinkedHashMap<String, String>();
        unsupported.put("0:1:64:2", "example.UnsupportedBarrel");
        IngestSnapshot snapshot = new IngestSnapshot(
            Collections.<String, ContainerContents>emptyMap(),
            Collections.<String, ItemMetadata>emptyMap(),
            Collections.<String, String>emptyMap(),
            Collections.<String, Long>emptyMap(),
            false,
            1,
            Instant.parse("2026-12-27T02:14:00Z")
                .toEpochMilli(),
            unsupported);

        IngestPost first = protocol.nextPost(snapshot);
        protocol.onResult(first, IngestProtocol.Outcome.ACCEPTED);
        IngestPost second = protocol.nextPost(snapshot);

        JsonArray firstUnsupported = parse(first).get("unsupported")
            .getAsJsonArray();
        assertEquals(1, firstUnsupported.size());
        assertEquals(
            "0:1:64:2",
            firstUnsupported.get(0)
                .getAsJsonObject()
                .get("id")
                .getAsString());
        assertEquals(
            "example.UnsupportedBarrel",
            firstUnsupported.get(0)
                .getAsJsonObject()
                .get("class")
                .getAsString());
        assertFalse(second.full);
        assertEquals(
            1,
            parse(second).get("unsupported")
                .getAsJsonArray()
                .size());
    }

    @Test
    public void playersRideAlongAndOnlyChangedStatusUpdatesAreSent() {
        IngestProtocol protocol = new IngestProtocol("b7c1");
        java.util.List<TeamMember> players = Arrays
            .asList(new TeamMember("u1", "Alice", true), new TeamMember("u2", "Bob", false));
        Map<String, String> statuses = new LinkedHashMap<String, String>();
        statuses.put("u1", "mining titanium");
        Map<String, Long> revisions = new LinkedHashMap<String, Long>();
        revisions.put("u1", 1L);
        IngestSnapshot first = snapshot(players, statuses, revisions, "2026-12-27T02:14:00Z");
        IngestPost firstPost = protocol.nextPost(first);
        protocol.onResult(firstPost, IngestProtocol.Outcome.ACCEPTED);

        JsonObject firstJson = parse(firstPost);
        assertEquals(
            2,
            firstJson.get("players")
                .getAsJsonArray()
                .size());
        assertEquals(
            "Alice",
            firstJson.get("players")
                .getAsJsonArray()
                .get(0)
                .getAsJsonObject()
                .get("name")
                .getAsString());
        JsonArray firstStatus = firstJson.get("status_updates")
            .getAsJsonArray();
        assertEquals(1, firstStatus.size());
        assertEquals(
            "mining titanium",
            firstStatus.get(0)
                .getAsJsonObject()
                .get("status")
                .getAsString());

        JsonObject secondJson = parse(
            protocol.nextPost(snapshot(players, statuses, revisions, "2026-12-27T02:15:00Z")));
        assertEquals(
            0,
            secondJson.get("status_updates")
                .getAsJsonArray()
                .size());
        assertEquals(
            2,
            secondJson.get("players")
                .getAsJsonArray()
                .size());

        Map<String, Long> repeatedRevision = new LinkedHashMap<String, Long>();
        repeatedRevision.put("u1", 2L);
        JsonObject thirdJson = parse(
            protocol.nextPost(snapshot(players, statuses, repeatedRevision, "2026-12-27T02:16:00Z")));
        JsonArray repeated = thirdJson.get("status_updates")
            .getAsJsonArray();
        assertEquals(1, repeated.size());
        assertEquals(
            "mining titanium",
            repeated.get(0)
                .getAsJsonObject()
                .get("status")
                .getAsString());
        protocol.onResult(
            protocol.nextPost(snapshot(players, statuses, repeatedRevision, "2026-12-27T02:17:00Z")),
            IngestProtocol.Outcome.ACCEPTED);

        Map<String, String> cleared = new LinkedHashMap<String, String>();
        cleared.put("u1", "");
        Map<String, Long> clearedRevision = new LinkedHashMap<String, Long>();
        clearedRevision.put("u1", 3L);
        JsonArray updated = parse(
            protocol.nextPost(snapshot(players, cleared, clearedRevision, "2026-12-27T02:18:00Z")))
                .get("status_updates")
                .getAsJsonArray();
        assertEquals(1, updated.size());
        assertEquals(
            "",
            updated.get(0)
                .getAsJsonObject()
                .get("status")
                .getAsString());
    }

    private static IngestSnapshot snapshot(java.util.List<TeamMember> players, Map<String, String> statuses,
        Map<String, Long> revisions, String timeIso) {
        return new IngestSnapshot(
            Collections.<String, ContainerContents>emptyMap(),
            Collections.<String, ItemMetadata>emptyMap(),
            Collections.<String, String>emptyMap(),
            Collections.<String, Long>emptyMap(),
            false,
            1,
            Instant.parse(timeIso)
                .toEpochMilli(),
            Collections.<String, String>emptyMap(),
            players,
            statuses,
            revisions);
    }
}
