# GTNH base inventory tracker spec

Dec 17, 2026 · @Jackson

The tracker answers three questions about our GTNH 2.9.3 base: what we have, where it is, and what we are running low on. It learns “low” from how fast we use things, so nobody has to maintain a list.

## Scope

**Version 1 does this:**

- Reads storage blocks inside our claimed chunks, in every dimension.
- Shows item totals and the coordinates of every container that holds an item.
- Logs how much of each item gets used, and how often.
- Lists regularly used items that are about to run out, with an amount to collect.

**Version 1 leaves these out:**

- Recipe trees, such as everything needed for an Electric Blast Furnace. GTNH has too many alternate recipes for a simple answer.
- Moving items, crafting, or changing anything in the world. The mod only reads.
- Fluids and quest requirements. Both can be added later without changing the design.

## How it fits together

There are two programs: a small mod inside the Minecraft server and a separate web app in Docker.

*Diagram: The mod only reads and sends; the web app works out what is low (How the tracker fits together: mod, web app, browser)*

Keeping them apart means a web bug can’t crash the server, and the site can be updated without a restart. All the usage logic lives in the web app, where it is easy to test and change.

## The mod

It is a server-side Forge 1.7.10 mod, so players install nothing. Start from the [GTNH ExampleMod template](https://github.com/GTNewHorizons/ExampleMod1.7.10) and set `acceptableRemoteVersions = "*"` so clients without it can still join.

### Finding the chunks

- [ServerUtilities](https://github.com/GTNewHorizons/ServerUtilities) holds the claims. `ClaimedChunks.instance.getTeamChunks(team, OptionalInt.empty())` returns a team’s chunks in all dimensions.
- Listen for `ChunkModifiedEvent.Claimed` and `ChunkModifiedEvent.Unclaimed` to pick up changes right away.
- `ClaimedChunks.isActive()` is false when claiming is off. Log a clear error and stop scanning.

### Scanning

1. A round starts every 60 seconds and visits each loaded claimed chunk once.
2. Work is spread over ticks with a limit of 1 ms per tick. All world reads happen on the server thread.
3. Each container’s contents are copied into plain data and compared with the last copy. Only changes are sent.
4. The round ends with an end marker. The web app ignores a round that has no marker.

### Unloaded chunks

Never load a chunk just to read it. Contents can’t change while a chunk is unloaded, so the last copy stays correct. In `ChunkEvent.Unload`, read the chunk one last time because items may have moved since the last round. The chunk read updates the containers found in it and removes any container last seen in that chunk that is gone, with reason `broken`. A shared container stays while any claimed chunk still holds it. Install the mod before the world is first played and there is never a gap to fill.

Save these copies, the last copy of each offline player’s items, and the ignored container IDs in one overworld `WorldSavedData`, marked dirty after each change. If they lived only in memory, a server restart would make every unloaded chest vanish and log it all as used. On a graceful stop, loaded chunks do not fire unload events reliably, so their saved copy can be up to one round stale after a restart.

### Reading each storage block

Only blocks on an allow list are counted. The allow list is by storage type, and `/stock ignore` is the only per-block control. GregTech machines also have inventories, and counting them would add half-finished crafts to the totals.

| Storage | How to read it | What to watch for |
| --- | --- | --- |
| Vanilla and Iron Chests | `IInventory` slots | Read each half of a double chest on its own, never the merged view |
| JABBA barrels | `getStorage()`, then `getItem()` and `getAmount()` | Linked barrels share one storage, so count each link once |
| Storage Drawers | `IDrawerGroup`, then `getStoredItemCount()` per drawer | Skip controllers and slaves: they show the same drawers again |
| Compacting drawers | Same, but second slot only (the ingot) | One pool appears as block, ingot and nugget. Counting all three triples it, and counting blocks loses leftover ingots. Use the first slot if it is the only one |
| GregTech super and quantum chests | `getItemCount()` and `getItemStack()` | Add the input and output slots, slots 0 and 1 of `mInventory`, which are not in the count |
| Ender Storage chests | `IInventory` slots | Same colour and owner means same contents, so count each pair once |
| ME drives and ME chests | Each cell, through AE2’s `ICellRegistry` | Read cells, not the network list: a storage bus would count drawers twice |

An **unsupported storage** report lists every other block with an inventory that the scan finds in our claims. Each entry can be allowed or ignored. Without this report, items put in an unknown barrel would silently look used up.

### What counts as the same item

The key is registry name plus damage value, for example `gregtech:gt.metaitem.01:11305`. Numeric item IDs can differ between worlds, so never store them.

- Items that wear out ignore damage, so ten used pickaxes are one entry.
- Extra NBT data is ignored by default. A config list names the items where it matters, such as enchanted books.
- Send each item’s display name and ore dictionary names once, the first time it is seen.

### Items in pockets

The mod also reads the inventories of online team members and keeps their last copy when they log off. This total is called **carried**. It exists only so that taking 64 iron out of a chest is not mistaken for using 64 iron. The site shows one combined carried number and never says who has what.

### Commands

| Command | Does |
| --- | --- |
| `/stock status` | Shows last round time, scan cost in ms, and whether the web app is reachable. The ingest line shows `off`, `ok` with round number and age, or `unreachable` with round number and HTTP status |
| `/stock inspect` | Shows the class and contents of the block you are looking at |
| `/stock ignore` | Stops tracking the container you are looking at, for private stashes. Any player can use it. Run it again to track the container again. On shared storage, such as a linked barrel, it hides the shared container as a whole. |
| `/stock rescan` | Operators only. Marks the next round full and starts it on the next tick, so the web app gets everything again |

## Usage and the low list

An item is low when its stock will run out within 5 hours of play at our normal rate of use. All numbers in this section are starting values to tune in config.

### Measuring use

After each round, the web app adds up stored plus carried for every item. If the sum went down, the item was used. If it went up, we gained some.

Items moved in the middle of a round can be missed or seen twice. So a change only counts when two rounds in a row agree on it:

```
base = last accepted total
a, b = totals from the previous round and this round

if a < base and b < base:  used   += base - max(a, b);  base = max(a, b)
if a > base and b > base:  gained += min(a, b) - base;  base = min(a, b)
```

These events must move `base` without logging any use or gain:

- A chunk is claimed or unclaimed.
- A container is ignored, or a storage type is newly allowed.
- A player joins or leaves the team, or is seen for the first time.
- The web app missed rounds and had to take a full resend.

### Deciding what is low

Use is stored per item per hour. An **active hour** is one where a team member was online or any item changed. Nights when nobody plays then don’t drag the rate down.

1. Take the item’s last 20 active hours **in which it was in stock**.
2. Rate = amount used ÷ those hours.
3. Hours left = stored amount ÷ rate.
4. The item is low if hours left is under 5 and it was used in at least 3 different hours.
5. Amount to collect = rate × 10 − stored, rounded up to a full stack.

For example, 320 steel used over 20 hours is 16 an hour. With 48 left we have 3 hours, so steel is low. The list says to collect 128: 16 × 10 − 48 = 112, rounded up to two stacks.

### Why those two conditions matter

- **“In which it was in stock.”** Once we run out, use drops to zero. A plain average would then fall and take the item off the list just when we need it most.
- **“At least 3 different hours.”** One big build can eat 500 items once. That is a project, not a regular need.

### Manual controls

- **Minimum:** always list this item when stored is below a set number. This covers things we have never used yet.
- **Not needed:** hide an item we have outgrown. It comes back if we use it again in 3 different hours.

### What this can’t see

- Two changes inside one round cancel out. Gaining 64 and using 64 in the same minute shows as nothing.
- A lost item counts as used. Lava, despawned drops and trades all look the same as crafting.
- Items in machines, backpacks and on the ground are invisible until they return to storage or a pocket.
- The first 5 active hours have too little data. Show “still learning” instead of a bad list.

## Data

### What the mod sends

One `POST /ingest/round` per round, with a secret token in the header:

```json
{
  "session": "b7c1",
  "round": 412,
  "full": false,
  "time": "2026-12-27T02:14:00Z",
  "players_online": 3,
  "containers": [
    {
      "id": "0:118:64:-233",
      "type": "jabba_barrel",
      "items": [{ "key": "minecraft:iron_ingot:0", "count": 1472 }]
    }
  ],
  "removed": [{ "id": "0:120:64:-233", "reason": "broken" }],
  "carried": [{ "key": "minecraft:iron_ingot:0", "count": 64 }],
  "rebase": false,
  "new_items": [],
  "complete": true
}
```

- A container ID is dimension, x, y, z. Shared storage uses its link instead, such as `ender:global:1234`.
- `type` is the storage type: `vanilla_chest`, `iron_chest`, `jabba_barrel`, `storage_drawer` or `compacting_drawer`. It is saved with the container copy.
- `session` is 4 random hex characters on every server start. `round` starts at 1 and increments on every POST attempt.
- A full round sends every container with its full item list, `removed: []` and all item metadata. The worker sends a full round on the first POST of a session, after a failed POST, and after a `409`.
- A delta round sends containers added or changed since the last accepted round with their full item list, plus removed IDs and metadata for new keys.
- The mod sends a round every interval even when nothing changed, with empty lists and `complete: true`, so the web app can show that data is current.
- `new_items` carries `{"key": "...", "name": "...", "ore": [...]}` for keys the last accepted snapshot did not have. The display name falls back to the key when blank. Item metadata is saved in world data.
- `reason` is `broken`, `unclaimed` or `ignored`. Only `broken` can lead to logged use. The mod keeps removals in memory until the next send. A server restart starts a full round, so removals do not need to be saved.
- `rebase` is true when one of the no-log events from the last section happened since the previous accepted round. It rides on the next round; a full round also resets baselines.
- `carried` is the team’s combined carried totals each round. `players_online` counts online members of the configured team. `complete` is always `true`.
- The server thread hands a read-only snapshot of the whole store to one worker thread at round end. The worker owns the last accepted snapshot and the protocol state. A round that finishes during a send replaces the single pending snapshot, so no queue builds.
- If round numbers skip, the web app answers `409` and the mod sends a full round next.
- When the web app is down, the mod drops the failed send, keeps the last accepted snapshot, and sends a full round next. It never builds up a queue.
- The mod reads `ingestUrl` and `ingestToken` from config. A blank `ingestUrl` turns sending off, and a blank `ingestToken` with a URL set turns sending off with an error log. The token goes in the `Authorization: Bearer <token>` header and is never logged.
- On server stop, the mod drops any pending snapshot, interrupts the worker and joins it for up to 1 second. The worker is a daemon thread, so a blocked HTTP call cannot hang shutdown.

### What the web app stores

One SQLite file is enough for this amount of data.

| Table | One row per | Main columns |
| --- | --- | --- |
| `items` | Item | key, name, ore dictionary names |
| `containers` | Container | id, type, dimension, x, y, z, label, last seen |
| `contents` | Item in a container | container id, item key, count |
| `carried` | Item carried by the team | item key, count |
| `baselines` | Item | accepted total, previous round’s total |
| `usage_hourly` | Item and hour | used, gained, was in stock |
| `active_hours` | Hour | players online, any change |
| `item_rules` | Item with a manual setting | minimum, hidden since |

Back up this file. Contents can be rescanned, but usage history can’t be rebuilt.

## Web app

Four pages, built for a phone or second monitor while playing.

| Page | Shows |
| --- | --- |
| Low | Items running out, soonest first: stored, used per hour, hours left, amount to collect |
| Items | Search box and every item with its total, sortable by amount or use |
| Item detail | Each container holding it, with coordinates, dimension and last seen time, plus a use chart |
| Storage | All containers with editable labels, and the unsupported storage report |

- The Low page opens first. It has **Minimum** and **Not needed** buttons on each row.
- A filter splits raw materials (ores, ingots, dusts, gems) from parts (plates, rods, wires), using ore dictionary names. That separates what to mine from what to craft.
- Every page shows when the last round arrived. After 5 minutes of silence it shows a clear “data is old” warning.
- Pages refresh every 30 seconds. Live push isn’t worth building for data that changes once a minute.

### API

| Route | Returns or does |
| --- | --- |
| `GET /api/low` | The low list |
| `GET /api/items?q=` | Items matching a search |
| `GET /api/items/{key}` | Locations and hourly use |
| `PUT /api/items/{key}/rule` | Sets a minimum or hides the item |
| `GET /api/containers` | Containers and labels |
| `PUT /api/containers/{id}/label` | Renames a container |

### Access

- The ingest route listens on port 8787 inside the Docker network and is exposed only to other containers. Crafty reaches it at `http://gtnh-webui:8787/ingest/round`. Do not publish the port on the host or put it behind the public hostname.
- The site is public and readable by anyone. Only linked browser sessions, or an unlocked admin for task actions, can change anything. Admin unlock needs `ADMIN_PASSWORD`.
- Clicking **Link my account** issues or reuses a server-issued session cookie. Typing that code in game ties the browser session to the player.

### Item icons

Start with names only. [AE2 Web Integration](https://github.com/kuba6000/AE2-Web-Integration) has a client tool that exports icons from the modpack. Check its file format and licence before relying on it.

## Team dashboard

The site also shows who is playing, a shared task list, and the team’s quest progress. These come after launch and don’t depend on usage tracking.

### Linking accounts

A browser session is tied to a Minecraft account by typing a code in game. Only linked browser sessions, or an unlocked admin for task actions, can change anything on the site.

1. On the site, the player clicks **Link my account**. The site issues or reuses a browser session cookie and shows a 6-character code that expires in 10 minutes.
2. In game, they type `/stock link ABC123`.
3. The mod sends the code with that player’s UUID and name to `POST /ingest/link`.
4. The web app ties the code’s browser session to that UUID if the player is in the configured team.

- Browser sessions are server-issued, expire after 30 days, and use a `__Host-` cookie.
- One browser session links to one player. Linking again replaces the old link.
- An admin, unlocked with `ADMIN_PASSWORD`, can remove links and edit any task.
- Visitors who aren’t linked can read everything but change nothing, except an admin unlocked with `ADMIN_PASSWORD` can change tasks.

### Player status

Each linked player has a card with their face, name, online or offline, last seen time, and a short status line.

- **Face:** the web app fetches the skin from Mojang using the UUID, crops the 8 by 8 face, and caches it for a day. This needs the server in online mode. In offline mode, show a placeholder.
- **Online:** each round already lists online players, so this costs nothing extra.
- **Status line:** set on the site, or in game with `/stock me mining titanium`. Up to 60 characters. Clear it with `/stock me` and no text.

### Tasks

A shared list of what needs doing and who is on it. It is deliberately not a full Jira board.

| Field | Notes |
| --- | --- |
| Title | Up to 100 characters |
| Note | Optional longer text |
| State | Open, Working or Done |
| Who | Players working on it, shown as faces. Anyone can join or leave a task |
| Created by | Linked player or admin, set automatically |
| Updated | Time of last change |

- Linked players can create, edit, change state, join, leave, or delete tasks. An unlocked admin can also create, edit, change state, or delete any task even without a linked Minecraft account; joining a task requires a linked player.
- Joining an Open task sets it to Working; leaving does not change the state.
- Done tasks drop off the main list 7 days after `done_at` but stay searchable.
- Keep a log of who changed what, including deletes. Recent activity is shown on `/tasks`.

### Quest progress (skipped)

Not doing quest tracking.

Everyone shares one quest book party, so there is one set of progress for the whole team.

- **Quest list:** once per server start, the mod sends each quest’s ID, name, description, quest line, prerequisites and icon item. It skips the send if the list hasn’t changed since last time.
- **Completions:** the mod listens to the quest book’s `QuestEvent` and sends the quest ID, the time, and who finished it. Each server start also sends the party’s full list of completed quests, in case events were missed.
- **Names:** quest text may be stored as translation keys. Turn them into English on the server before sending, and strip Minecraft colour codes (`§` plus one character).
- **Check first:** confirm on 2.9.3 that the shared party’s progress is stored under the party and not per player. The quest book saves to `QuestDatabase.json` and the `QuestProgress` folder in the world.

The Quests page shows:

- The current tier, taken from the furthest quest line with real progress.
- Percent done for each quest line.
- **Available now:** quests whose prerequisites are done but that aren’t finished yet.
- Recently completed quests, with the player’s face.

### What this adds to the data

| Table | One row per | Main columns |
| --- | --- | --- |
| `players` | Team member | UUID, name, browser session, linked at, status line, online, last seen |
| `link_codes` | Pending link | code, browser session, expires at |
| `browser_sessions` | Browser session | token, expires at |
| `tasks` | Task | title, note, state, created by, updated, done at, revision |
| `task_people` | Player on a task | task ID, player UUID |
| `task_log` | Change to a task | task ID, title snapshot, actor, what changed, time |
| `quests` | Quest | ID, name, description, quest line, prerequisites, icon item |
| `quest_done` | Finished quest | quest ID, finished at, finished by |

New ingest routes: `POST /ingest/link` and `POST /ingest/quests`. Online players and status lines ride along with each round.

## Build order

Only steps 1 and 2 are realistic before the server starts on Dec 26, 2026. Step 3 should follow quickly, because use that isn’t recorded is lost.

1. **Read one chest.** The mod loads on a 2.9.3 server and `/stock inspect` prints a chest, a barrel and a drawer correctly.
2. **Search.** Rounds reach the web app, and the Items and Item detail pages work publicly.
3. **Usage.** Carried items, the two-round check and hourly use are recorded.
4. **Low list.** The Low page, minimums and hiding work.
5. **More storage.** Super and quantum chests, Ender Storage and the unsupported storage report.
6. **ME cells.** This must ship before we move items into an ME system. Otherwise the whole move is logged as use and ruins the rates.
7. **Players.** Linking with an in-game code, faces, online status and status lines.
8. **Tasks.** The task list, editable only by linked players.
9. **Quests.** Skipped.

Steps 7 and 8 can move ahead of 3 if the team wants them sooner. Step 9 needs one more mod to read, so it comes last.

## Tests that must pass

- [ ] A double chest holding 100 iron shows 100, not 200.
- [ ] A compacting drawer holding 9 ingots shows 9 ingots and no extra block or nuggets.
- [ ] A drawer wall with a controller gives the same total as without one.
- [ ] Taking 64 iron, waiting 10 minutes and putting it back logs no use.
- [ ] Logging off with 64 iron in a pocket logs no use. Neither does a server restart while that player is offline.
- [ ] Crafting with 64 iron logs 64 used.
- [ ] Unclaiming a full chunk lowers the totals and logs no use.
- [ ] Stopping the web app for 10 minutes doesn’t affect the game, and it recovers by itself.
- [ ] Running out of a regular item keeps it on the low list.
- [ ] Scanning the full base stays within 1 ms per tick.

## Decisions

| Question | Choice | Why | Status |
| --- | --- | --- | --- |
| Web app stack | Rust with SQLite in one Docker container | One small program and one file to back up | Agreed |
| Web UI container | Compose service `gtnh-webui` on the same network as Crafty, ingest port 8787 internal only | Crafty reaches it at `http://gtnh-webui:8787/ingest/round` with no host port or firewall rule | Agreed |
| Site access | Public read-only site; browser session cookie linked by in-game code | The team wanted a public site, and the in-game code proves Minecraft account ownership | Agreed |
| Whose claims | One named team in config | Simplest, but only works if all 7 of us join the same team | Agreed |
| Private stashes | Tracked unless someone runs `/stock ignore` | A forgotten chest is still found, but everyone must know about the command | Agreed |
| Account linking | Code from the site tied to a browser session, typed in game | Proves a person owns the Minecraft account they claim | Agreed |
| Admin access | `ADMIN_PASSWORD` unlock cookie | Admin actions are rare and the site is public | Agreed |
| Quest progress | One shared quest book party | One set of progress to show for the whole team | Agreed |
| Per-block allow list | None. Storage types are allow-listed, and `/stock ignore` hides single containers | Every supported container counts without trusting it by hand | Agreed |
| Ignore command | Any player can use it, it toggles tracking, and shared storage is hidden as a whole | Private stashes do not need an operator | Agreed |
| Removals before send | Kept in memory until the next send | A restart starts a full round, so the web app rebuilds without them | Agreed |
| Loaded chunks at stop | Up to one round stale | A stop scan could blow the scan budget, and the next round fixes it | Agreed |
| Ingest config | `ingestUrl` and `ingestToken` in config, token in `Authorization: Bearer` | Address and secret stay out of code and logs | Agreed |
| Send worker | One worker thread owns the last accepted snapshot and protocol state | The server thread only hands over a read-only copy | Agreed |
| Protocol resets | Full round on first POST, after failure and after `409`; round increments on each POST | The web app rejects gaps and rebuilds without a queue | Agreed |
| Container type | Saved with each container copy | Unloaded containers still send the right type | Agreed |
| New items | `{key, name, ore}` for keys not in the last accepted snapshot | Names reach the site once without a second lookup | Agreed |
| Stage 4 placeholders | `carried` empty, `rebase` false, `complete` true, `players_online` team count | Replaced in Stage 5 by real carried totals and rebase | Done |
| Throwaway receiver | `webui/receiver.py` in the `gtnh-webui` service | Replaced in Stage 5 by the Rust web app in the same service | Done |
| Empty rounds | Sent every interval with empty lists and `complete: true` | The web app needs a heartbeat to show data is current | Agreed |
| Ingest status line | `/stock status` shows off, ok or unreachable with round number and age | Matches the spec commands table without showing the token or body | Agreed |
| Rescan command | `/stock rescan` is op-only, marks the next round full and starts it on the next tick | Sends everything again on demand | Agreed |
| Blank token | Turning sending off with an error log when a URL is set without a token | Prevents silent unauthenticated sends | Agreed |
| Stop behaviour | Drop pending snapshot and join the daemon worker for up to 1 second | Next session sends a full round, so no final send is needed | Agreed |
| Who can edit tasks | Any linked team member, plus an admin who can edit everything | Everyone can help, and someone can clean up mistakes | Agreed |

## Sources

Classes and methods were checked in each mod’s current source, not in a running game. Confirm them against the exact 2.9.3 versions during step 1.

- [ServerUtilities](https://github.com/GTNewHorizons/ServerUtilities) for claims and teams
- [StorageDrawers](https://github.com/GTNewHorizons/StorageDrawers), [Jabba](https://github.com/GTNewHorizons/Jabba), [ironchest](https://github.com/GTNewHorizons/ironchest) and [EnderStorage](https://github.com/GTNewHorizons/EnderStorage) for storage blocks
- [GT5-Unofficial](https://github.com/GTNewHorizons/GT5-Unofficial) for super and quantum chests
- [Applied-Energistics-2-Unofficial](https://github.com/GTNewHorizons/Applied-Energistics-2-Unofficial) for ME cells
- [GTNH 2.9.3 version list](https://github.com/GTNewHorizons/DreamAssemblerXXL/blob/master/releases/manifests/2.9.3.json)
