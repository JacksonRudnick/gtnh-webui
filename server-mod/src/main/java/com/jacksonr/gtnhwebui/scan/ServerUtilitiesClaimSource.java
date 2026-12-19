package com.jacksonr.gtnhwebui.scan;

import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.OptionalInt;
import java.util.Set;

import net.minecraft.entity.player.EntityPlayerMP;

import com.jacksonr.gtnhwebui.data.ItemMetadata;
import com.jacksonr.gtnhwebui.data.TeamMember;
import com.jacksonr.gtnhwebui.reader.PlayerInventoryReader;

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

    @Override
    public List<String> memberIds(String teamId) {
        ForgeTeam team = Universe.get()
            .getTeam(teamId);
        if (team == null || !team.isValid()) {
            return Collections.emptyList();
        }
        List<String> ids = new ArrayList<String>();
        for (ForgePlayer player : team.getMembers()) {
            ids.add(
                player.getId()
                    .toString());
        }
        return ids;
    }

    @Override
    public List<TeamMember> teamMembers(String teamId) {
        ForgeTeam team = Universe.get()
            .getTeam(teamId);
        if (team == null || !team.isValid()) {
            return Collections.emptyList();
        }
        List<TeamMember> members = new ArrayList<TeamMember>();
        for (ForgePlayer player : team.getMembers()) {
            members.add(
                new TeamMember(
                    player.getId()
                        .toString(),
                    player.getName(),
                    player.isOnline()));
        }
        return members;
    }

    @Override
    public Map<String, Map<String, Long>> onlineInventories(String teamId, Map<String, ItemMetadata> metadata) {
        ForgeTeam team = Universe.get()
            .getTeam(teamId);
        Map<String, Map<String, Long>> inventories = new LinkedHashMap<String, Map<String, Long>>();
        if (team == null || !team.isValid()) {
            return inventories;
        }
        for (ForgePlayer player : team.getMembers()) {
            EntityPlayerMP entity = player.getNullablePlayer();
            if (entity != null) {
                inventories.put(
                    player.getId()
                        .toString(),
                    PlayerInventoryReader.read(entity, metadata));
            }
        }
        return inventories;
    }
}
