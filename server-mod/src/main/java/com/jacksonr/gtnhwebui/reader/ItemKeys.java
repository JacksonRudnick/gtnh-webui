package com.jacksonr.gtnhwebui.reader;

import net.minecraft.item.Item;
import net.minecraft.item.ItemStack;

import cpw.mods.fml.common.registry.GameData;

public final class ItemKeys {

    private ItemKeys() {}

    /** Registry name plus damage, with damage dropped for items that wear out. */
    public static String of(ItemStack stack) {
        if (stack.getItem() == null) {
            return format(null, 0, 0, false);
        }
        String registryName = GameData.getItemRegistry()
            .getNameForObject(stack.getItem());
        int numericId = Item.getIdFromItem(stack.getItem());
        boolean damageable = stack.getMaxDamage() > 0;
        return format(registryName, numericId, stack.getItemDamage(), damageable);
    }

    static String format(String registryName, int numericId, int damage, boolean damageable) {
        String base = registryName != null ? registryName : "unknown:" + numericId;
        return damageable ? base : base + ":" + damage;
    }
}
