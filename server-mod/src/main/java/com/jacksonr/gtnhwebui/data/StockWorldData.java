package com.jacksonr.gtnhwebui.data;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

import net.minecraft.nbt.NBTTagCompound;
import net.minecraft.nbt.NBTTagList;
import net.minecraft.nbt.NBTTagString;
import net.minecraft.server.MinecraftServer;
import net.minecraft.world.WorldSavedData;
import net.minecraft.world.WorldServer;
import net.minecraftforge.common.util.Constants;

import com.jacksonr.gtnhwebui.scan.ContainerContents;

public class StockWorldData extends WorldSavedData {

    public static final String DATA_NAME = "gtnhwebui_stock";

    private final Map<String, ContainerContents> containers = new LinkedHashMap<String, ContainerContents>();
    private final Set<String> ignored = new LinkedHashSet<String>();
    private final Map<String, ItemMetadata> itemMetadata = new LinkedHashMap<String, ItemMetadata>();

    public StockWorldData(String name) {
        super(name);
    }

    @Override
    public void readFromNBT(NBTTagCompound tag) {
        containers.clear();
        ignored.clear();
        itemMetadata.clear();

        NBTTagList ignoredList = tag.getTagList("ignored", Constants.NBT.TAG_STRING);
        for (int i = 0; i < ignoredList.tagCount(); i++) {
            ignored.add(ignoredList.getStringTagAt(i));
        }

        NBTTagList containerList = tag.getTagList("containers", Constants.NBT.TAG_COMPOUND);
        for (int i = 0; i < containerList.tagCount(); i++) {
            NBTTagCompound entry = containerList.getCompoundTagAt(i);
            String id = entry.getString("id");
            if (id.isEmpty()) {
                continue;
            }
            Map<String, Long> items = new LinkedHashMap<String, Long>();
            NBTTagList itemList = entry.getTagList("items", Constants.NBT.TAG_COMPOUND);
            for (int j = 0; j < itemList.tagCount(); j++) {
                NBTTagCompound item = itemList.getCompoundTagAt(j);
                items.put(item.getString("key"), Long.valueOf(item.getLong("count")));
            }
            Set<String> chunks = new LinkedHashSet<String>();
            NBTTagList chunkList = entry.getTagList("chunks", Constants.NBT.TAG_STRING);
            for (int j = 0; j < chunkList.tagCount(); j++) {
                chunks.add(chunkList.getStringTagAt(j));
            }
            containers.put(id, new ContainerContents(id, entry.getString("type"), items, chunks, false));
        }

        NBTTagList metadataList = tag.getTagList("item_metadata", Constants.NBT.TAG_COMPOUND);
        for (int i = 0; i < metadataList.tagCount(); i++) {
            NBTTagCompound entry = metadataList.getCompoundTagAt(i);
            String key = entry.getString("key");
            if (key.isEmpty()) {
                continue;
            }
            List<String> ore = new ArrayList<String>();
            NBTTagList oreList = entry.getTagList("ore", Constants.NBT.TAG_STRING);
            for (int j = 0; j < oreList.tagCount(); j++) {
                ore.add(oreList.getStringTagAt(j));
            }
            itemMetadata.put(key, new ItemMetadata(key, entry.getString("name"), ore));
        }
    }

