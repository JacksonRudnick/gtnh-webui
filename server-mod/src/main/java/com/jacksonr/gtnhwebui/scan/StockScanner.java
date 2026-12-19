package com.jacksonr.gtnhwebui.scan;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashSet;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.concurrent.ConcurrentLinkedQueue;

import net.minecraft.entity.player.EntityPlayerMP;
import net.minecraft.inventory.IInventory;
import net.minecraft.server.MinecraftServer;
import net.minecraft.tileentity.TileEntity;
import net.minecraft.util.ChatComponentText;
import net.minecraft.world.ChunkPosition;
import net.minecraft.world.World;
import net.minecraft.world.chunk.Chunk;
import net.minecraftforge.common.DimensionManager;
import net.minecraftforge.event.world.ChunkEvent;

import com.jacksonr.gtnhwebui.Config;
import com.jacksonr.gtnhwebui.GtnhWebUiMod;
import com.jacksonr.gtnhwebui.command.StatusModel;
import com.jacksonr.gtnhwebui.data.ItemMetadata;
import com.jacksonr.gtnhwebui.data.StockWorldData;
import com.jacksonr.gtnhwebui.data.TeamMember;
import com.jacksonr.gtnhwebui.ingest.HttpIngestTransport;
import com.jacksonr.gtnhwebui.ingest.IngestProtocol;
import com.jacksonr.gtnhwebui.ingest.IngestSnapshot;
import com.jacksonr.gtnhwebui.ingest.IngestStatus;
import com.jacksonr.gtnhwebui.ingest.IngestUrls;
import com.jacksonr.gtnhwebui.ingest.IngestWorker;
import com.jacksonr.gtnhwebui.ingest.LinkClient;
import com.jacksonr.gtnhwebui.reader.ItemCounts;
import com.jacksonr.gtnhwebui.reader.PlayerInventoryReader;
import com.jacksonr.gtnhwebui.reader.StorageReader;
import com.jacksonr.gtnhwebui.reader.StorageReaders;

import cpw.mods.fml.common.Loader;
import cpw.mods.fml.common.eventhandler.SubscribeEvent;
import cpw.mods.fml.common.gameevent.TickEvent;

public final class StockScanner {

    private static final StockScanner INSTANCE = new StockScanner();

    public static StockScanner instance() {
        return INSTANCE;
    }

    private final FailedBlocks failedBlocks = new FailedBlocks();
    private final ArrayDeque<ChunkRef> queue = new ArrayDeque<ChunkRef>();
    private final Set<String> claimedChunkKeys = new HashSet<String>();
    private final RoundState roundState = new RoundState();
    private final UnsupportedReports unsupportedReports = new UnsupportedReports();
    private final Map<String, ItemMetadata> itemMetadata = new LinkedHashMap<String, ItemMetadata>();
    private final Map<String, String> playerStatus = new LinkedHashMap<String, String>();
    private final Map<String, Long> playerStatusRevisions = new LinkedHashMap<String, Long>();
    private final PendingLinks pendingLinks = new PendingLinks();
    private final ConcurrentLinkedQueue<LinkResult> linkResults = new ConcurrentLinkedQueue<LinkResult>();
    private CarriedState carried = new CarriedState();
    private boolean pendingRebase;

    private ScanStore store = new ScanStore();
    private StockWorldData worldData;
    private IngestWorker ingestWorker;
    private ClaimSource claimSource;
    private String teamId;
    private boolean disabled;
    private String disabledReason;
    private boolean initialized;
    private boolean scanning;
    private boolean roundDue = true;
    private long nextRoundAtNanos;
    private long roundStartNanos;
    private long roundWorkNanos;
    private int chunksTotal;
    private int chunksProcessed;
    private Long lastRoundEpochMillis;
    private double lastScanWorkMs;
    private double lastRoundDurationMs;

    private StockScanner() {}

