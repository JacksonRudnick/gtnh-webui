package com.jacksonr.gtnhwebui.reader;

import net.minecraft.item.ItemStack;
import net.minecraft.tileentity.TileEntity;

import gregtech.api.interfaces.metatileentity.IMetaTileEntity;
import gregtech.api.interfaces.tileentity.IGregTechTileEntity;
import gregtech.common.tileentities.storage.MTEQuantumChest;
import gregtech.common.tileentities.storage.MTESuperChest;

public class GregTechChestReader implements StorageReader {

    @Override
    public boolean matches(TileEntity te) {
        return meta(te) instanceof MTEQuantumChest;
    }

    @Override
    public String type(TileEntity te) {
        return meta(te) instanceof MTESuperChest ? "gt_super_chest" : "gt_quantum_chest";
    }

    @Override
    public String sharedId(TileEntity te) {
        return null;
    }

    @Override
    public void read(TileEntity te, ItemSink out) {
        MTEQuantumChest chest = (MTEQuantumChest) meta(te);
        ItemStack[] inventory = chest.mInventory;
        ItemStack slot0 = inventory != null && inventory.length > 0 ? inventory[0] : null;
        ItemStack slot1 = inventory != null && inventory.length > 1 ? inventory[1] : null;
        GtChestCounts.add(out, chest.getItemStack(), chest.getItemCount(), slot0, slot1);
    }

    private static IMetaTileEntity meta(TileEntity te) {
        if (!(te instanceof IGregTechTileEntity)) {
            return null;
        }
        return ((IGregTechTileEntity) te).getMetaTileEntity();
    }
}
