package com.jacksonr.gtnhwebui.scan;

import java.util.List;

interface ClaimSource {

    boolean universeReady();

    boolean claimsActive();

    boolean hasTeam(String teamId);

    List<String> teamIds();

    List<ChunkRef> claimedChunks(String teamId);

    int onlineMembers(String teamId);
}
