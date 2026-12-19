package com.jacksonr.gtnhwebui.reader;

import java.util.ArrayList;
import java.util.List;

import net.minecraft.tileentity.TileEntity;

import cpw.mods.fml.common.Loader;

public final class StorageReaders {

    private static final List<StorageReader> READERS = new ArrayList<StorageReader>();

    private StorageReaders() {}

    public static void init() {
        READERS.clear();
        READERS.add(new VanillaChestReader());
        if (Loader.isModLoaded("IronChest")) {
            READERS.add(new IronChestsReader());
        }
        if (Loader.isModLoaded("JABBA")) {
            READERS.add(new JabbaReader());
        }
        if (Loader.isModLoaded("StorageDrawers")) {
            READERS.add(new DrawerReader());
        }
        if (Loader.isModLoaded("gregtech")) {
            READERS.add(new GregTechChestReader());
        }
        if (Loader.isModLoaded("EnderStorage")) {
            READERS.add(new EnderStorageReader());
        }
        if (Loader.isModLoaded("appliedenergistics2")) {
            READERS.add(new Ae2StorageReader());
        }
    }

    public static StorageReader find(TileEntity te) {
        if (te == null) {
            return null;
        }
        for (StorageReader reader : READERS) {
            if (reader.matches(te)) {
                return reader;
            }
        }
        return null;
    }
}
