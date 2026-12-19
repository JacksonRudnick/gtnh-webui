package com.jacksonr.gtnhwebui.data;

public final class TeamMember {

    public final String uuid;
    public final String name;
    public final boolean online;

    public TeamMember(String uuid, String name, boolean online) {
        this.uuid = uuid == null ? "" : uuid;
        this.name = name == null ? "" : name;
        this.online = online;
    }
}
