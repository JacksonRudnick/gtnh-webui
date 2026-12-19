package com.jacksonr.gtnhwebui.scan;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;

import org.junit.Test;

public class ScanStoreTest {

    private static Map<String, Long> items(String key, long count) {
        Map<String, Long> map = new LinkedHashMap<String, Long>();
        map.put(key, count);
        return map;
    }

    private static Map<String, ContainerContents> fresh(ContainerContents... records) {
        Map<String, ContainerContents> map = new LinkedHashMap<String, ContainerContents>();
        for (ContainerContents record : records) {
            map.put(record.id, record);
        }
        return map;
    }

    @Test
    public void restoredCopiesStayCountedForUnloadedClaimedChunks() {
        ScanStore store = new ScanStore();
        Map<String, ContainerContents> saved = new LinkedHashMap<String, ContainerContents>();
        saved.put("0:1:64:2", new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA"));

        store.restore(saved, Collections.<String>emptySet());

        assertEquals(1, store.containerCount());
        assertEquals(0, store.loadedContainerCount());
        assertEquals(1, store.unloadedContainerCount());
        assertEquals(
            Long.valueOf(64),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));

        store.completeRound(fresh(), new HashSet<String>(Collections.singletonList("chunkA")), new HashSet<String>());

        assertEquals(1, store.containerCount());
        assertEquals(1, store.unloadedContainerCount());
        assertEquals(
            Long.valueOf(64),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
    }

    @Test
    public void freshScanBecomesLoadedContainersAndTotals() {
        ScanStore store = new ScanStore();
        ContainerContents iron = new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA");
        ContainerContents gold = new ContainerContents("0:3:64:4", items("minecraft:gold_ingot:0", 10), "chunkA");

        store.completeRound(
            fresh(iron, gold),
            new HashSet<String>(Collections.singletonList("chunkA")),
            new HashSet<String>(Collections.singletonList("chunkA")));

        assertEquals(2, store.containerCount());
        assertEquals(2, store.loadedContainerCount());
        assertEquals(0, store.unloadedContainerCount());
        assertEquals(0, store.droppedUnclaimed());
        assertEquals(
            Long.valueOf(64),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
        assertEquals(
            Long.valueOf(10),
            store.itemTotals()
                .get("minecraft:gold_ingot:0"));
    }

    @Test
    public void keepsLastCopyForClaimedButUnloadedChunk() {
        ScanStore store = new ScanStore();
        ContainerContents iron = new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA");
        store.completeRound(
            fresh(iron),
            new HashSet<String>(Collections.singletonList("chunkA")),
            new HashSet<String>(Collections.singletonList("chunkA")));

        store.completeRound(fresh(), new HashSet<String>(Collections.singletonList("chunkA")), new HashSet<String>());

        assertEquals(1, store.containerCount());
        assertEquals(0, store.loadedContainerCount());
        assertEquals(1, store.unloadedContainerCount());
        assertEquals(
            Long.valueOf(64),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
    }

    @Test
    public void loadedChunkReplacesItsOldContents() {
        ScanStore store = new ScanStore();
        ContainerContents oldIron = new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA");
        store.completeRound(
            fresh(oldIron),
            new HashSet<String>(Collections.singletonList("chunkA")),
            new HashSet<String>(Collections.singletonList("chunkA")));

        ContainerContents newIron = new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 32), "chunkA");
        store.completeRound(
            fresh(newIron),
            new HashSet<String>(Collections.singletonList("chunkA")),
            new HashSet<String>(Collections.singletonList("chunkA")));

        assertEquals(1, store.containerCount());
        assertEquals(1, store.loadedContainerCount());
        assertEquals(
            Long.valueOf(32),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));

        store.completeRound(
            fresh(),
            new HashSet<String>(Collections.singletonList("chunkA")),
            new HashSet<String>(Collections.singletonList("chunkA")));

        assertEquals(0, store.containerCount());
        assertTrue(
            store.itemTotals()
                .isEmpty());
    }

