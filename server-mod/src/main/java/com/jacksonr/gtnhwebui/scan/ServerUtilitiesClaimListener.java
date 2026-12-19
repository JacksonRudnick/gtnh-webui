package com.jacksonr.gtnhwebui.scan;

import net.minecraft.entity.player.EntityPlayerMP;

import cpw.mods.fml.common.eventhandler.SubscribeEvent;
import serverutils.data.ClaimedChunk;
import serverutils.events.chunks.ChunkModifiedEvent;
import serverutils.events.player.ForgePlayerLoggedOutEvent;
import serverutils.events.team.ForgeTeamPlayerJoinedEvent;
import serverutils.events.team.ForgeTeamPlayerLeftEvent;
import serverutils.lib.data.ForgePlayer;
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

    @SubscribeEvent
    public void onTeamJoined(ForgeTeamPlayerJoinedEvent event) {
        if (!isTrackedTeam(event.getTeam())) {
            return;
        }
        StockScanner.instance()
            .onTeamMemberJoined(
                event.getPlayer()
                    .getId()
                    .toString());
    }

    @SubscribeEvent
    public void onTeamLeft(ForgeTeamPlayerLeftEvent event) {
        if (!isTrackedTeam(event.getTeam())) {
            return;
        }
        StockScanner.instance()
            .onTeamMemberLeft(
                event.getPlayer()
                    .getId()
                    .toString());
    }

    @SubscribeEvent
    public void onPlayerLoggedOut(ForgePlayerLoggedOutEvent event) {
        ForgePlayer player = event.getPlayer();
        if (player == null || !isTrackedTeam(player.team)) {
            return;
        }
        EntityPlayerMP entity = player.getNullablePlayer();
        if (entity == null) {
            return;
        }
        StockScanner.instance()
            .onMemberLoggedOut(
                player.getId()
                    .toString(),
                entity);
    }

    private static boolean isTracked(ClaimedChunk chunk) {
        if (chunk == null) {
            return false;
        }
        return isTrackedTeam(chunk.getTeam());
    }

    private static boolean isTrackedTeam(ForgeTeam team) {
        return team != null && StockScanner.instance()
            .isTrackedTeam(team.getId());
    }
}
