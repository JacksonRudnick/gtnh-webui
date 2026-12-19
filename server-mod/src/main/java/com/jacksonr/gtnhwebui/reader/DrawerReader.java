package com.jacksonr.gtnhwebui.reader;

import net.minecraft.item.ItemStack;
import net.minecraft.tileentity.TileEntity;

import com.jaquadro.minecraft.storagedrawers.api.storage.IDrawer;
import com.jaquadro.minecraft.storagedrawers.api.storage.IDrawerGroup;
import com.jaquadro.minecraft.storagedrawers.block.tile.TileEntityController;
import com.jaquadro.minecraft.storagedrawers.block.tile.TileEntityDrawersComp;
import com.jaquadro.minecraft.storagedrawers.block.tile.TileEntitySlave;

public class DrawerReader implements StorageReader {

    @Override
    public boolean matches(TileEntity te) {
        if (te instanceof TileEntityController || te instanceof TileEntitySlave) {
            return false;
        }
        return te instanceof IDrawerGroup;
    }

    @Override
    public String type(TileEntity te) {
        return te instanceof TileEntityDrawersComp ? "compacting_drawer" : "storage_drawer";
    }

    @Override
    public String sharedId(TileEntity te) {
        return null;
    }

    @Override
    public void read(TileEntity te, ItemSink out) {
        IDrawerGroup group = (IDrawerGroup) te;
        if (te instanceof TileEntityDrawersComp) {
            readCompacting((TileEntityDrawersComp) te, out);
            return;
        }
        int count = group.getDrawerCount();
        for (int i = 0; i < count; i++) {
            if (group.isDrawerEnabled(i)) {
                readDrawer(group.getDrawer(i), out);
            }
        }
    }

    private static void readCompacting(TileEntityDrawersComp comp, ItemSink out) {
        boolean secondEnabled = comp.isDrawerEnabled(1);
        boolean secondPopulated = false;
        if (secondEnabled) {
            IDrawer second = comp.getDrawer(1);
            secondPopulated = second != null && second.getStoredItemPrototype() != null;
        }
        int slot = CompactingSlot.choose(secondEnabled, secondPopulated, comp.isDrawerEnabled(0));
        if (slot != -1) {
            readDrawer(comp.getDrawer(slot), out);
        }
    }

    private static void readDrawer(IDrawer drawer, ItemSink out) {
        if (drawer == null) {
            return;
        }
        ItemStack prototype = drawer.getStoredItemPrototype();
        int count = drawer.getStoredItemCount();
        if (prototype != null && count > 0) {
            out.add(prototype, count);
        }
    }
}
