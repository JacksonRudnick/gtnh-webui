package com.jacksonr.gtnhwebui.reader;

import net.minecraft.inventory.IInventory;
import net.minecraft.tileentity.TileEntity;

import codechicken.enderstorage.storage.item.TileEnderChest;

public class EnderStorageReader implements StorageReader {

    @Override
    public boolean matches(TileEntity te) {
        return te instanceof TileEnderChest;
    }

    @Override
    public String type(TileEntity te) {
        return "ender_chest";
    }

    @Override
    public String sharedId(TileEntity te) {
        TileEnderChest chest = (TileEnderChest) te;
        return EnderSharedId.of(chest.owner, chest.freq);
    }

    @Override
    public void read(TileEntity te, ItemSink out) {
        InventoryReader.read((IInventory) te, out);
    }
}
