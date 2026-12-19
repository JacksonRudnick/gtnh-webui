package com.jacksonr.gtnhwebui.scan;

public final class ChunkRef {

    public final int dim;
    public final int chunkX;
    public final int chunkZ;

    public ChunkRef(int dim, int chunkX, int chunkZ) {
        this.dim = dim;
        this.chunkX = chunkX;
        this.chunkZ = chunkZ;
    }

    public String key() {
        return ContainerIds.chunkKey(dim, chunkX, chunkZ);
    }

    public String blockKey(int localX, int y, int localZ) {
        return ContainerIds.blockId(dim, chunkX * 16 + localX, y, chunkZ * 16 + localZ);
    }
}
