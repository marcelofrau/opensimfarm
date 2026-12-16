# SimFarm 3000 — Simulation Rules & 8×8 Decoupling Oracle

Status: **empirical reference extracted from OpenSimFarm C++ (`engine/src/game/`)**.
Date: 2026-11-28.
Consumers: `sf3k-sim`, `sf3k-oracle`, `sf3k-qa`.

Every rule below was audited directly against the OpenSimFarm source tree. Use this document as the **behavioural oracle** for `crates/sim` so agents do not need to re-read 36,000 lines of C++. Where OpenSimFarm has legacy byte-layout quirks or bugs, the **SimFarm 3000 adaptation** is explicitly noted.

---

## 1. World Map, Grid Layers & Land Ownership

### Dimensions & Grid Layers
- **Default map size**: `192×192` cells (`24×24` plots of `8×8` cells). Existing saves keep their stored dimensions.
- **Starting farm**: `16×16` owned cells (`2×2` plots). The homestead sits inside one plot, leaving three full `8×8` field sites. A continuous one-cell fence ring surrounds the owned area without claiming adjacent plots.
- **Buyable land lot**: one `8×8` plot at **`$9,000`** in the Rust balance. `Simulation::BuyPlot` in `engine/src/game/Simulation.cpp` marks 64 cells and calls `PlotLandValue` for pricing. The footprint follows the oracle; the fixed Rust price is a balance decision.
  - *Rule*: Starting farm size and purchasable lot size are separate config values; do not alter lot size unless explicitly requested.
- **Cell layers** (`crates/sim::WorldGrid`, flat `Vec` indexed by `y * width + x` for cache locality):
  1. `terrain: TerrainKind` (grass, bare soil, plowed soil, water, dry riverbed, road paved/dirt, bridge, rock, tree; `ground(cell)` separates underlying ground from legacy v1 road/rock/tree/bridge terrain values).
  2. `elevation: i8` (0 = flat sea/base level; used for future slopes & water flow).
  3. `moisture: u8` (`0..255`, updated daily by climate rain/evaporation and irrigation reach; reach is computed dynamically via BFS in `WorldGrid::irrigated_channels()`, not stored as a separate `water_reach` layer).
  4. `owner: OwnerId` (`Unowned`, `Player`, `Town`).
  5. `object: Option<CellObject>` (`Fence`, `Gate`, `BrokenFence`, `Ditch`, `Valve`, `WaterTrough`, `HayPile`, `Building(u32)`, `CropTile(FieldId)`, plus appended `PavedRoad`, `DirtRoad`, `Tree`, `Rock`, `Pump`, `ClosedValve` keeping v1 codec indices intact).
  6. `field_id: Option<FieldId>` (back-reference to owning field).

---

## 2. The 8×8 Coupling Matrix (Isolated in M1–M4, Unlocked in M5)

In OpenSimFarm, `8` (`>> 3`, `& 7`, `* 8`) is hardcoded across ownership, fields, irrigation, buildings, town plots, and AutoPlayer. SimFarm 3000 isolates every site behind typed structs so M5 is a clean unlock rather than a rewrite:

| System | OpenSimFarm 8×8 Assumption | M1–M4 SimFarm 3000 Representation | M5 Unlock Behaviour |
| --- | --- | --- | --- |
| Land ownership | `plot = (x >> 3, y >> 3)` | `owner` stored per-cell (stamp one 8×8 plot on buy) | Keep purchase size independent of field size |
| Fields | Fixed 8×8 (`max 97` fields) | `Field { id, bounds: FieldBounds, ... }` where `FieldBounds` defaults to `8×8` | Allow drag-selected `w×h` rectangles (`4×4` to `16×16`) inside owned land |
| Irrigation | Pump + ditches propagate across 8×8 field edges | BFS moisture from water sources/pumps along connected ditches/valves into adjacent `FieldBounds` | Works on any `FieldBounds` automatically |
| Windbreak exposure | Counts trees in 2-cell border around `field + 2` | Border-cell iterator over `field.bounds.expanded(2)` | Scales threshold proportionally to perimeter length |
| Machine sweeps | Hardcoded 8-column pass loop | Row/column iterator over `field.bounds` | Sweeps any rectangle; work time scales with `bounds.area()` |
| Yield & Inputs | 1 seed bag / 1 chemical barrel per 8×8 field | `area_factor = bounds.area() as f32 / 64.0` (exact `1.0` for 8×8) | Seed/chemical cost & yield scale linearly with area |
| Town & Airport | 8×8 plots (`plotX, plotY`) | Explicit `BuildingFootprint { origin, size }` | Town blocks remain modular; airport uses explicit `8×8` footprint |
| Bulldoze tool | Rectangular drag capped at `64×64` cells | `MAX_BULLDOZE_EXTENT = 64` constant | Unchanged |