    public void onServerStarting() {
        store = new ScanStore();
        worldData = null;
        failedBlocks.clearAll();
        queue.clear();
        roundState.clear();
        unsupportedReports.clear();
        claimedChunkKeys.clear();
        teamId = null;
        disabled = false;
        disabledReason = null;
        initialized = false;
        scanning = false;
        roundDue = true;
        nextRoundAtNanos = 0L;
        lastRoundEpochMillis = null;
        lastScanWorkMs = 0.0D;
        lastRoundDurationMs = 0.0D;
        chunksTotal = 0;
        chunksProcessed = 0;
        itemMetadata.clear();
        playerStatus.clear();
        playerStatusRevisions.clear();
        pendingLinks.clear();
        linkResults.clear();
        carried = new CarriedState();
        pendingRebase = false;
        ingestWorker = null;
        if (!Config.scanEnabled) {
            disabled = true;
            disabledReason = "Scanning is disabled in config (scanEnabled=false)";
            claimSource = null;
            GtnhWebUiMod.LOG.info("Stock scanning disabled: scanEnabled is false");
            return;
        }
        if (Loader.isModLoaded("serverutilities")) {
            claimSource = new ServerUtilitiesClaimSource();
        } else {
            claimSource = null;
            disable("ServerUtilities is not loaded");
        }
        startIngest();
    }

    private void startIngest() {
        if (Config.ingestUrl.isEmpty()) {
            GtnhWebUiMod.LOG.info("Stock ingest disabled: ingestUrl is blank");
            return;
        }
        if (Config.ingestToken.isEmpty()) {
            GtnhWebUiMod.LOG.error("Stock ingest disabled: ingestToken is blank");
            return;
        }
        IngestProtocol protocol = new IngestProtocol(String.format(Locale.ROOT, "%04x", new Random().nextInt(0x10000)));
        ingestWorker = new IngestWorker(protocol, new HttpIngestTransport(Config.ingestUrl, Config.ingestToken));
        ingestWorker.start();
    }

    public void onServerStopping() {
        if (initialized && claimSource != null && worldData != null) {
            updateCarried();
            persistCarried();
        }
        if (ingestWorker != null) {
            ingestWorker.stop();
            ingestWorker = null;
        }
        claimSource = null;
        worldData = null;
        initialized = false;
        scanning = false;
        queue.clear();
        roundState.clear();
        claimedChunkKeys.clear();
    }

    private void disable(String reason) {
        if (!disabled) {
            disabled = true;
            disabledReason = reason;
            GtnhWebUiMod.LOG.error("Stock scanning disabled: {}", reason);
        }
    }

    private void ensureStoreLoaded() {
        if (worldData != null) {
            return;
        }
        worldData = StockWorldData.get();
        store.restore(worldData.containers(), worldData.ignoredIds());
        itemMetadata.clear();
        itemMetadata.putAll(worldData.itemMetadata());
        carried = new CarriedState();
        carried.restore(worldData.carriedPlayers());
    }

    private void persistAll() {
        if (worldData == null) {
            return;
        }
        worldData.setContainers(store.snapshot());
        worldData.setIgnoredIds(store.ignoredIds());
        worldData.setItemMetadata(itemMetadata);
    }

    private void persistCarried() {
        if (worldData == null) {
            return;
        }
        worldData.setCarriedPlayers(carried.snapshot());
    }

    private void persistChanged(Set<String> changedIds) {
        if (worldData == null) {
            return;
        }
        for (String id : changedIds) {
            ContainerContents record = store.container(id);
            if (record == null) {
                worldData.removeContainer(id);
            } else {
                worldData.putContainer(record);
            }
        }
        worldData.setItemMetadata(itemMetadata);
    }

    private boolean ensureReady() {
        if (disabled) {
            return false;
        }
        if (initialized) {
            return true;
        }
        if (claimSource == null || !claimSource.universeReady()) {
            return false;
        }
        if (!claimSource.claimsActive()) {
            disable("Chunk claiming is disabled");
            return false;
        }
        TeamSelection.Result choice = TeamSelection.choose(Config.teamId, claimSource.teamIds());
        if (!choice.ok()) {
            disable(choice.error);
            return false;
        }
        teamId = choice.teamId;
        initialized = true;
        for (ChunkRef ref : claimSource.claimedChunks(teamId)) {
            claimedChunkKeys.add(ref.key());
        }
        GtnhWebUiMod.LOG.info("Stock scanning ServerUtilities team '{}'", teamId);
        return true;
    }

