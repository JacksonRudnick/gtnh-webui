package com.jacksonr.gtnhwebui.reader;

import net.minecraft.item.ItemStack;

public interface ItemSink {

    void add(ItemStack stack, long count);
}
