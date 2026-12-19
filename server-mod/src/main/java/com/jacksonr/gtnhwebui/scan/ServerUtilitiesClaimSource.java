package com.jacksonr.gtnhwebui.scan;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.OptionalInt;
import java.util.Set;

import serverutils.data.ClaimedChunk;
import serverutils.data.ClaimedChunks;
import serverutils.lib.data.ForgePlayer;
import serverutils.lib.data.ForgeTeam;
import serverutils.lib.data.Universe;
import serverutils.lib.math.ChunkDimPos;

final class ServerUtilitiesClaimSource implements ClaimSource {

    @Override
    public boolean universeReady() {
        return Universe.getNullable() != null;
    }

    @Override
    public boolean claimsActive() {
        return ClaimedChunks.isActive();
    }

    @Override
    public boolean hasTeam(String teamId) {
        ForgeTeam team = Universe.get()
            .getTeam(teamId);
        return team != null && team.isValid();
    }

    @Override
    public List<String> teamIds() {
        List<String> ids = new ArrayList<String>();
        for (ForgeTeam team : Universe.get()
            .getTeams()) {
            if (team.isValid()) {
                ids.add(team.getId());
            }
        }
        return ids;
    }

    @Override
    public List<ChunkRef> claimedChunks(String teamId) {
        if (!claimsActive()) {
            return Collections.emptyList();
        }
        ForgeTeam team = Universe.get()
            .getTeam(teamId);
        if (team == null || !team.isValid()) {
            return Collections.emptyList();
        }
        Set<ClaimedChunk> chunks = ClaimedChunks.instance.getTeamChunks(team, OptionalInt.empty());
        List<ChunkRef> refs = new ArrayList<ChunkRef>(chunks.size());
        for (ClaimedChunk chunk : chunks) {
            ChunkDimPos pos = chunk.getPos();
            refs.add(new ChunkRef(pos.dim, pos.posX, pos.posZ));
        }
        return refs;
    }

    @Override
    public int onlineMembers(String teamId) {
        ForgeTeam team = Universe.get()
            .getTeam(teamId);
        if (team == null || !team.isValid()) {
            return 0;
        }
        int count = 0;
        for (ForgePlayer player : team.getMembers()) {
            if (player.isOnline()) {
                count++;
            }
        }
        return count;
    }
}
