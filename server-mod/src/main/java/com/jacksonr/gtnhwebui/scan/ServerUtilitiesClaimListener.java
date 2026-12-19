package com.jacksonr.gtnhwebui.scan;

import cpw.mods.fml.common.eventhandler.SubscribeEvent;
import serverutils.data.ClaimedChunk;
import serverutils.events.chunks.ChunkModifiedEvent;
import serverutils.lib.data.ForgeTeam;
import serverutils.lib.math.ChunkDimPos;

public final class ServerUtilitiesClaimListener {

    @SubscribeEvent
    public void onClaimed(ChunkModifiedEvent.Claimed event) {
        ClaimedChunk chunk = event.getChunk();
        if (!isTracked(chunk)) {
            return;
        }
        ChunkDimPos pos = chunk.getPos();
        StockScanner.instance()
            .onChunkClaimed(pos.dim, pos.posX, pos.posZ);
    }

    @SubscribeEvent
    public void onUnclaimed(ChunkModifiedEvent.Unclaimed event) {
        ClaimedChunk chunk = event.getChunk();
        if (!isTracked(chunk)) {
            return;
        }
        ChunkDimPos pos = chunk.getPos();
        StockScanner.instance()
            .onChunkUnclaimed(pos.dim, pos.posX, pos.posZ);
    }

    private static boolean isTracked(ClaimedChunk chunk) {
        if (chunk == null) {
            return false;
        }
        ForgeTeam team = chunk.getTeam();
        return team != null && StockScanner.instance()
            .isTrackedTeam(team.getId());
    }
}