---

## 3. Calendar, Simulation Cadence & Speeds

- **Base simulation tick**: 50 Hz logical clock (or fixed `1/50s` step in `FixedUpdate`).
- **Speed presets** (counts below are animal/traffic periods on the unscaled clock, **not** ticks per day):
  - `Paused` (0 ticks/frame)
  - `Slow` (1 tick per 32-step traffic cadence)
  - `Normal` (16-step traffic cadence)
  - `Fast` (8-step traffic cadence)
  - `Ultra` (1-step traffic cadence)
- **Calendar structure**:
  - `7 days / week`, `4 weeks / month`, `12 months / year` (48 weeks / 336 days per year, matching classic SimFarm rhythm).
  - **Odd-day ticks**: Livestock food/water needs increment on odd days.
  - **Daily ticks**: Field counters, soil moisture/evaporation, weather progression, frost/drought/windstorm damage. `Simulation::TimerTick` gates `WeeklyGrowth` on growing state and matching field phase/week; do not increment the growth stage every day. *(Current Rust baseline in `WorldState::update_field_moisture` checks weekly corn growth when `day.is_multiple_of(DAYS_PER_WEEK)` at least 7 days after planting; per-field phase/week gating matching `Simulation::TimerTick` is a 2F parity target.)*
  - **Weekly ticks**: Machine usage wear, livestock aging & pregnancy progression, road car spawn, town pot growth, mood music evaluation.
  - **Monthly ticks**: Livestock conception check, loan interest, AutoPlayer land purchase, market price update.
  - **Annual ticks**: Property/income taxes, Farm Bureau evaluation, homestead tier upgrade check. July Rodeo and October Fair belong to their calendar months.

---

## 4. Climate & Weather

