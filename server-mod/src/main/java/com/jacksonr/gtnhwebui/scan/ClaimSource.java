package com.jacksonr.gtnhwebui.scan;

import java.util.List;
import java.util.Map;

import com.jacksonr.gtnhwebui.data.ItemMetadata;
import com.jacksonr.gtnhwebui.data.TeamMember;

interface ClaimSource {

    boolean universeReady();

    boolean claimsActive();

    boolean hasTeam(String teamId);

    List<String> teamIds();

    List<ChunkRef> claimedChunks(String teamId);

    int onlineMembers(String teamId);

    List<String> memberIds(String teamId);

    List<TeamMember> teamMembers(String teamId);

    Map<String, Map<String, Long>> onlineInventories(String teamId, Map<String, ItemMetadata> metadata);
}
