package com.jacksonr.gtnhwebui.command;

public final class StatusLine {

    public static final int MAX_CHARS = 60;

    private StatusLine() {}

    public static String join(String[] args, int start) {
        StringBuilder builder = new StringBuilder();
        for (int i = start; i < args.length; i++) {
            if (i > start) {
                builder.append(' ');
            }
            builder.append(args[i]);
        }
        return builder.toString()
            .trim();
    }

    public static boolean tooLong(String status) {
        return status != null && status.codePointCount(0, status.length()) > MAX_CHARS;
    }
}
