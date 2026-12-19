package com.jacksonr.gtnhwebui.command;

import net.minecraft.block.Block;
import net.minecraft.command.CommandBase;
import net.minecraft.command.CommandException;
import net.minecraft.command.ICommandSender;
import net.minecraft.command.WrongUsageException;
import net.minecraft.entity.player.EntityPlayerMP;
import net.minecraft.tileentity.TileEntity;
import net.minecraft.util.ChatComponentText;
import net.minecraft.util.MovingObjectPosition;
import net.minecraft.util.Vec3;

import com.jacksonr.gtnhwebui.GtnhWebUiMod;
import com.jacksonr.gtnhwebui.reader.ItemCounts;
import com.jacksonr.gtnhwebui.reader.StorageReader;
import com.jacksonr.gtnhwebui.reader.StorageReaders;
import com.jacksonr.gtnhwebui.scan.ContainerIds;
import com.jacksonr.gtnhwebui.scan.StockScanner;

public class StockCommand extends CommandBase {

    private static final double REACH = 5.0D;

    @Override
    public String getCommandName() {
        return "stock";
    }

    @Override
    public String getCommandUsage(ICommandSender sender) {
        return "/stock inspect | /stock status | /stock ignore | /stock rescan | /stock link <code> | /stock me [text]";
    }

    @Override
    public int getRequiredPermissionLevel() {
        return 2;
    }

    @Override
    public boolean canCommandSenderUseCommand(ICommandSender sender) {
        return sender.canCommandSenderUseCommand(0, getCommandName());
    }

    @Override
    public void processCommand(ICommandSender sender, String[] args) {
        if (args.length == 0) {
            throw new WrongUsageException(getCommandUsage(sender));
        }
        if (args[0].equalsIgnoreCase("link")) {
            link(sender, args);
            return;
        }
        if (args[0].equalsIgnoreCase("me")) {
            me(sender, args);
            return;
        }
        if (args.length != 1) {
            throw new WrongUsageException(getCommandUsage(sender));
        }
        if (args[0].equalsIgnoreCase("inspect")) {
            requirePermission(sender);
            inspect(sender);
            return;
        }
        if (args[0].equalsIgnoreCase("status")) {
            requirePermission(sender);
            status(sender);
            return;
        }
        if (args[0].equalsIgnoreCase("ignore")) {
            ignore(sender);
            return;
        }
        if (args[0].equalsIgnoreCase("rescan")) {
            requirePermission(sender);
            StockScanner.instance()
                .requestFullRescan();
            reply(sender, "Full rescan scheduled.");
            return;
        }
        throw new WrongUsageException(getCommandUsage(sender));
    }

    private void link(ICommandSender sender, String[] args) {
        if (args.length != 2) {
            throw new WrongUsageException("/stock link <code>");
        }
        EntityPlayerMP player = getCommandSenderAsPlayer(sender);
        String uuid = player.getUniqueID()
            .toString();
        StockScanner scanner = StockScanner.instance();
        if (!scanner.isTeamMember(uuid)) {
            reply(player, "You are not in the tracked team.");
            return;
        }
        String code = args[1].trim();
        String error = scanner.requestLink(uuid, player.getCommandSenderName(), code);
        if (error != null) {
            reply(player, error);
            return;
        }
        reply(player, "Checking link code...");
    }

    private void me(ICommandSender sender, String[] args) {
        EntityPlayerMP player = getCommandSenderAsPlayer(sender);
        String uuid = player.getUniqueID()
            .toString();
        StockScanner scanner = StockScanner.instance();
        if (!scanner.isTeamMember(uuid)) {
            reply(player, "You are not in the tracked team.");
            return;
        }
        String status = StatusLine.join(args, 1);
        if (StatusLine.tooLong(status)) {
            reply(player, "Status line must be 60 characters or fewer.");
            return;
        }
        scanner.setPlayerStatus(uuid, status);
        if (status.isEmpty()) {
            reply(player, "Status line cleared.");
        } else {
            reply(player, "Status line set.");
        }
    }

    private static void requirePermission(ICommandSender sender) {
        if (!sender.canCommandSenderUseCommand(2, "stock")) {
            throw new CommandException("commands.generic.permission");
        }
    }

