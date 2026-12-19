package com.jacksonr.gtnhwebui.data;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

public final class ItemMetadata {

    public final String key;
    public final String name;
    public final List<String> ore;

    public ItemMetadata(String key, String name, List<String> ore) {
        this.key = key;
        this.name = name == null ? "" : name;
        this.ore = Collections
            .unmodifiableList(new ArrayList<String>(ore == null ? Collections.<String>emptyList() : ore));
    }

    @Override
    public boolean equals(Object other) {
        if (this == other) {
            return true;
        }
        if (!(other instanceof ItemMetadata)) {
            return false;
        }
        ItemMetadata that = (ItemMetadata) other;
        return key.equals(that.key) && name.equals(that.name) && ore.equals(that.ore);
    }

    @Override
    public int hashCode() {
        return key.hashCode();
    }
}
