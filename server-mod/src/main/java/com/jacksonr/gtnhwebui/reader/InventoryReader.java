package com.jacksonr.gtnhwebui.reader;

import net.minecraft.inventory.IInventory;
import net.minecraft.item.ItemStack;

final class InventoryReader {

    private InventoryReader() {}

    static void read(IInventory inventory, ItemSink out) {
        int size = inventory.getSizeInventory();
        for (int i = 0; i < size; i++) {
            ItemStack stack = inventory.getStackInSlot(i);
            if (stack != null && stack.stackSize > 0) {
                out.add(stack, stack.stackSize);
            }
        }
    }
}
