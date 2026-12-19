package com.jacksonr.gtnhwebui.scan;

import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.List;

public final class TeamSelection {

    public static final class Result {

        public final String teamId;
        public final String error;

        private Result(String teamId, String error) {
            this.teamId = teamId;
            this.error = error;
        }

        public boolean ok() {
            return teamId != null;
        }
    }

    private TeamSelection() {}

    public static Result choose(String configuredTeamId, Collection<String> availableTeamIds) {
        String configured = configuredTeamId == null ? "" : configuredTeamId.trim();
        if (!configured.isEmpty()) {
            if (availableTeamIds.contains(configured)) {
                return new Result(configured, null);
            }
            return new Result(null, "Configured team '" + configured + "' does not exist");
        }
        if (availableTeamIds.isEmpty()) {
            return new Result(null, "No ServerUtilities teams exist");
        }
        if (availableTeamIds.size() == 1) {
            return new Result(
                availableTeamIds.iterator()
                    .next(),
                null);
        }
        List<String> sorted = new ArrayList<String>(availableTeamIds);
        Collections.sort(sorted);
        return new Result(null, "Multiple ServerUtilities teams exist " + sorted + "; set teamId in config");
    }
}