    @Test
    public void containerMissingFromScannedChunkIsRemovedAsBroken() {
        ScanStore store = new ScanStore();
        Set<String> chunkA = new HashSet<String>(Collections.singletonList("chunkA"));
        store.completeRound(
            fresh(new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA")),
            chunkA,
            chunkA);

        store.completeRound(fresh(), chunkA, chunkA);

        assertEquals(0, store.containerCount());
        assertEquals(
            "broken",
            store.pendingRemovals()
                .get("0:1:64:2"));
    }

    @Test
    public void unclaimedChunkDropsContainerAndCountsIt() {
        ScanStore store = new ScanStore();
        ContainerContents iron = new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA");
        store.completeRound(
            fresh(iron),
            new HashSet<String>(Collections.singletonList("chunkA")),
            new HashSet<String>(Collections.singletonList("chunkA")));

        store.completeRound(fresh(), new HashSet<String>(), new HashSet<String>());

        assertEquals(0, store.containerCount());
        assertEquals(1, store.droppedUnclaimed());
        assertEquals(
            "unclaimed",
            store.pendingRemovals()
                .get("0:1:64:2"));
        assertTrue(
            store.itemTotals()
                .isEmpty());
    }

    @Test
    public void chunkUnloadUpdatesContentsAndMarksContainerUnloaded() {
        ScanStore store = new ScanStore();
        Set<String> chunkA = new HashSet<String>(Collections.singletonList("chunkA"));
        store.completeRound(
            fresh(new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA")),
            chunkA,
            chunkA);

        Set<String> changed = store.reconcileChunkUnload(
            "chunkA",
            fresh(new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 32), "chunkA")));

        assertEquals(1, store.containerCount());
        assertEquals(0, store.loadedContainerCount());
        assertEquals(1, store.unloadedContainerCount());
        assertEquals(
            Long.valueOf(32),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
        assertEquals(new HashSet<String>(Collections.singletonList("0:1:64:2")), changed);
        assertTrue(
            store.pendingRemovals()
                .isEmpty());
    }

    @Test
    public void unreadableContainerIsKeptOnRoundEndAndChunkUnload() {
        ScanStore store = new ScanStore();
        Set<String> chunkA = new HashSet<String>(Collections.singletonList("chunkA"));
        String id = "0:1:64:2";
        store.completeRound(
            fresh(new ContainerContents(id, items("minecraft:iron_ingot:0", 64), "chunkA")),
            chunkA,
            chunkA);

        store.completeRound(fresh(), chunkA, chunkA, new HashSet<String>(Collections.singletonList(id)));

        assertEquals(1, store.containerCount());
        assertEquals(1, store.loadedContainerCount());
        assertEquals(
            Long.valueOf(64),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
        assertTrue(
            store.pendingRemovals()
                .isEmpty());

        store.reconcileChunkUnload("chunkA", fresh(), new HashSet<String>(Collections.singletonList(id)));

        assertEquals(1, store.containerCount());
        assertEquals(
            Long.valueOf(64),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
        assertTrue(
            store.pendingRemovals()
                .isEmpty());
    }

    @Test
    public void chunkUnloadUpdatesSharedContainerFoundThroughNewChunk() {
        ScanStore store = new ScanStore();
        Set<String> chunkA = new HashSet<String>(Collections.singletonList("chunkA"));
        store.completeRound(
            fresh(new ContainerContents("ender:global:5", items("minecraft:iron_ingot:0", 10), "chunkA")),
            chunkA,
            chunkA);

        Set<String> changed = store.reconcileChunkUnload(
            "chunkB",
            fresh(new ContainerContents("ender:global:5", items("minecraft:iron_ingot:0", 20), "chunkB")),
            Collections.<String>emptySet());

        assertEquals(1, store.containerCount());
        assertEquals(
            Long.valueOf(20),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
        assertEquals(1, store.loadedContainerCount());
        assertEquals(new HashSet<String>(Collections.singletonList("ender:global:5")), changed);
    }

    @Test
    public void chunkUnloadRemovesMissingContainerAsBroken() {
        ScanStore store = new ScanStore();
        Set<String> chunkA = new HashSet<String>(Collections.singletonList("chunkA"));
        store.completeRound(
            fresh(new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA")),
            chunkA,
            chunkA);

        store.reconcileChunkUnload("chunkA", fresh());

        assertEquals(0, store.containerCount());
        assertEquals(
            "broken",
            store.pendingRemovals()
                .get("0:1:64:2"));
    }

    @Test
    public void sharedContainerStaysLoadedWhenOneChunkUnloads() {
        ScanStore store = new ScanStore();
        Set<String> both = new HashSet<String>(Arrays.asList("chunkA", "chunkB"));
        ContainerContents barrel = new ContainerContents(
            "ender:global:5",
            items("minecraft:iron_ingot:0", 9),
            "chunkA");
        barrel.chunks.add("chunkB");
        store.completeRound(fresh(barrel), both, both);

        store.reconcileChunkUnload(
            "chunkA",
            fresh(new ContainerContents("ender:global:5", items("minecraft:iron_ingot:0", 7), "chunkA")));

        assertEquals(1, store.containerCount());
        assertEquals(1, store.loadedContainerCount());
        assertEquals(
            Long.valueOf(7),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
        assertTrue(
            store.pendingRemovals()
                .isEmpty());

        store.reconcileChunkUnload("chunkB", fresh());

        assertEquals(1, store.containerCount());
        assertEquals(0, store.loadedContainerCount());
        assertEquals(
            Long.valueOf(7),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
        assertTrue(
            store.pendingRemovals()
                .isEmpty());
    }

    @Test
    public void chunkUnclaimedRemovesItsContainersImmediately() {
        ScanStore store = new ScanStore();
        Set<String> chunkA = new HashSet<String>(Collections.singletonList("chunkA"));
        store.completeRound(
            fresh(new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA")),
            chunkA,
            chunkA);

        store.onChunkUnclaimed("chunkA");

        assertEquals(0, store.containerCount());
        assertEquals(
            "unclaimed",
            store.pendingRemovals()
                .get("0:1:64:2"));
        assertTrue(
            store.itemTotals()
                .isEmpty());
    }

    @Test
    public void chunkUnclaimedKeepsSharedContainerInOtherChunk() {
        ScanStore store = new ScanStore();
        Set<String> both = new HashSet<String>(Arrays.asList("chunkA", "chunkB"));
        ContainerContents barrel = new ContainerContents(
            "ender:global:5",
            items("minecraft:iron_ingot:0", 9),
            "chunkA");
        barrel.chunks.add("chunkB");
        store.completeRound(fresh(barrel), both, both);

        store.onChunkUnclaimed("chunkA");

        assertEquals(1, store.containerCount());
        assertEquals(1, store.loadedContainerCount());
        assertEquals(
            Long.valueOf(9),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
        assertTrue(
            store.pendingRemovals()
                .isEmpty());

        store.onChunkUnclaimed("chunkB");

        assertEquals(0, store.containerCount());
        assertEquals(
            "unclaimed",
            store.pendingRemovals()
                .get("ender:global:5"));
    }

    @Test
    public void ignoreRemovesContainerAndSkipsItInLaterRounds() {
        ScanStore store = new ScanStore();
        Set<String> chunkA = new HashSet<String>(Collections.singletonList("chunkA"));
        store.completeRound(
            fresh(new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA")),
            chunkA,
            chunkA);

        assertTrue(store.ignore("0:1:64:2"));
        assertFalse(store.ignore("0:1:64:2"));
        assertTrue(store.isIgnored("0:1:64:2"));
        assertEquals(0, store.containerCount());
        assertEquals(
            "ignored",
            store.pendingRemovals()
                .get("0:1:64:2"));

        store.completeRound(
            fresh(new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA")),
            chunkA,
            chunkA);

        assertEquals(0, store.containerCount());
        assertTrue(
            store.itemTotals()
                .isEmpty());
    }

    @Test
    public void unignoreLetsContainerComeBackOnNextRound() {
        ScanStore store = new ScanStore();
        Set<String> chunkA = new HashSet<String>(Collections.singletonList("chunkA"));
        store.completeRound(
            fresh(new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA")),
            chunkA,
            chunkA);
        store.ignore("0:1:64:2");

        assertTrue(store.unignore("0:1:64:2"));
        assertFalse(store.unignore("0:1:64:2"));
        assertFalse(store.isIgnored("0:1:64:2"));

        store.completeRound(
            fresh(new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 32), "chunkA")),
            chunkA,
            chunkA);

        assertEquals(1, store.containerCount());
        assertEquals(
            Long.valueOf(32),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
    }

    @Test
    public void restoreKeepsIgnoredIds() {
        ScanStore store = new ScanStore();
        store.restore(
            Collections.<String, ContainerContents>emptyMap(),
            new HashSet<String>(Collections.singletonList("0:1:64:2")));

        assertTrue(store.isIgnored("0:1:64:2"));
    }

    @Test
    public void containerSeenAgainClearsItsPendingRemoval() {
        ScanStore store = new ScanStore();
        Set<String> chunkA = new HashSet<String>(Collections.singletonList("chunkA"));
        ContainerContents iron = new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA");
        store.completeRound(fresh(iron), chunkA, chunkA);
        store.completeRound(fresh(), chunkA, chunkA);
        assertEquals(
            "broken",
            store.pendingRemovals()
                .get("0:1:64:2"));

        store.completeRound(fresh(iron), chunkA, chunkA);

        assertFalse(
            store.pendingRemovals()
                .containsKey("0:1:64:2"));
    }

    @Test
    public void sharedContainerStaysWhileAnyOfItsChunksRemainClaimed() {
        ScanStore store = new ScanStore();
        ContainerContents barrel = new ContainerContents(
            "ender:global:5",
            items("minecraft:iron_ingot:0", 9),
            "chunkA");
        barrel.chunks.add("chunkB");
        store.completeRound(
            fresh(barrel),
            new HashSet<String>(Arrays.asList("chunkA", "chunkB")),
            new HashSet<String>(Arrays.asList("chunkA", "chunkB")));

        // chunkA unclaimed, chunkB still claimed but unloaded
        store.completeRound(fresh(), new HashSet<String>(Collections.singletonList("chunkB")), new HashSet<String>());

        assertEquals(1, store.containerCount());
        assertEquals(0, store.loadedContainerCount());
        assertEquals(1, store.unloadedContainerCount());
        assertEquals(0, store.droppedUnclaimed());
        assertEquals(
            Long.valueOf(9),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));

        store.completeRound(fresh(), new HashSet<String>(), new HashSet<String>());

        assertEquals(0, store.containerCount());
        assertEquals(1, store.droppedUnclaimed());
    }

    @Test
    public void sharedContainerLocationMovesToRemainingChunkAfterUnclaim() {
        ScanStore store = new ScanStore();
        Set<String> chunks = new HashSet<String>(Arrays.asList("chunkA", "chunkB"));
        Map<String, String> locations = new LinkedHashMap<String, String>();
        locations.put("chunkA", "0:1:64:2");
        locations.put("chunkB", "0:9:64:2");
        ContainerContents barrel = new ContainerContents(
            "enderstorage:Steve:42",
            "ender_chest",
            items("minecraft:iron_ingot:0", 9),
            chunks,
            locations,
            false);
        store.completeRound(fresh(barrel), chunks, chunks);

        assertEquals(
            "0:1:64:2",
            store.container("enderstorage:Steve:42")
                .location());

        store.onChunkUnclaimed("chunkA");

        assertEquals(
            "0:9:64:2",
            store.container("enderstorage:Steve:42")
                .location());
    }
}
