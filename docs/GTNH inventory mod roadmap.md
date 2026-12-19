# GTNH inventory mod roadmap

Dec 17, 2026 · @Jackson

The mod gets built in ten small stages, and each one ends with something you can see working in the game. Aim to have stages 0 to 4 done when the server starts on December 26.

*Diagram: Search works by server start; usage comes right after (Mod roadmap: seven stages in three phases, each phase with a finish line)*

Don’t start a stage until the one before it passes its check. The [inventory tracker spec](https://claude.ai/artifact/1iktX5mP6b33CCB6mYranL) has the full rules; this page is the order to build them in.

The drawing covers stages 0 to 6. Stages 7 to 9 add the team dashboard after launch: players, tasks and quests.

## Stage 0: Setup

An empty mod loads on a real 2.9.3 server, and a player without the mod can join. This sounds trivial, but build problems are easier to fix with no code of your own in the way.

- [x] Download the template’s [starter.zip](https://github.com/GTNewHorizons/ExampleMod1.7.10/releases/download/master-packages/starter.zip). The template’s README warns against cloning the repo itself.
- [x] Install JDK 25, the version the template is set to.
- [x] Fill in `modName`, `modId` and `modGroup` in `gradle.properties`, then rename the example package to match.
- [x] Run `./gradlew setupDecompWorkspace`, then `./gradlew build`.
- [x] Delete the client proxy. This mod has no client side.
- [x] Add `acceptableRemoteVersions = "*"` to `@Mod`.
- [x] Set up a separate 2.9.3 test server. Never test on the real world.

Add the mods you read from in `dependencies.gradle`, using the versions 2.9.3 ships:

```groovy
def v = [
    "ServerUtilities:2.5.12",
    "StorageDrawers:2.2.31-GTNH",
    "Jabba:1.5.25",
    "ironchest:6.1.13",
]
v.each {
    compileOnly("com.github.GTNewHorizons:${it}:dev") { transitive = false }
}
```

Leave GregTech, Ender Storage and AE2 out until stage 6.

**Check:** the server log shows your mod loading, and a friend with the normal 2.9.3 client can join.

## Stage 1: Read one block

`/stock inspect` prints what is inside the block you are looking at. This is the riskiest stage, because it proves the other mods’ code works the way their source suggests.

Give every storage type its own small reader behind one interface:

```java
interface StorageReader {
    boolean matches(TileEntity te);
    /** Same value for two blocks that share contents, otherwise null. */
    String sharedId(TileEntity te);
    void read(TileEntity te, ItemSink out);
}
```

- [x] Register `/stock` in `serverStarting`. Keep it to operators for now.
- [x] Find the targeted block with a ray trace from the player’s eyes.
- [x] Write the vanilla and Iron Chests reader using `IInventory`.
- [x] Write the JABBA reader. Set a shared ID when `coreUpgrades.hasEnder` is true.
- [x] Write the drawer reader, and the special case for compacting drawers.
- [x] Return nothing for drawer controllers and slaves.
- [x] Build the item key: registry name plus damage, with damage dropped for items that wear out.
- [x] For a block with no reader, print its class name. You will need this later.

**Check:** these all print the right number: a half-full double chest, a barrel with over 1,000 items, a 2x2 drawer, and a compacting drawer holding 9 ingots.

## Stage 2: Scan the claims

`/stock status` shows the base’s item totals, the number of containers, and how long the scan took.

- [x] Look up the team named in the config with `Universe.get().getTeam(id)`.
- [x] Get its chunks from `ClaimedChunks.instance.getTeamChunks(team, OptionalInt.empty())`.
- [x] On each server tick, take chunks from a queue until 1 ms is used up. Finish the chunk you are on.
- [x] Read `chunk.chunkTileEntityMap` and pass each entry to the first reader that matches.
- [x] Start a new round every 60 seconds, but never while one is still running.
- [x] Catch errors per block. One broken block should log once and be skipped, not stop the scan.

**Don’t load anything by accident.** `DimensionManager.getWorld(dim)` returns null for an unloaded dimension, so skip it. For chunks, call `chunkExists(x, z)` first, because `getChunkFromChunkCoords` will load a missing one.

**Check:** fill a test base with a known set of items and compare the totals by hand. Then claim and unclaim a chunk and see the totals change by the right amount.

## Stage 3: Remember

Totals stay right when chunks unload and when the server restarts.

- [x] Keep a map of container ID to its last contents.
- [x] In `ChunkEvent.Unload`, read the chunk one last time before it goes.
- [x] Save the map with the world using `WorldSavedData` on the overworld, and call `markDirty()` after changes.
- [x] When a loaded chunk no longer has a container you knew about, remove it with the reason `broken`.
- [x] On `ChunkModifiedEvent.Unclaimed`, remove that chunk’s containers with the reason `unclaimed`.
- [x] Add `/stock ignore` for any player, toggling the container you are looking at, and save the ignored IDs. Ignoring a shared container hides it as a whole.

**Check:** walk far enough away to unload the base, then restart the server without going back. The totals must not change.

## Stage 4: Send

Each round’s changes reach another program as JSON, in the format from the spec.

- [x] Start with a throwaway receiver: `webui/receiver.py` prints each request method, URL, headers and JSON body, then answers `200`. It runs as the `gtnh-webui` service from `docker-compose.example.yml` using `webui/Dockerfile` on port 8787. Don’t wait for the real web app.
- [x] When a round ends, hand a finished, read-only copy to one background thread. That thread must never touch the world.
- [x] Set short connect and read timeouts, such as 3 seconds.
- [x] Send a full round first in each session, and again whenever the receiver answers `409`.
- [x] If a send fails, drop it and send a full round next time. Don’t queue old rounds.
- [x] Keep the URL and token in the config file. Never log the token. Turn sending off with an error log when a URL is set without a token.
- [x] Send a round every interval even when nothing changed, so the web app sees a heartbeat.
- [x] Show the ingest result in `/stock status` and add `/stock rescan` for operators.
- [x] Stop the thread in `FMLServerStoppingEvent`, or the server may hang on shutdown. Drop the pending snapshot and join for up to 1 second.
- [ ] Swap the throwaway receiver for the real web app container: keep the `gtnh-webui` service name and port 8787, save the round, then list and search items.

**Check:** stop the receiver for 10 minutes while playing. The game must not stutter, and the totals must be right again within one round of it coming back.

## Stage 5: Pockets

The mod sends what the team is carrying, so the web app can tell moving from using. Do this soon after launch, since usage you didn’t record is gone for good.

- [ ] At the end of each round, add up the main inventory and armor of online team members.
- [ ] Include the item held on the cursor (`inventory.getItemStack()`), or it vanishes while someone is sorting a chest.
- [ ] Keep each player’s last copy when they log off, and save it with the world.
- [ ] Set `rebase` to true when a chunk is claimed or unclaimed, a container is ignored, or a player joins or leaves the team.
- [ ] In the web app, add the two-round check and the hourly usage table.

**Check:** take 64 iron from a chest, wait 10 minutes, log off, restart the server, log in and put it back. No use is logged. Then craft with 64 iron and see 64 used.

## Stage 6: More storage

Add these one at a time, in the order you will meet them in the pack. Each is one new reader and one test.

- [ ] **Unsupported storage report.** Send the class and position of any `IInventory` block that has no reader. This tells you what to add next.
- [ ] **GregTech super and quantum chests.** The block is an `IGregTechTileEntity`, and `getMetaTileEntity()` gives you the chest. Add the main count to slots 0 and 1.
- [ ] **Ender Storage.** Use owner plus frequency as the shared ID.
- [ ] **ME drives and chests.** Read each cell through `ICellRegistry`. Don’t use the network’s item list.

**Check for ME:** move a full chest into an ME drive. Totals stay the same and no use is logged. Pass this before anyone moves the base into AE2.

## Stage 7: Players

A linked player’s face, online status and status line show on the site. Stages 7 and 8 don’t need usage tracking, so they can come before stage 5 if the team wants them sooner.

- [ ] Check the signed `Cf-Access-Jwt-Assertion` token on every request. Use its email as the person’s identity.
- [ ] Add **Link my account** on the site: make a 6-character code that expires in 10 minutes.
- [ ] Add `/stock link <code>` in game, open to all players. Send the code, UUID and name to `POST /ingest/link`.
- [ ] Only link players who are in the configured team. Reply in game with success or the reason it failed.
- [ ] Add `/stock me <text>` for the status line, up to 60 characters. Send it with the next round.
- [ ] Fetch each skin from Mojang by UUID, crop the 8 by 8 face, and cache it for a day.
- [ ] Set an admin email in config. The admin can remove links.

**Check:** link two accounts from two different emails. Try linking with an expired code, a wrong code, and a player outside the team: all three must fail. Faces and online status must match who is on the server.

## Stage 8: Tasks

Linked players can add, take and finish tasks. Everyone else can only read them.

- [ ] Add the task list page: title, note, state, and the faces of who is working on it.
- [ ] Make every change check that the person is linked, or is the admin. Check on the server, not just by hiding buttons.
- [ ] Write every change to the task log: who, what, when.
- [ ] Hide Done tasks older than 7 days from the main list, but keep them searchable.

**Check:** from a browser that isn’t linked, send a change straight to the API. It must be refused.

## Stage 9: Quests

The site shows the shared party’s quest progress, updated as quests are finished.

- [ ] Add the quest book to `dependencies.gradle`: `BetterQuesting:3.8.96-GTNH`, the version 2.9.3 ships.
- [ ] First, on the test server, make a party of two players and finish a quest. Confirm the progress is stored for the party, not each player.
- [ ] On server start, send the quest list to `POST /ingest/quests`. Skip it if a hash of the list hasn’t changed.
- [ ] Turn quest names and text into English on the server, and strip colour codes (`§` plus one character).
- [ ] Listen to `QuestEvent` and send each completion. On server start, also send the full list of completed quests.
- [ ] Build the Quests page: current tier, percent per quest line, available now, and recently finished.

**Check:** finish a quest in game and see it on the site within one round. Restart the server and see that nothing is lost or counted twice.

## Going live

- [ ] Back up the world before adding the mod, and before every update to it.
- [ ] Add a config switch that turns scanning off without removing the jar.
- [ ] Test removing the mod: the world must still load normally.
- [ ] Tell everyone that chests in claimed chunks are visible on the site, and that `/stock ignore` hides one.
- [ ] Watch the scan time in `/stock status` for the first few evenings.

## If time runs short

Nine days is tight for stages 0 to 4. Cut in this order:

1. **Site looks.** A plain table with a search box is enough for launch.
2. **The site itself.** Launch with stage 3 and an in-game `/stock find <item>` command that prints coordinates. The saved copies mean the site can catch up later.
3. **Drawers and Iron Chests.** Vanilla chests and JABBA barrels are enough for the first days.

Don’t cut stage 3. Without it, every restart empties the totals.

## Where you are most likely to get stuck

| Problem | Likely cause | What to do |
| --- | --- | --- |
| Crash with `NoClassDefFoundError` | A reader touches a mod that isn’t installed | Keep one reader class per mod, and create it only after `Loader.isModLoaded` says yes |
| Works in dev, crashes on the server | Client-only code, or the wrong jar | Use the jar without `-dev` in its name, and avoid anything in `net.minecraft.client` |
| Random crashes or wrong counts | The background thread is reading the world | Copy everything on the server thread, then hand it over |
| Chunks never unload | The scan is loading them | Check `chunkExists` before every chunk lookup |
| Totals too high | Shared storage counted twice | Look for linked barrels, drawer controllers and Ender chests |
| Strange item names on the site | The server lacks that translation | Fall back to the registry name and fix names later |

## Sources

Build steps come from the template’s README. Class and method names come from each mod’s current source, and none of this code has been run yet.

- [GTNH ExampleMod template](https://github.com/GTNewHorizons/ExampleMod1.7.10)
- [GTNH 2.9.3 version list](https://github.com/GTNewHorizons/DreamAssemblerXXL/blob/master/releases/manifests/2.9.3.json)
- [ServerUtilities](https://github.com/GTNewHorizons/ServerUtilities), [Jabba](https://github.com/GTNewHorizons/Jabba), [StorageDrawers](https://github.com/GTNewHorizons/StorageDrawers), [GT5-Unofficial](https://github.com/GTNewHorizons/GT5-Unofficial)