    public boolean isTrackedTeam(String candidateTeamId) {
        return initialized && teamId != null && teamId.equals(candidateTeamId);
    }

    @SubscribeEvent
    public void onServerTick(TickEvent.ServerTickEvent event) {
        if (event.phase != TickEvent.Phase.START) {
            return;
        }
        deliverLinkResults();
        if (disabled || !ensureReady()) {
            return;
        }
        ensureStoreLoaded();
        long now = System.nanoTime();
        if (scanning) {
            long budgetNanos = Math.max(1L, (long) (Config.tickBudgetMs * 1_000_000.0D));
            long tickStart = System.nanoTime();
            while (!queue.isEmpty()) {
                if (System.nanoTime() - tickStart >= budgetNanos) {
                    break;
                }
                processNextChunk();
            }
            if (queue.isEmpty()) {
                finishRound();
            }
        } else if (roundDue || now >= nextRoundAtNanos) {
            startRound(now);
        }
    }

    @SubscribeEvent
    public void onChunkUnload(ChunkEvent.Unload event) {
        if (event.world == null || event.world.isRemote) {
            return;
        }
        Chunk chunk = event.getChunk();
        if (chunk == null) {
            return;
        }
        String chunkKey = ContainerIds.chunkKey(event.world.provider.dimensionId, chunk.xPosition, chunk.zPosition);
        if (!claimedChunkKeys.contains(chunkKey)) {
            return;
        }
        ensureStoreLoaded();
        Set<String> unreadable = new HashSet<String>();
        Map<String, String> unsupported = new LinkedHashMap<String, String>();
        Map<String, ContainerContents> records = readChunk(event.world, chunk, chunkKey, unreadable, unsupported);
        unsupportedReports.recordChunk(chunkKey, unsupported);
        Set<String> changed = store.reconcileChunkUnload(chunkKey, records, unreadable);
        roundState.dropChunk(chunkKey, records);
        removeQueuedChunk(chunkKey);
        persistChanged(changed);
    }

    public void onChunkClaimed(int dim, int chunkX, int chunkZ) {
        ensureStoreLoaded();
        pendingRebase = true;
        String chunkKey = ContainerIds.chunkKey(dim, chunkX, chunkZ);
        claimedChunkKeys.add(chunkKey);
        unsupportedReports.removeChunk(chunkKey);
        roundDue = true;
    }

    public void onChunkUnclaimed(int dim, int chunkX, int chunkZ) {
        ensureStoreLoaded();
        pendingRebase = true;
        String chunkKey = ContainerIds.chunkKey(dim, chunkX, chunkZ);
        claimedChunkKeys.remove(chunkKey);
        unsupportedReports.removeChunk(chunkKey);
        removeQueuedChunk(chunkKey);
        roundState.dropChunk(chunkKey, Collections.<String, ContainerContents>emptyMap());
        Set<String> changed = store.onChunkUnclaimed(chunkKey);
        persistChanged(changed);
    }

    public boolean isIgnored(String id) {
        ensureStoreLoaded();
        return store.isIgnored(id);
    }

    public boolean setIgnored(String id, boolean ignored) {
        ensureStoreLoaded();
        if (ignored) {
            if (!store.ignore(id)) {
                return false;
            }
            pendingRebase = true;
            worldData.removeContainer(id);
            worldData.setIgnoredIds(store.ignoredIds());
            return true;
        }
        if (!store.unignore(id)) {
            return false;
        }
        pendingRebase = true;
        worldData.setIgnoredIds(store.ignoredIds());
        roundDue = true;
        return true;
    }

    public void onTeamMemberJoined(String uuid) {
        if (!initialized) {
            return;
        }
        ensureStoreLoaded();
        if (carried.observeMember(uuid)) {
            pendingRebase = true;
            persistCarried();
        }
    }

