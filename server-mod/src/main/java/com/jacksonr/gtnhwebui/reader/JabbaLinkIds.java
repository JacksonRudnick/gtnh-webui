package com.jacksonr.gtnhwebui.reader;

import java.util.Map;

final class JabbaLinkIds {

    private JabbaLinkIds() {}

    static int canonical(int ownId, Object linksValue) {
        if (!(linksValue instanceof Map)) {
            throw new IllegalArgumentException("BSpaceStorageHandler.links is not a map");
        }
        Object group = ((Map<?, ?>) linksValue).get(ownId);
        if (group == null) {
            return ownId;
        }
        if (!(group instanceof Iterable)) {
            throw new IllegalArgumentException("BSpaceStorageHandler.links group is not iterable");
        }
        int id = ownId;
        for (Object member : (Iterable<?>) group) {
            if (member instanceof Integer) {
                id = Math.min(id, (Integer) member);
            }
        }
        return id;
    }
}
