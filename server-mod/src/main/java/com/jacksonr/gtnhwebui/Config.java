package com.jacksonr.gtnhwebui;

import java.io.File;

import net.minecraftforge.common.config.Configuration;

public class Config {

    public static boolean scanEnabled = true;
    public static String teamId = "";
    public static int scanIntervalSeconds = 60;
    public static float tickBudgetMs = 1.0F;
    public static String ingestUrl = "";
    public static String ingestToken = "";

    public static void synchronizeConfiguration(File configFile) {
        Configuration configuration = new Configuration(configFile);

        scanEnabled = configuration.getBoolean(
            "scanEnabled",
            Configuration.CATEGORY_GENERAL,
            scanEnabled,
            "Set to false to turn scanning and ingest off without removing the mod.");
        teamId = configuration
            .getString(
                "teamId",
                Configuration.CATEGORY_GENERAL,
                teamId,
                "ServerUtilities team id. Leave blank to select the only team.")
            .trim();
        scanIntervalSeconds = configuration.getInt(
            "scanIntervalSeconds",
            Configuration.CATEGORY_GENERAL,
            scanIntervalSeconds,
            1,
            3600,
            "Seconds between scan rounds.");
        tickBudgetMs = configuration.getFloat(
            "tickBudgetMs",
            Configuration.CATEGORY_GENERAL,
            tickBudgetMs,
            0.1F,
            100.0F,
            "Milliseconds of scan work per server tick.");
        ingestUrl = configuration
            .getString(
                "ingestUrl",
                Configuration.CATEGORY_GENERAL,
                ingestUrl,
                "URL of the ingest endpoint. Leave blank to turn sending off.")
            .trim();
        ingestToken = configuration
            .getString(
                "ingestToken",
                Configuration.CATEGORY_GENERAL,
                ingestToken,
                "Secret token sent in the Authorization Bearer header. Never logged.")
            .trim();

        if (configuration.hasChanged()) {
            configuration.save();
        }
    }
}