    private void status(ICommandSender sender) {
        for (String line : StatusOutput.lines(
            StockScanner.instance()
                .statusModel(),
            System.currentTimeMillis())) {
            reply(sender, line);
        }
    }

    private void ignore(ICommandSender sender) {
        Target target = findTarget(sender);
        if (target == null) {
            return;
        }
        String blockKey = ContainerIds
            .blockId(target.player.worldObj.provider.dimensionId, target.x, target.y, target.z);
        String sharedId;
        try {
            sharedId = target.reader.sharedId(target.te);
        } catch (Exception e) {
            GtnhWebUiMod.LOG.error(
                "Failed to read " + target.te.getClass()
                    .getName(),
                e);
            reply(
                target.player,
                "Failed to read " + target.te.getClass()
                    .getSimpleName() + ".");
            return;
        }
        String id = sharedId != null ? sharedId : blockKey;
        String className = target.te.getClass()
            .getSimpleName();
        String subject = className + " at " + target.x + ", " + target.y + ", " + target.z;
        if (sharedId != null) {
            subject += " (shared " + sharedId + ")";
        }
        StockScanner scanner = StockScanner.instance();
        if (scanner.isIgnored(id)) {
            scanner.setIgnored(id, false);
            reply(target.player, "Tracking " + subject + " again.");
        } else {
            scanner.setIgnored(id, true);
            reply(target.player, "Ignoring " + subject + ".");
        }
    }

    private Target findTarget(ICommandSender sender) {
        EntityPlayerMP player = getCommandSenderAsPlayer(sender);
        MovingObjectPosition hit = rayTrace(player);
        if (hit == null || hit.typeOfHit != MovingObjectPosition.MovingObjectType.BLOCK) {
            reply(player, "No block in sight.");
            return null;
        }

        int x = hit.blockX;
        int y = hit.blockY;
        int z = hit.blockZ;
        Block block = player.worldObj.getBlock(x, y, z);
        TileEntity te = player.worldObj.getTileEntity(x, y, z);
        StorageReader reader = StorageReaders.find(te);
        if (reader == null) {
            String className = te != null ? te.getClass()
                .getName()
                : block.getClass()
                    .getName();
            reply(player, "No reader for " + className);
            return null;
        }
        return new Target(player, x, y, z, te, reader);
    }

    private void inspect(ICommandSender sender) {
        Target target = findTarget(sender);
        if (target == null) {
            return;
        }
        EntityPlayerMP player = target.player;
        int x = target.x;
        int y = target.y;
        int z = target.z;
        TileEntity te = target.te;
        StorageReader reader = target.reader;

        ItemCounts counts = new ItemCounts();
        String sharedId;
        try {
            reader.read(te, counts);
            sharedId = reader.sharedId(te);
        } catch (Exception e) {
            String className = te.getClass()
                .getName();
            GtnhWebUiMod.LOG.error("Failed to read " + className, e);
            String message = e.getMessage();
            if (message == null || message.isEmpty()) {
                message = e.getClass()
                    .getSimpleName();
            }
            reply(player, "Failed to read " + className + ": " + message);
            return;
        }

        for (String line : InspectOutput.lines(
            te.getClass()
                .getSimpleName(),
            x,
            y,
            z,
            sharedId,
            counts.counts())) {
            reply(player, line);
        }
    }

    private static MovingObjectPosition rayTrace(EntityPlayerMP player) {
        Vec3 eyes = Vec3.createVectorHelper(player.posX, player.posY + player.getEyeHeight(), player.posZ);
        Vec3 look = player.getLookVec();
        Vec3 end = eyes.addVector(look.xCoord * REACH, look.yCoord * REACH, look.zCoord * REACH);
        return player.worldObj.rayTraceBlocks(eyes, end, false);
    }

    private static void reply(ICommandSender sender, String message) {
        sender.addChatMessage(new ChatComponentText(message));
    }

    private static final class Target {

        final EntityPlayerMP player;
        final int x;
        final int y;
        final int z;
        final TileEntity te;
        final StorageReader reader;

        Target(EntityPlayerMP player, int x, int y, int z, TileEntity te, StorageReader reader) {
            this.player = player;
            this.x = x;
            this.y = y;
            this.z = z;
            this.te = te;
            this.reader = reader;
        }
    }
}
