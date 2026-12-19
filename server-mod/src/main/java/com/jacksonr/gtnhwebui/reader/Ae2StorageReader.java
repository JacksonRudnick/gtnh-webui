package com.jacksonr.gtnhwebui.reader;

import net.minecraft.inventory.IInventory;
import net.minecraft.item.ItemStack;
import net.minecraft.tileentity.TileEntity;

import appeng.api.AEApi;
import appeng.api.implementations.tiles.IChestOrDrive;
import appeng.api.implementations.tiles.IMEChest;
import appeng.api.storage.ICellRegistry;
import appeng.api.storage.IMEInventoryHandler;
import appeng.api.storage.ISaveProvider;
import appeng.api.storage.StorageChannel;
import appeng.api.storage.data.IAEItemStack;
import appeng.api.storage.data.IItemList;

public class Ae2StorageReader implements StorageReader {

    @Override
    public boolean matches(TileEntity te) {
        return te instanceof IChestOrDrive;
    }

    @Override
    public String type(TileEntity te) {
        return te instanceof IMEChest ? "me_chest" : "me_drive";
    }

    @Override
    public String sharedId(TileEntity te) {
        return null;
    }

    @Override
    public void read(TileEntity te, ItemSink out) {
        if (!(te instanceof IInventory)) {
            return;
        }
        IInventory inventory = (IInventory) te;
        IChestOrDrive drive = (IChestOrDrive) te;
        ICellRegistry registry = AEApi.instance()
            .registries()
            .cell();
        int[] slots = MeCellSlots.of(te instanceof IMEChest, drive.getCellCount());
        for (int slot : slots) {
            if (slot < 0 || slot >= inventory.getSizeInventory()) {
                continue;
            }
            ItemStack cell = inventory.getStackInSlot(slot);
            if (cell == null || !registry.isCellHandled(cell)) {
                continue;
            }
            IMEInventoryHandler handler = registry.getCellInventory(cell, (ISaveProvider) te, StorageChannel.ITEMS);
            if (handler == null) {
                continue;
            }
            IItemList list = AEApi.instance()
                .storage()
                .createItemList();
            handler.getAvailableItems(list);
            for (Object object : list) {
                if (!(object instanceof IAEItemStack)) {
                    continue;
                }
                IAEItemStack stack = (IAEItemStack) object;
                if (stack.getStackSize() <= 0) {
                    continue;
                }
                ItemStack item = stack.getItemStack();
                if (item != null) {
                    out.add(item, stack.getStackSize());
                }
            }
        }
    }
}