- **4 Climate Regions** (`data/catalog/climates.yaml`, inspired by SimFarm's `temp0..3`, `rain0..3`, `wind0..3` 240-week tables):
  - Temperate / Heartland (balanced rain & seasons)
  - Arid / Southwest (hot, low rain, heavy irrigation need)
  - Northern / Cold (short growing season, high frost risk)
  - Humid / Coastal (high rain, higher fungus/flood/windstorm risk)
- **Weather state**:
  - `temperature_f: i16` (affects crop growth, frost `< 32°F`, unsheltered animal stress `< 32°F` or `> 95°F`)
  - `rain_class: u8` (0 = dry, 1..3 = light/moderate, `> 3` = heavy rain + `thunder` SFX)
  - `wetness: u8` (ends drought when `>= 3`; planned for 2F / M4 — `Weather` in `crates/sim/src/weather.rs` currently models `temperature_f`, `rain_class`, and `wind_mph`)
  - `wind_mph: u8` (`>= 35` triggers windstorm; `> 70` triggers tornado)
- **Forecast window**: Look up any future day from the world seed and day index without consuming the gameplay RNG. The four profiles contain original seasonal parameters. New games use Heartland until region selection is exposed.
- **First irrigation pass**: A pump touching water feeds connected ditches and open valves. Closed valves block flow. A field gains moisture if a full channel touches its border. Rain and temperature also affect moisture at the day boundary. Pressure loss and split-flow arithmetic from the original are outside this pass.

---

## 5. Crops Catalog & Lifecycle (24 Crops)

`data/catalog/crops.yaml` defines the 24 crops and their provisional balance. The simulator currently runs the corn lifecycle; `sf3k-cli crops` lists all definitions. The [DOS crop parity audit](simfarm-3000-crop-parity.md) and [crop parity plan](../tasks/plan.md#paridade-agrícola-com-opensimfarm) cover the classic `.CRP` parameters, weather and irrigation, nutrient depletion, treatments, quality, and regrowth. Note the open 2F catalog decision documented in [simfarm-3000-crop-parity.md](simfarm-3000-crop-parity.md): the DOS install has `SWEET.CRP` (`Sweet Potato`, annual) instead of `sweet_corn`, and treats `STRAWBER.CRP` (`strawberries`) as annual rather than perennial.

| # | ID | Name | Type | Notes |
| --- | --- | --- | --- | --- |
| 0 | `corn` | Corn | Annual | Classic staple |
| 1 | `wheat` | Wheat | Annual | Dry-tolerant grain |
| 2 | `barley` | Barley | Annual | Cool-weather grain |
| 3 | `potatoes` | Potatoes | Annual | Root crop |
| 4 | `oats` | Oats | Annual | Hardy grain |
| 5 | `rice` | Rice | Annual | High water demand |
| 6 | `sorghum` | Sorghum | Annual | Heat/drought tolerant |
| 7 | `soybeans` | Soybeans | Annual | Nitrogen-friendly legume |
| 8 | `cotton` | Cotton | Annual | High value, warm climate |
| 9 | `onions` | Onions | Annual | Vegetable |
| 10 | `tomatoes` | Tomatoes | Annual | High value, frost-sensitive |
| 11 | `lettuce` | Lettuce | Annual | Cool-season vegetable |
| 12 | `carrots` | Carrots | Annual | Root vegetable |
| 13 | `strawberries` | Strawberries | Perennial/Specialty | High value, hand-harvestable |
| 14 | `sugar_beets` | Sugar Beets | Annual | Industrial crop |
| 15 | `peanuts` | Peanuts | Annual | Warm-season legume |
| 16 | `gladiolus` | Gladiolus | Annual | Flower, high value/risk |
| 17 | `sweet_corn` | Sweet Corn | Annual | Specialty corn |
| 18 | `tobacco` | Tobacco | Annual | High value, high soil drain |
| 19 | `sunflowers` | Sunflowers | Annual | Drought-tolerant oilseed |
| 20 | `grapes` | Grapes | Perennial | Vineyard; stays after harvest |
| 21 | `oranges` | Oranges | Perennial (Orchard) | Frost-sensitive citrus |
| 22 | `almonds` | Almonds | Perennial (Orchard) | Orchard nut crop |
| 23 | `apples` | Apples | Perennial (Orchard) | Hardy orchard crop |

### Crop & Field Mechanics
- **Growth stages**: `0` (sown/seedling), `1` (sprout), `2` (growing), `3` (mature/flowering), `4` (ripe/ready to harvest), plus `withered/dead` visual state.
- **Field nutrients**: Three nutrient channels (`N`, `P`, `K`, each `0..=255`, mirroring OpenSimFarm `+0x1B/+0x1C/+0x1D`). Applying fertilizer sets/adds up to `255`.
- **Field problems**: Ground treatment clears the matching infestation and quarters its growth rate, adding `+32` toxicity. A crop duster pass clears the matching infestation and halves its growth rate, adding `+2` toxicity.
- **Annual vs Perennial**: Machine or hand harvest resets annual crops to bare soil; perennials (grapes, oranges, almonds, apples) remain planted after harvest and do not get grazed down by livestock.
- **Field states**:
  - `Idle`, `Planting` (plow + sow), `Growing`, `Harvesting` (machine or hand pickers), `Fertilizing`, `SprayingPesticide`, `SprayingHerbicide`, `SprayingFungicide`.
- **Spoilage & storage**: Harvested crops delivered to nearest Silo are stored for later sale (enabling futures/market timing); if no truck/silo is available, immediate on-site market settlement applies.

---

## 6. Machines, Implements & Storage

### Machine Roster (7 Ground + 1 Aircraft)
*(OpenSimFarm type `6` was reserved/unused and is omitted in SimFarm 3000.)*

| ID | Name | Footprint | Towed? | Role |
| --- | --- | --- | --- | --- |
| `tractor` | Tractor | 1 cell | No | Power unit; hitches plow, planter, sprayer, trailer |
| `plow` | Plow | 1 cell | Yes | Tills field during `Planting` phase 1 |
| `planter` | Planter | 1 cell | Yes | Sows seeds during `Planting` phase 2 |
| `sprayer` | Sprayer | 1 cell | Yes | Applies fertilizer, pesticide, herbicide, fungicide |
| `harvester` | Harvester | 2 cells | No | Harvests ripe fields |
| `trailer` | Trailer | 2 cells | Yes | Receives harvested crop alongside harvester |
| `truck` | Truck | 2 cells | No | Transports harvest to silo or market |
| `crop_duster` | Crop Duster | 2×2 (airport hangar) | No | Fixed price `$6,000`; manual flight spraying |

### Storage & Wear Rules
- **Storage buildings**: Small Shed, Large Shed, Small Barn, Large Barn (up to **12 slots** per building, `column * 3 + row`, upright or 90°-rotated fit). Silos store crops, **never** machines.
- **Wear (`0..=255`)**:
  - Every 11th off-road driving step: `+2` wear (vehicle + towed partner).
  - Stuck/towed after 64 non-arrival steps: `+10` wear.
  - Field job completion: `usage / 4 + 2` wear.
  - Dispatch rejects machines with wear `>= 192`, busy, or leased.
  - At wear `255`, idle owned machines auto-sell for `base_price / 8`.
  - Manual sale value: `base_price >> (wear >> 6)` (100% / 50% / 25% / 12.5% bands).
  - **AutoLease**: Charges `base_price / 2`; leased machine despawns upon returning from job.
  - **AutoBuy**: Seed bag = `seed_price + 20`; chemical barrel = `$275`.
  - **Hand harvest**: Pays pickers (field fee, fallback `$500`), dispatches truck, scatters stubble, waits 3 days, clears annual crop.

---

## 7. Livestock & Animals

| Species | Adult Age (wks) | Lifespan (wks) | Gestation (wks) | Food Cap / +Odd Day | Water Cap / +Odd Day | Sale Age Factor |
| --- | ---: | ---: | ---: | --- | --- | ---: |
| `horse` | > 192 | > 960 | > 48 | 160 / +8 | 50 / +2 | 3 |
| `cow` | > 80 | > 960 | > 40 | 160 / +8 | 35 / +2 | 5 |
| `pig` | > 32 | > 720 | > 44 | 80 / +4 | 56 / +1 | 3 |
| `sheep` | > 12 | > 480 | > 24 | 64 / +2 | 56 / +1 | 2 |

- **Containment**: No separate pen entity; fences, gates, and barns enclose animals.
- **Shelter**: Small/Large Barns store 1 animal per free slot; sheltered animals clear water need and skip weather exposure (`-5` condition when unsheltered at `< 32°F` or `> 95°F`), with `1/8` chance/step to exit west.
- **Feed & Water**: Animals search a `5×5` area for full troughs (water) and hay piles (feed). Without hay, hungry animals graze the nearest non-orchard field (adding `1024` stress and clearing crop cells to bare soil).
- **Reproduction**: Monthly check — female, non-pregnant, adult, condition `> 110` conceives; gestation ticks weekly; newborn spawns in adjacent `3×3` cell.
- **Sale value**: `(base_price + age_factor * age_weeks) >> (3 - (condition >> 6))` (condition bands divide by 8 / 4 / 2 / 1).
- **Escape & Collisions**: Blocked needy animal breaks fence with `1/128` chance; vehicle collision triggers `smack` SFX and stun.

---

## 8. Traffic, Town, Crop Duster & Disasters

### Traffic & Town
- **Traffic**: Max 16 active road cars; 1 spawns weekly at homestead heading north; traverses paved roads, dirt roads (without overlays), and bridges; random valid turn (50%) at intersections without reversing.
- **Town buildings**: Clicking town blocks opens Market Value, Sell, Bank, Buy, Farm Expert. Town expands weekly by spending `25` town-pot points/level (cap 13) guided by player votes (Residential, Commercial, Airport, Recreational/Event Ground). Town buys adjacent plots at `$15,000` from town reserve.

### Crop Duster (`Flight`)
- Requires Airport with free hangar slot (max 2 hangars per airport). Price `$6,000`.
- Refuel = `missing_fuel × $1`; Reload = `missing_load × $20`; Repair = `wear × $10`.
- Simulation clock pauses during flight; 25 flight passes/sec; 45° heading turns; altitude `1..=100` (descending below 1 ends flight).
- Every 4th spraying pass over a field: `+2` toxicity, clears matching problem, halves problem pressure.
- Landing over any airport plot parks safely; fuel=0, wear `> 250`, tornado proximity (`dist² < 5`), or landing off-airport crashes the plane (`explode` SFX + wreck tiles).

### Disasters (6) & Town Events (2)
*(SimFarm 3000 bugfix over OpenSimFarm: refuse duplicate/incompatible disaster BEFORE applying market price shock.)*

| Disaster | Trigger | Effect & Area | Mitigation |
| --- | --- | --- | --- |
| **Tornado** | Wind `> 70` or July `1/256` (or manual) | Moves across map (`>= 0x780` ticks); bulldozes structures (no refund), crops (`+256` stress), fences/roads/trees; downs nearby crop duster | Global disable option |
| **Drought** | Manual / arid climate event | Forces `wetness = 0` daily; dries shoreline water tiles with `>= 3` dry neighbors | Ends when rain raises `wetness >= 3` |
| **Flood** | Manual / heavy rain event (9 weeks) | Expands `3×3` flood patches from water-reachable cells; destroys idle/growing fields, machines, structures (bridges exempt) | Duration / drainage |
| **Locusts** | July `1/64` or manual (`10.24s` / `0x200` ticks) | Spawns on active field; bulldozes 4-cell cluster moving ±1 within field | Stopped by tornado/windstorm/frost |
| **Frost** | Cold snap / manual (`max(1, temp - 28)` days, `-2`/day) | Active fields with frost-sensitive crops gain `+255` stress | Plant frost-hardy crops |
| **Windstorm** | Wind `>= 35` or July `1/128` | Active fields with tree windbreak exposure `< 8` lose `1` topsoil nutrient daily | Plant windbreak trees (`exposure >= 8`) |

- **July Rodeo**: Requires event ground + cash `>= $1,000`; bet `$500`, `1/4` win chance, `$1,000` payout (`rodeo` music, `cheers`/`boos` SFX).
- **October Fair**: Requires event ground + livestock + cash `>= $200`; random animal judged, `1/2` win chance, `$1,000` payout (`carnival` music, `cheers`/`boos` SFX).

---

## 9. Headless Test Suite Mapping (OpenSimFarm -> `sf3k-cli`)

| OpenSimFarm Flag | SimFarm 3000 Equivalent (`cargo test` / `sf3k-cli`) |
| --- | --- |
| `--selftest` | `cargo test -p sf3k-io roundtrip` + `cargo test -p sf3k-io` (v1–v6 migrations, replay) + `sf3k-cli verify` |
| `--toolstest` | `cargo test -p sf3k-sim world::tests` + `cargo test -p sf3k-io corn_cycle` *(disaster & machine suites M4 planned)* |
| `--newgametest` | `cargo test -p sf3k-sim worldgen::tests` |
| `--dragtest` | `cargo test -p sf3k-sim preview_does_not_mutate_world` + `cargo test -p sf3k-render tools::tests` |
| `--audiotest` | `cargo test -p sf3k-assets-meta real_manifest` *(audio playback/mood suite in `sf3k-audio` M3 planned)* |
| `--graphicstest` | `cargo test -p sf3k-render` *(26 tests: camera, trees, scenery, road, water, details, terrain_grid, fauna, tools)* |
| `--langtest` | `cargo test -p sf3k-ui` localization fit test *(M7 planned)* |
| `--simulate 400` | `cargo run -p sf3k-cli -- simulate --days 400 --seed 1` *(`--report` flag M2 2F planned; also `corn-demo`, `crops`, `replay`)* |
| `AutoPlayer` | `sf3k-cli autoplayer --years 10 --seed 1` *(M4 planned)* |
