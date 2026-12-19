package com.jacksonr.gtnhwebui.reader;

import net.minecraft.inventory.IInventory;
import net.minecraft.tileentity.TileEntity;

import cpw.mods.ironchest.TileEntityIronChest;

public class IronChestsReader implements StorageReader {

    @Override
    public boolean matches(TileEntity te) {
        return te instanceof TileEntityIronChest;
    }

    @Override
    public String type(TileEntity te) {
        return "iron_chest";
    }

    @Override
    public String sharedId(TileEntity te) {
        return null;
    }

    @Override
    public void read(TileEntity te, ItemSink out) {
        InventoryReader.read((IInventory) te, out);
    }
}
