package com.jacksonr.gtnhwebui.ingest;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;

public final class LinkResponse {

    private LinkResponse() {}

    public static String message(int httpStatus, String body) {
        if (httpStatus <= 0) {
            return "Web app unreachable.";
        }
        if (body != null && !body.trim()
            .isEmpty()) {
            try {
                JsonElement parsed = new JsonParser().parse(body);
                if (parsed.isJsonObject()) {
                    JsonObject root = parsed.getAsJsonObject();
                    JsonElement ok = root.get("ok");
                    if (ok != null && ok.isJsonPrimitive() && ok.getAsBoolean()) {
                        return "Account linked.";
                    }
                    JsonElement reason = root.get("reason");
                    if (reason != null && reason.isJsonPrimitive()) {
                        String text = reason.getAsString()
                            .trim();
                        if (!text.isEmpty()) {
                            return text;
                        }
                    }
                }
            } catch (RuntimeException ignored) {}
        }
        if (httpStatus >= 200 && httpStatus < 300) {
            return "Account linked.";
        }
        return "Link failed (HTTP " + httpStatus + ").";
    }
}
