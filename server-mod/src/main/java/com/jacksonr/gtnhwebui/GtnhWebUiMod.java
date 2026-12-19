package com.jacksonr.gtnhwebui;

import net.minecraftforge.common.MinecraftForge;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;

import com.jacksonr.gtnhwebui.command.StockCommand;
import com.jacksonr.gtnhwebui.reader.StorageReaders;
import com.jacksonr.gtnhwebui.scan.ServerUtilitiesClaimListener;
import com.jacksonr.gtnhwebui.scan.StockScanner;

import cpw.mods.fml.common.FMLCommonHandler;
import cpw.mods.fml.common.Loader;
import cpw.mods.fml.common.Mod;
import cpw.mods.fml.common.event.FMLInitializationEvent;
import cpw.mods.fml.common.event.FMLPreInitializationEvent;
import cpw.mods.fml.common.event.FMLServerStartingEvent;
import cpw.mods.fml.common.event.FMLServerStoppingEvent;

@Mod(
    modid = GtnhWebUiMod.MODID,
    name = GtnhWebUiMod.NAME,
    version = Tags.VERSION,
    acceptedMinecraftVersions = "[1.7.10]",
    acceptableRemoteVersions = "*")
public class GtnhWebUiMod {

    public static final String MODID = "gtnhwebui";
    public static final String NAME = "GTNH Web UI";
    public static final Logger LOG = LogManager.getLogger(MODID);

    @Mod.EventHandler
    public void preInit(FMLPreInitializationEvent event) {
        Config.synchronizeConfiguration(event.getSuggestedConfigurationFile());
    }

    @Mod.EventHandler
    public void init(FMLInitializationEvent event) {
        StorageReaders.init();
        MinecraftForge.EVENT_BUS.register(StockScanner.instance());
        if (Loader.isModLoaded("serverutilities")) {
            MinecraftForge.EVENT_BUS.register(new ServerUtilitiesClaimListener());
        }
        FMLCommonHandler.instance()
            .bus()
            .register(StockScanner.instance());
        LOG.info("Loaded {} {}", NAME, Tags.VERSION);
    }

    @Mod.EventHandler
    public void serverStarting(FMLServerStartingEvent event) {
        StockScanner.instance()
            .onServerStarting();
        event.registerServerCommand(new StockCommand());
    }

    @Mod.EventHandler
    public void serverStopping(FMLServerStoppingEvent event) {
        StockScanner.instance()
            .onServerStopping();
    }
}