    @Override
    public void writeToNBT(NBTTagCompound tag) {
        tag.removeTag("trusted");
        NBTTagList containerList = new NBTTagList();
        for (ContainerContents record : containers.values()) {
            NBTTagCompound entry = new NBTTagCompound();
            entry.setString("id", record.id);
            entry.setString("type", record.type);
            NBTTagList chunkList = new NBTTagList();
            for (String chunk : record.chunks) {
                chunkList.appendTag(new NBTTagString(chunk));
            }
            entry.setTag("chunks", chunkList);
            NBTTagList itemList = new NBTTagList();
            for (Map.Entry<String, Long> item : record.items.entrySet()) {
                NBTTagCompound itemTag = new NBTTagCompound();
                itemTag.setString("key", item.getKey());
                itemTag.setLong(
                    "count",
                    item.getValue() == null ? 0L
                        : item.getValue()
                            .longValue());
                itemList.appendTag(itemTag);
            }
            entry.setTag("items", itemList);
            containerList.appendTag(entry);
        }
        tag.setTag("containers", containerList);

        NBTTagList ignoredList = new NBTTagList();
        for (String id : ignored) {
            ignoredList.appendTag(new NBTTagString(id));
        }
        tag.setTag("ignored", ignoredList);

        NBTTagList metadataList = new NBTTagList();
        for (ItemMetadata metadata : itemMetadata.values()) {
            NBTTagCompound entry = new NBTTagCompound();
            entry.setString("key", metadata.key);
            entry.setString("name", metadata.name);
            NBTTagList oreList = new NBTTagList();
            for (String ore : metadata.ore) {
                oreList.appendTag(new NBTTagString(ore));
            }
            entry.setTag("ore", oreList);
            metadataList.appendTag(entry);
        }
        tag.setTag("item_metadata", metadataList);
    }

    public Map<String, ContainerContents> containers() {
        Map<String, ContainerContents> copy = new LinkedHashMap<String, ContainerContents>();
        for (ContainerContents record : containers.values()) {
            copy.put(record.id, new ContainerContents(record.id, record.type, record.items, record.chunks, false));
        }
        return copy;
    }

    public Set<String> ignoredIds() {
        return new LinkedHashSet<String>(ignored);
    }

    public Map<String, ItemMetadata> itemMetadata() {
        return new LinkedHashMap<String, ItemMetadata>(itemMetadata);
    }

    public void setContainers(Map<String, ContainerContents> next) {
        if (sameContainers(containers, next)) {
            return;
        }
        containers.clear();
        for (ContainerContents record : next.values()) {
            containers
                .put(record.id, new ContainerContents(record.id, record.type, record.items, record.chunks, false));
        }
        markDirty();
    }

    public void putContainer(ContainerContents record) {
        ContainerContents existing = containers.get(record.id);
        if (existing != null && existing.type.equals(record.type)
            && existing.items.equals(record.items)
            && existing.chunks.equals(record.chunks)) {
            return;
        }
        containers.put(record.id, new ContainerContents(record.id, record.type, record.items, record.chunks, false));
        markDirty();
    }

    public void removeContainer(String id) {
        if (containers.remove(id) != null) {
            markDirty();
        }
    }

    public void setIgnoredIds(Set<String> next) {
        if (ignored.equals(next)) {
            return;
        }
        ignored.clear();
        ignored.addAll(next);
        markDirty();
    }

    public void setItemMetadata(Map<String, ItemMetadata> next) {
        if (itemMetadata.equals(next)) {
            return;
        }
        itemMetadata.clear();
        itemMetadata.putAll(next);
        markDirty();
    }

    private static boolean sameContainers(Map<String, ContainerContents> a, Map<String, ContainerContents> b) {
        if (!a.keySet()
            .equals(b.keySet())) {
            return false;
        }
        for (Map.Entry<String, ContainerContents> entry : a.entrySet()) {
            ContainerContents other = b.get(entry.getKey());
            ContainerContents record = entry.getValue();
            if (other == null) {
                return false;
            }
            if (!record.type.equals(other.type) || !record.items.equals(other.items)
                || !record.chunks.equals(other.chunks)) {
                return false;
            }
        }
        return true;
    }

    public static StockWorldData get() {
        WorldServer overworld = MinecraftServer.getServer()
            .worldServerForDimension(0);
        StockWorldData data = (StockWorldData) overworld.mapStorage.loadData(StockWorldData.class, DATA_NAME);
        if (data == null) {
            data = new StockWorldData(DATA_NAME);
            overworld.mapStorage.setData(DATA_NAME, data);
            data.markDirty();
        }
        return data;
    }
}
