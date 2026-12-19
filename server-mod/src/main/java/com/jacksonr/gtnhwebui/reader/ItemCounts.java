package com.jacksonr.gtnhwebui.reader;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import net.minecraft.item.ItemStack;
import net.minecraftforge.oredict.OreDictionary;

import com.jacksonr.gtnhwebui.data.ItemMetadata;

public final class ItemCounts implements ItemSink {

    private final Map<String, Long> counts = new LinkedHashMap<String, Long>();
    private final Map<String, ItemMetadata> metadata;

    public ItemCounts() {
        this(null);
    }

    public ItemCounts(Map<String, ItemMetadata> metadata) {
        this.metadata = metadata;
    }

    @Override
    public void add(ItemStack stack, long count) {
        if (stack != null) {
            String key = ItemKeys.of(stack);
            add(key, count);
            if (metadata != null && !metadata.containsKey(key)) {
                metadata.put(key, readMetadata(key, stack));
            }
        }
    }

    public void add(String key, long count) {
        if (key == null || count <= 0) {
            return;
        }
        Long previous = counts.get(key);
        counts.put(key, previous == null ? count : previous.longValue() + count);
    }

    public Map<String, Long> counts() {
        return counts;
    }

    private static ItemMetadata readMetadata(String key, ItemStack stack) {
        String name;
        List<String> ore = new ArrayList<String>();
        try {
            name = stack.getDisplayName();
            int[] ids = OreDictionary.getOreIDs(stack);
            for (int id : ids) {
                String oreName = OreDictionary.getOreName(id);
                if (oreName != null && !oreName.isEmpty()) {
                    ore.add(oreName);
                }
            }
        } catch (RuntimeException e) {
            name = key;
            ore.clear();
        }
        if (name == null || name.trim()
            .isEmpty()) {
            name = key;
        }
        return new ItemMetadata(key, name, ore);
    }
}