    public void onTeamMemberLeft(String uuid) {
        if (!initialized) {
            return;
        }
        ensureStoreLoaded();
        pendingRebase = true;
        if (carried.removePlayer(uuid)) {
            persistCarried();
        }
    }

    public void onMemberLoggedOut(String uuid, EntityPlayerMP player) {
        if (!initialized || player == null) {
            return;
        }
        ensureStoreLoaded();
        Map<String, Long> items = PlayerInventoryReader.read(player, itemMetadata);
        boolean changed = carried.putPlayer(uuid, items);
        if (changed) {
            persistCarried();
        }
        worldData.setItemMetadata(itemMetadata);
    }

    private void updateCarried() {
        if (claimSource == null || teamId == null || !claimSource.universeReady()) {
            return;
        }
        List<String> ids = claimSource.memberIds(teamId);
        Set<String> current = new HashSet<String>(ids);
        for (String id : ids) {
            if (carried.observeMember(id)) {
                pendingRebase = true;
            }
        }
        if (carried.keepMembers(current)) {
            pendingRebase = true;
        }
        Map<String, Map<String, Long>> online = claimSource.onlineInventories(teamId, itemMetadata);
        for (Map.Entry<String, Map<String, Long>> entry : online.entrySet()) {
            carried.putPlayer(entry.getKey(), entry.getValue());
        }
        worldData.setItemMetadata(itemMetadata);
        persistCarried();
    }

    private void removeQueuedChunk(String chunkKey) {
        Iterator<ChunkRef> iterator = queue.iterator();
        while (iterator.hasNext()) {
            if (iterator.next()
                .key()
                .equals(chunkKey)) {
                iterator.remove();
            }
        }
    }

    private void startRound(long now) {
        if (!claimSource.claimsActive()) {
            disable("Chunk claiming is disabled");
            return;
        }
        if (!claimSource.hasTeam(teamId)) {
            disable("ServerUtilities team '" + teamId + "' no longer exists");
            return;
        }
        roundDue = false;
        queue.clear();
        roundState.clear();
        claimedChunkKeys.clear();
        chunksProcessed = 0;
        chunksTotal = 0;
        roundStartNanos = now;
        roundWorkNanos = 0L;

        List<ChunkRef> refs = new ArrayList<ChunkRef>(claimSource.claimedChunks(teamId));
        Collections.sort(refs, new Comparator<ChunkRef>() {

            @Override
            public int compare(ChunkRef a, ChunkRef b) {
                if (a.dim != b.dim) {
                    return Integer.compare(a.dim, b.dim);
                }
                if (a.chunkX != b.chunkX) {
                    return Integer.compare(a.chunkX, b.chunkX);
                }
                return Integer.compare(a.chunkZ, b.chunkZ);
            }
        });
        for (ChunkRef ref : refs) {
            claimedChunkKeys.add(ref.key());
        }
        for (ChunkRef ref : refs) {
            World world = DimensionManager.getWorld(ref.dim);
            if (world == null) {
                continue;
            }
            if (!world.getChunkProvider()
                .chunkExists(ref.chunkX, ref.chunkZ)) {
                continue;
            }
            queue.add(ref);
        }

        chunksTotal = queue.size();
        scanning = true;
        if (queue.isEmpty()) {
            finishRound();
        }
    }

    private void processNextChunk() {
        ChunkRef ref = queue.poll();
        if (ref == null) {
            return;
        }
        chunksProcessed++;
        long chunkStart = System.nanoTime();
        try {
            String chunkKey = ref.key();
            if (!claimedChunkKeys.contains(chunkKey)) {
                return;
            }
            World world = DimensionManager.getWorld(ref.dim);
            if (world == null) {
                return;
            }
            if (!world.getChunkProvider()
                .chunkExists(ref.chunkX, ref.chunkZ)) {
                return;
            }
            Chunk chunk = world.getChunkFromChunkCoords(ref.chunkX, ref.chunkZ);
            Set<String> unreadable = new HashSet<String>();
            Map<String, String> unsupported = new LinkedHashMap<String, String>();
            Map<String, ContainerContents> records = readChunk(world, chunk, chunkKey, unreadable, unsupported);
            unsupportedReports.recordChunk(chunkKey, unsupported);
            roundState.addChunk(chunkKey, records, unreadable);
        } finally {
            roundWorkNanos += System.nanoTime() - chunkStart;
        }
    }

