package com.jacksonr.gtnhwebui.scan;

public final class ContainerIds {

    private ContainerIds() {}

    public static String blockId(int dimension, int x, int y, int z) {
        return dimension + ":" + x + ":" + y + ":" + z;
    }

    public static String chunkKey(int dimension, int chunkX, int chunkZ) {
        return dimension + ":" + chunkX + ":" + chunkZ;
    }
}
