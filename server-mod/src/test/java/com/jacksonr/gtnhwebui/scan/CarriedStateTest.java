package com.jacksonr.gtnhwebui.scan;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.Map;

import org.junit.Test;

public class CarriedStateTest {

    private static Map<String, Long> items(String key, long count) {
        Map<String, Long> map = new LinkedHashMap<String, Long>();
        map.put(key, count);
        return map;
    }

    @Test
    public void firstSeenMemberIsReportedOnceAndLeavingDropsCopy() {
        CarriedState state = new CarriedState();

        assertTrue(state.observeMember("uuid-a"));
        assertFalse(state.observeMember("uuid-a"));
        assertTrue(state.observeMember("uuid-b"));

        state.putPlayer("uuid-a", items("minecraft:iron_ingot:0", 64));
        state.putPlayer("uuid-b", items("minecraft:iron_ingot:0", 10));

        assertTrue(state.keepMembers(new HashSet<String>(Collections.singletonList("uuid-a"))));
        assertFalse(state.keepMembers(new HashSet<String>(Collections.singletonList("uuid-a"))));

        Map<String, Long> totals = state.totals();
        assertEquals(1, totals.size());
        assertEquals(Long.valueOf(64), totals.get("minecraft:iron_ingot:0"));
        assertFalse(
            state.snapshot()
                .containsKey("uuid-b"));
    }

    @Test
    public void totalsAddOnlineAndOfflineCopiesAndUpdateTracksChanges() {
        CarriedState state = new CarriedState();
        state.observeMember("uuid-a");
        state.observeMember("uuid-b");

        assertTrue(state.putPlayer("uuid-a", items("minecraft:iron_ingot:0", 64)));
        assertFalse(state.putPlayer("uuid-a", items("minecraft:iron_ingot:0", 64)));
        state.putPlayer("uuid-b", items("minecraft:iron_ingot:0", 10));

        Map<String, Long> totals = state.totals();
        assertEquals(Long.valueOf(74), totals.get("minecraft:iron_ingot:0"));

        Map<String, Map<String, Long>> restored = new LinkedHashMap<String, Map<String, Long>>();
        restored.put("uuid-c", items("minecraft:gold_ingot:0", 5));
        CarriedState loaded = new CarriedState();
        loaded.restore(restored);
        assertEquals(
            Long.valueOf(5),
            loaded.totals()
                .get("minecraft:gold_ingot:0"));
        assertFalse(loaded.observeMember("uuid-c"));
    }

    @Test
    public void snapshotIsADefensiveCopy() {
        CarriedState state = new CarriedState();
        state.observeMember("uuid-a");
        state.putPlayer("uuid-a", items("minecraft:iron_ingot:0", 64));
        Map<String, Map<String, Long>> snapshot = state.snapshot();
        snapshot.get("uuid-a")
            .put("minecraft:iron_ingot:0", 0L);
        assertEquals(
            Long.valueOf(64),
            state.totals()
                .get("minecraft:iron_ingot:0"));
        assertEquals(new HashSet<String>(Arrays.asList("uuid-a")), state.players());
    }
}