    private Map<String, ContainerContents> readChunk(World world, Chunk chunk, String chunkKey,
        Set<String> unreadableIds, Map<String, String> unsupported) {
        Map<String, ContainerContents> records = new LinkedHashMap<String, ContainerContents>();
        int dim = world.provider.dimensionId;
        for (Map.Entry<ChunkPosition, TileEntity> entry : chunk.chunkTileEntityMap.entrySet()) {
            ContainerContents record = readContainer(
                world,
                dim,
                chunk.xPosition,
                chunk.zPosition,
                entry.getKey(),
                entry.getValue(),
                chunkKey,
                unreadableIds,
                unsupported);
            if (record == null) {
                continue;
            }
            ContainerContents existing = records.get(record.id);
            if (existing == null) {
                records.put(record.id, record);
            } else if (record.locationForChunk(chunkKey)
                .compareTo(existing.locationForChunk(chunkKey)) < 0) {
                    Map<String, String> locations = new LinkedHashMap<String, String>(existing.locations);
                    locations.put(chunkKey, record.locationForChunk(chunkKey));
                    records.put(
                        record.id,
                        new ContainerContents(
                            existing.id,
                            existing.type,
                            existing.items,
                            existing.chunks,
                            locations,
                            existing.loaded));
                }
        }
        return records;
    }

    private ContainerContents readContainer(World world, int dim, int chunkX, int chunkZ, ChunkPosition position,
        TileEntity te, String chunkKey, Set<String> unreadableIds, Map<String, String> unsupported) {
        if (te == null) {
            return null;
        }
        int x = chunkX * 16 + position.chunkPosX;
        int y = position.chunkPosY;
        int z = chunkZ * 16 + position.chunkPosZ;
        String blockKey = ContainerIds.blockId(dim, x, y, z);
        StorageReader reader = StorageReaders.find(te);
        if (reader == null) {
            if (UnsupportedStorage.shouldReport(te instanceof IInventory, false)) {
                unsupported.put(
                    blockKey,
                    te.getClass()
                        .getName());
            }
            return null;
        }
        String signature = te.getClass()
            .getName() + "|"
            + world.getBlock(x, y, z)
                .getClass()
                .getName()
            + "|"
            + world.getBlockMetadata(x, y, z);
        if (failedBlocks.shouldSkip(blockKey, signature)) {
            unreadableIds.add(failedBlocks.failedContainerId(blockKey));
            return null;
        }

        ItemCounts counts = new ItemCounts(itemMetadata);
        String id = blockKey;
        try {
            String sharedId = reader.sharedId(te);
            id = sharedId != null ? sharedId : blockKey;
            if (store.isIgnored(id)) {
                return null;
            }
            reader.read(te, counts);
        } catch (Exception e) {
            failedBlocks.recordFailure(blockKey, signature, id);
            unreadableIds.add(id);
            GtnhWebUiMod.LOG.error(
                "Failed to scan " + te.getClass()
                    .getName() + " at " + blockKey,
                e);
            return null;
        }
        Map<String, String> locations = new LinkedHashMap<String, String>();
        locations.put(chunkKey, blockKey);
        return new ContainerContents(id, reader.type(te), counts.counts(), locations, true);
    }

    public boolean isTeamMember(String uuid) {
        if (disabled || uuid == null) {
            return false;
        }
        if (!ensureReady()) {
            return false;
        }
        return claimSource != null && teamId != null
            && claimSource.memberIds(teamId)
                .contains(uuid);
    }

    public void setPlayerStatus(String uuid, String status) {
        if (uuid != null) {
            playerStatus.put(uuid, status == null ? "" : status);
            Long previous = playerStatusRevisions.get(uuid);
            long next = previous == null ? 1L : previous.longValue() + 1L;
            playerStatusRevisions.put(uuid, Long.valueOf(next));
        }
    }

