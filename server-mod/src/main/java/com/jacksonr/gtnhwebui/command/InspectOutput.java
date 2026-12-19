package com.jacksonr.gtnhwebui.command;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

public final class InspectOutput {

    private InspectOutput() {}

    public static List<String> lines(String typeName, int x, int y, int z, String sharedId, Map<String, Long> counts) {
        long total = 0;
        for (Long count : counts.values()) {
            total += count.longValue();
        }

        StringBuilder header = new StringBuilder();
        header.append("Inspected ")
            .append(typeName)
            .append(" at ")
            .append(x)
            .append(", ")
            .append(y)
            .append(", ")
            .append(z);
        if (sharedId != null) {
            header.append(" sharedId=")
                .append(sharedId);
        }
        header.append(": total ")
            .append(total)
            .append(" items");

        List<String> lines = new ArrayList<String>();
        lines.add(header.toString());
        for (Map.Entry<String, Long> entry : counts.entrySet()) {
            lines.add("  " + entry.getKey() + " x " + entry.getValue());
        }
        return lines;
    }
}
