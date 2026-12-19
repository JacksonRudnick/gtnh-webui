package com.jacksonr.gtnhwebui.scan;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;

import org.junit.Test;

public class RoundStateTest {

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
    public void chunkUnloadDuringRoundKeepsFinalCopy() {
        ScanStore store = new ScanStore();
        Set<String> chunkA = new HashSet<String>(Collections.singletonList("chunkA"));
        String id = "0:1:64:2";
        store.completeRound(
            fresh(new ContainerContents(id, items("minecraft:iron_ingot:0", 64), "chunkA")),
            chunkA,
            chunkA);

        RoundState round = new RoundState();
        round.addChunk(
            "chunkA",
            fresh(new ContainerContents(id, items("minecraft:iron_ingot:0", 64), "chunkA")),
            Collections.<String>emptySet());
        Map<String, ContainerContents> finalRecords = fresh(
            new ContainerContents(id, items("minecraft:iron_ingot:0", 32), "chunkA"));
        store.reconcileChunkUnload("chunkA", finalRecords, Collections.<String>emptySet());
        round.dropChunk("chunkA", finalRecords);
        round.finishInto(store, chunkA);

        assertEquals(
            Long.valueOf(32),
            store.itemTotals()
                .get("minecraft:iron_ingot:0"));
        assertEquals(0, store.loadedContainerCount());
    }

    @Test
    public void chunkUnclaimDuringRoundDoesNotRestoreContainers() {
        ScanStore store = new ScanStore();
        Set<String> chunkA = new HashSet<String>(Collections.singletonList("chunkA"));
        String id = "0:1:64:2";
        store.completeRound(
            fresh(new ContainerContents(id, items("minecraft:iron_ingot:0", 64), "chunkA")),
            chunkA,
            chunkA);

        RoundState round = new RoundState();
        round.addChunk(
            "chunkA",
            fresh(new ContainerContents(id, items("minecraft:iron_ingot:0", 64), "chunkA")),
            Collections.<String>emptySet());
        store.onChunkUnclaimed("chunkA");
        round.dropChunk("chunkA", Collections.<String, ContainerContents>emptyMap());
        round.finishInto(store, Collections.<String>emptySet());

        assertEquals(0, store.containerCount());
        assertTrue(
            store.itemTotals()
                .isEmpty());
        assertEquals(
            "unclaimed",
            store.pendingRemovals()
                .get(id));
    }
}
