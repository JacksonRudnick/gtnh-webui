package com.jacksonr.gtnhwebui.reader;

import java.util.Map;

import net.minecraft.entity.player.EntityPlayer;
import net.minecraft.entity.player.InventoryPlayer;
import net.minecraft.item.ItemStack;

import com.jacksonr.gtnhwebui.data.ItemMetadata;

public final class PlayerInventoryReader {

    private PlayerInventoryReader() {}

    public static Map<String, Long> read(EntityPlayer player, Map<String, ItemMetadata> metadata) {
        ItemCounts counts = new ItemCounts(metadata);
        InventoryPlayer inventory = player.inventory;
        if (inventory != null) {
            addAll(counts, inventory.mainInventory);
            addAll(counts, inventory.armorInventory);
            ItemStack cursor = inventory.getItemStack();
            if (cursor != null && cursor.stackSize > 0) {
                counts.add(cursor, cursor.stackSize);
            }
        }
        return counts.counts();
    }

    private static void addAll(ItemCounts counts, ItemStack[] stacks) {
        if (stacks == null) {
            return;
        }
        for (ItemStack stack : stacks) {
            if (stack != null && stack.stackSize > 0) {
                counts.add(stack, stack.stackSize);
            }
        }
    }
}
