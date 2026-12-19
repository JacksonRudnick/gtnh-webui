package com.jacksonr.gtnhwebui.reader;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

import net.minecraft.item.ItemStack;
import net.minecraft.tileentity.TileEntity;

import com.jacksonr.gtnhwebui.GtnhWebUiMod;

import mcp.mobius.betterbarrels.bspace.BSpaceStorageHandler;
import mcp.mobius.betterbarrels.common.blocks.TileEntityBarrel;

public class JabbaReader implements StorageReader {

    private static final Map<String, Method> METHODS = new ConcurrentHashMap<String, Method>();
    private static volatile Field linksField;
    private static volatile boolean canonicalWarningLogged;

    @Override
    public boolean matches(TileEntity te) {
        return te instanceof TileEntityBarrel;
    }

    @Override
    public String type(TileEntity te) {
        return "jabba_barrel";
    }

    @Override
    public String sharedId(TileEntity te) {
        TileEntityBarrel barrel = (TileEntityBarrel) te;
        if (barrel.coreUpgrades == null || !barrel.coreUpgrades.hasEnder) {
            return null;
        }
        return "ender:global:" + canonicalId(barrel);
    }

    @Override
    public void read(TileEntity te, ItemSink out) {
        try {
            // Reflective calls avoid a compile dependency on MineFactoryReloaded, which JABBA's storage interface
            // extends.
            Object storage = call(te, "getStorage");
            if (storage == null) {
                return;
            }
            ItemStack item = (ItemStack) call(storage, "getItem");
            int amount = ((Number) call(storage, "getAmount")).intValue();
            if (item != null && amount > 0) {
                out.add(item, amount);
            }
        } catch (Exception e) {
            throw new RuntimeException("Could not read JABBA barrel", e);
        }
    }

    private static Object call(Object target, String name) throws Exception {
        String key = target.getClass()
            .getName() + "#"
            + name;
        Method method = METHODS.get(key);
        if (method == null) {
            method = target.getClass()
                .getMethod(name);
            method.setAccessible(true);
            METHODS.put(key, method);
        }
        return method.invoke(target);
    }

    /** Linked barrels share one storage under several ids; the lowest id is stable across restarts. */
    private static int canonicalId(TileEntityBarrel barrel) {
        try {
            Field field = linksField;
            if (field == null) {
                field = BSpaceStorageHandler.class.getDeclaredField("links");
                field.setAccessible(true);
                linksField = field;
            }
            return JabbaLinkIds.canonical(barrel.id, field.get(BSpaceStorageHandler.instance()));
        } catch (Exception e) {
            if (!canonicalWarningLogged) {
                canonicalWarningLogged = true;
                GtnhWebUiMod.LOG
                    .warn("Could not resolve linked JABBA barrel ids; falling back to each barrel's own id", e);
            }
            return barrel.id;
        }
    }
}
