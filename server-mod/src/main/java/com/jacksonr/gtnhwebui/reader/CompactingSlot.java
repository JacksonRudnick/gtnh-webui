package com.jacksonr.gtnhwebui.reader;

final class CompactingSlot {

    private CompactingSlot() {}

    static int choose(boolean secondEnabled, boolean secondPopulated, boolean firstEnabled) {
        if (secondEnabled && secondPopulated) {
            return 1;
        }
        if (firstEnabled) {
            return 0;
        }
        return -1;
    }
}
