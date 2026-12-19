package com.jacksonr.gtnhwebui.reader;

import net.minecraft.inventory.IInventory;
import net.minecraft.tileentity.TileEntity;
import net.minecraft.tileentity.TileEntityChest;

public class VanillaChestReader implements StorageReader {

    @Override
    public boolean matches(TileEntity te) {
        return te instanceof TileEntityChest;
    }

    @Override
    public String type(TileEntity te) {
        return "vanilla_chest";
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
