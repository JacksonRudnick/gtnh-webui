package com.jacksonr.gtnhwebui.data;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;

import net.minecraft.nbt.NBTTagCompound;

import org.junit.Test;

import com.jacksonr.gtnhwebui.scan.ContainerContents;

public class StockWorldDataTest {

    private static Map<String, Long> items(String key, long count) {
        Map<String, Long> map = new LinkedHashMap<String, Long>();
        map.put(key, count);
        return map;
    }

    @Test
    public void containersAndIgnoredIdsRoundTripThroughNbt() {
        StockWorldData data = new StockWorldData("test");
        Map<String, ContainerContents> containers = new LinkedHashMap<String, ContainerContents>();
        ContainerContents barrel = new ContainerContents(
            "ender:global:5",
            "jabba_barrel",
            items("minecraft:iron_ingot:0", 9),
            "chunkA");
        barrel.chunks.add("chunkB");
        barrel.locations.put("chunkA", "0:1:64:2");
        barrel.locations.put("chunkB", "0:2:64:2");
        containers.put(barrel.id, barrel);
        containers.put(
            "0:1:64:2",
            new ContainerContents("0:1:64:2", "vanilla_chest", items("minecraft:gold_ingot:0", 28), "chunkC"));
        Set<String> ignored = new HashSet<String>(Collections.singletonList("0:3:64:4"));
        Map<String, ItemMetadata> metadata = new LinkedHashMap<String, ItemMetadata>();
        metadata.put(
            "minecraft:iron_ingot:0",
            new ItemMetadata("minecraft:iron_ingot:0", "Iron Ingot", Arrays.asList("ingotIron", "ingotAnyIron")));

        data.setContainers(containers);
        data.setIgnoredIds(ignored);
        data.setItemMetadata(metadata);
        assertTrue(data.isDirty());

        NBTTagCompound tag = new NBTTagCompound();
        tag.setString("trusted", "legacy");
        data.writeToNBT(tag);
        assertFalse(tag.hasKey("trusted"));

        StockWorldData loaded = new StockWorldData("test");
        loaded.readFromNBT(tag);
        Map<String, ContainerContents> loadedContainers = loaded.containers();
        assertEquals(2, loadedContainers.size());
        ContainerContents loadedBarrel = loadedContainers.get("ender:global:5");
        assertEquals(Long.valueOf(9), loadedBarrel.items.get("minecraft:iron_ingot:0"));
        assertEquals(new HashSet<String>(Arrays.asList("chunkA", "chunkB")), loadedBarrel.chunks);
        assertEquals("0:1:64:2", loadedBarrel.locationForChunk("chunkA"));
        assertEquals("0:2:64:2", loadedBarrel.locationForChunk("chunkB"));
        assertFalse(loadedBarrel.loaded);
        assertEquals("jabba_barrel", loadedBarrel.type);
        assertEquals("vanilla_chest", loadedContainers.get("0:1:64:2").type);
        assertEquals(new HashSet<String>(Collections.singletonList("0:3:64:4")), loaded.ignoredIds());
        assertEquals(
            new ItemMetadata("minecraft:iron_ingot:0", "Iron Ingot", Arrays.asList("ingotIron", "ingotAnyIron")),
            loaded.itemMetadata()
                .get("minecraft:iron_ingot:0"));
        assertFalse(loaded.isDirty());
    }

    @Test
    public void settersOnlyMarkDirtyOnChange() {
        StockWorldData data = new StockWorldData("test");
        data.setDirty(false);
        data.setContainers(Collections.<String, ContainerContents>emptyMap());
        data.setIgnoredIds(Collections.<String>emptySet());
        assertFalse(data.isDirty());

        Map<String, ContainerContents> containers = new LinkedHashMap<String, ContainerContents>();
        containers.put("0:1:64:2", new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA"));
        data.setContainers(containers);
        assertTrue(data.isDirty());

        data.setDirty(false);
        data.setContainers(containers);
        data.setIgnoredIds(Collections.<String>emptySet());
        data.setItemMetadata(Collections.<String, ItemMetadata>emptyMap());
        assertFalse(data.isDirty());

        data.setIgnoredIds(new HashSet<String>(Collections.singletonList("0:3:64:4")));
        assertTrue(data.isDirty());

        data.setDirty(false);
        Map<String, ItemMetadata> metadata = new LinkedHashMap<String, ItemMetadata>();
        metadata.put(
            "minecraft:iron_ingot:0",
            new ItemMetadata("minecraft:iron_ingot:0", "Iron Ingot", Collections.<String>emptyList()));
        data.setItemMetadata(metadata);
        assertTrue(data.isDirty());
        data.setDirty(false);
        data.setItemMetadata(metadata);
        assertFalse(data.isDirty());
    }

    @Test
    public void containerUpdatesAndRemovalsMarkDirtyOnlyOnChange() {
        StockWorldData data = new StockWorldData("test");
        data.setDirty(false);
        ContainerContents iron = new ContainerContents("0:1:64:2", items("minecraft:iron_ingot:0", 64), "chunkA");

        data.putContainer(iron);
        assertTrue(data.isDirty());

        data.setDirty(false);
        data.putContainer(iron);
        assertFalse(data.isDirty());

        data.removeContainer("missing");
        assertFalse(data.isDirty());

        data.removeContainer("0:1:64:2");
        assertTrue(data.isDirty());
        assertTrue(
            data.containers()
                .isEmpty());
    }

    @Test
    public void carriedPlayersRoundTripAndMarkDirtyOnlyOnChange() {
        StockWorldData data = new StockWorldData("test");
        data.setDirty(false);
        Map<String, Map<String, Long>> carried = new LinkedHashMap<String, Map<String, Long>>();
        carried.put("uuid-a", items("minecraft:iron_ingot:0", 64));
        carried.put("uuid-b", Collections.<String, Long>emptyMap());

        data.setCarriedPlayers(carried);
        assertTrue(data.isDirty());

        NBTTagCompound tag = new NBTTagCompound();
        data.writeToNBT(tag);
        StockWorldData loaded = new StockWorldData("test");
        loaded.readFromNBT(tag);
        Map<String, Map<String, Long>> loadedCarried = loaded.carriedPlayers();
        assertEquals(2, loadedCarried.size());
        assertEquals(
            Long.valueOf(64),
            loadedCarried.get("uuid-a")
                .get("minecraft:iron_ingot:0"));
        assertTrue(
            loadedCarried.get("uuid-b")
                .isEmpty());
        assertFalse(loaded.isDirty());

        data.setDirty(false);
        data.setCarriedPlayers(carried);
        assertFalse(data.isDirty());

        Map<String, Map<String, Long>> next = new LinkedHashMap<String, Map<String, Long>>();
        next.put("uuid-a", items("minecraft:iron_ingot:0", 0));
        data.setCarriedPlayers(next);
        assertTrue(data.isDirty());
    }
}
