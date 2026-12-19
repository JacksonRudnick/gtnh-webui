package com.jacksonr.gtnhwebui.scan;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import java.util.Arrays;
import java.util.Collections;

import org.junit.Test;

public class TeamSelectionTest {

    @Test
    public void usesConfiguredTeamWhenItExists() {
        TeamSelection.Result result = TeamSelection.choose("base", Arrays.asList("base", "other"));

        assertTrue(result.ok());
        assertEquals("base", result.teamId);
        assertNull(result.error);
    }

    @Test
    public void rejectsConfiguredTeamThatDoesNotExist() {
        TeamSelection.Result result = TeamSelection.choose("missing", Arrays.asList("base"));

        assertFalse(result.ok());
        assertEquals("Configured team 'missing' does not exist", result.error);
    }

    @Test
    public void autoSelectsTheOnlyTeamWhenConfigIsBlank() {
        TeamSelection.Result result = TeamSelection.choose("  ", Collections.singletonList("only"));

        assertTrue(result.ok());
        assertEquals("only", result.teamId);
    }

    @Test
    public void rejectsWhenNoTeamsExist() {
        TeamSelection.Result result = TeamSelection.choose("", Collections.<String>emptyList());

        assertFalse(result.ok());
        assertEquals("No ServerUtilities teams exist", result.error);
    }

    @Test
    public void rejectsWhenMultipleTeamsExistAndConfigIsBlank() {
        TeamSelection.Result result = TeamSelection.choose("", Arrays.asList("base", "other"));

        assertFalse(result.ok());
        assertTrue(result.error.startsWith("Multiple ServerUtilities teams exist"));
        assertTrue(result.error.contains("teamId"));
    }
}