    public String requestLink(final String uuid, final String name, final String code) {
        if (Config.ingestUrl.isEmpty() || Config.ingestToken.isEmpty()) {
            return "Linking is disabled.";
        }
        if (!pendingLinks.tryStart(uuid)) {
            return "A link request is already in progress.";
        }
        final String url = IngestUrls.sibling(Config.ingestUrl, "link");
        final String token = Config.ingestToken;
        Thread thread = new Thread(new Runnable() {

            @Override
            public void run() {
                try {
                    LinkClient.Result result = LinkClient.post(url, token, code, uuid, name);
                    linkResults.add(new LinkResult(uuid, result.message()));
                } finally {
                    pendingLinks.finish(uuid);
                }
            }
        }, "gtnhwebui-link");
        thread.setDaemon(true);
        thread.start();
        return null;
    }

    private void deliverLinkResults() {
        LinkResult result = linkResults.poll();
        if (result == null) {
            return;
        }
        MinecraftServer server = MinecraftServer.getServer();
        if (server == null) {
            return;
        }
        while (result != null) {
            for (Object object : server.getConfigurationManager().playerEntityList) {
                if (object instanceof EntityPlayerMP) {
                    EntityPlayerMP player = (EntityPlayerMP) object;
                    if (player.getUniqueID()
                        .toString()
                        .equals(result.uuid)) {
                        player.addChatMessage(new ChatComponentText(result.message));
                        break;
                    }
                }
            }
            result = linkResults.poll();
        }
    }

    public void requestFullRescan() {
        if (ingestWorker != null) {
            ingestWorker.requestFull();
        }
        roundDue = true;
    }

    private void finishRound() {
        long now = System.nanoTime();
        lastRoundDurationMs = (now - roundStartNanos) / 1_000_000.0D;
        lastScanWorkMs = roundWorkNanos / 1_000_000.0D;
        roundState.finishInto(store, claimedChunkKeys);
        Map<String, String> unsupported = unsupportedReports.snapshot(claimedChunkKeys);
        long nowMillis = System.currentTimeMillis();
        lastRoundEpochMillis = Long.valueOf(nowMillis);
        updateCarried();
        persistAll();
        if (ingestWorker != null) {
            boolean rebase = pendingRebase;
            pendingRebase = false;
            List<TeamMember> players = claimSource != null && teamId != null ? claimSource.teamMembers(teamId)
                : Collections.<TeamMember>emptyList();
            IngestSnapshot snapshot = new IngestSnapshot(
                store.snapshot(),
                new LinkedHashMap<String, ItemMetadata>(itemMetadata),
                store.pendingRemovals(),
                carried.totals(),
                rebase,
                claimSource != null ? claimSource.onlineMembers(teamId) : 0,
                nowMillis,
                unsupported,
                players,
                new LinkedHashMap<String, String>(playerStatus),
                new LinkedHashMap<String, Long>(playerStatusRevisions));
            ingestWorker.submit(snapshot);
        }
        scanning = false;
        queue.clear();
        roundState.clear();
        nextRoundAtNanos = now + Math.max(1, Config.scanIntervalSeconds) * 1_000_000_000L;
    }

    public StatusModel statusModel() {
        StatusModel model = new StatusModel();
        model.ingest = ingestWorker != null ? ingestWorker.status() : IngestStatus.off();
        if (disabled) {
            model.disabled = true;
            model.disabledReason = disabledReason;
            return model;
        }
        model.scanning = scanning;
        model.chunksProcessed = chunksProcessed;
        model.chunksTotal = chunksTotal;
        model.lastRoundEpochMillis = lastRoundEpochMillis;
        model.scanWorkMs = lastScanWorkMs;
        model.roundDurationMs = lastRoundDurationMs;
        model.loadedContainers = store.loadedContainerCount();
        model.unloadedContainers = store.unloadedContainerCount();
        model.droppedUnclaimed = store.droppedUnclaimed();
        model.items = store.itemTotals();
        return model;
    }
}
