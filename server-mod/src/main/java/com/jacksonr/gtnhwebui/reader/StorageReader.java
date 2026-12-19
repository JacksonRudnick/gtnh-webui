package com.jacksonr.gtnhwebui.reader;

import net.minecraft.tileentity.TileEntity;

public interface StorageReader {

    boolean matches(TileEntity te);

    String type(TileEntity te);

    /** Same value for two blocks that share contents, otherwise null. */
    String sharedId(TileEntity te);

    void read(TileEntity te, ItemSink out);
}
