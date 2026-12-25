# Rewriting the game's source in Rust

Status on 24 December 2026. The numbers come from `tools/rust_progress.py`; the full list of ported functions is in
[PROGRESS.md](../PROGRESS.md).

| | Rewritten | Total |
| --- | --- | --- |
| Game logic functions (`C*` / `c*` classes) | 1,250 (27.2%) | 4,588 |
| Game logic instructions | 71,327 (13.1%) | 543,463 |
| All named functions (RenderWare and libraries included) | 1,301 (10.2%) | 12,760 |

The instruction share is the better measure of the work left: most ported functions so far are the small ones.

## The goal

An engine written from readable Rust source that runs the data of your own copy of the game, with no translated
machine code left. It gets there in four stages, and the game stays playable after every step.

## Stage 1: game logic, function by function (in progress)

3,352 functions are left. Each batch is a set of whole classes, so that their tests can share fake objects.

| Batch | Classes | Functions left | Why here |
| --- | --- | --- | --- |
| 1. Small gameplay systems | CRestart, CAccidentManager, CStateTracker, CPacManPickups and CRadar (done; DrawRadarMap, DrawRadarMask and the screen transform belong to the HUD code); CPlayerInfo, CGameLogic, CProjectileInfo, CWeaponEffects, CDarkel, CTrafficLights and CStats (mostly done); CWeapon | 57 | Few dependencies, easy to see in game |
| 2. World and streaming | CWorld, CEntity, CPhysical, CObject, CPopulation, CStreaming, cWorldStream, CFileLoader, model infos (done except CVehicleModelInfo and a few test callees) | about 510 | Everything else stands on these |
| 3. Vehicles | CVehicle, CAutomobile, CBike, CBoat, CHeli, CPlane, CTrain, CCarCtrl, CCarAI | about 360 | Physics is already in Rust |
| 4. Peds | CPed, CPlayerPed, CCopPed and the other ped classes, attractors, gangs | about 510 | The largest single area |
| 5. Scripts and missions | CTheScripts, CRunningScript, CMessages, CCutsceneMgr, CGarage(s) | about 300 | Few functions, but 63,000 instructions: the script interpreter is huge |
| 6. Camera, audio, effects, menus | CCamera, CCam, cAudioManager, renderer-side classes, CMenuManager, saves and the rest | about 1,700 | Mostly visible or audible: checked by eye as well |

### How a batch is done

1. Disassemble the classes and write the Rust ports, keeping the original memory layout.
2. Register each address in `game/patches.toml`; the translated original stays as `G_<address>_orig`.
3. Write random tests in `game/porttest_*.c` that run original and port on the same memory, with callees replaced by
   recorders.
4. Break a value on purpose and check that the test reports it. A test that stays silent proves nothing.
5. Run once with `LCS_RS_VERIFY=1` and `LCS_PORT_TEST=1` (60 frames are enough), then three scripted gameplay runs:
   two with `LCS_RS_VERIFY=1` and one without. Three are enough; do more only to chase a crash.
6. Play it. Scripted runs do not walk or drive.

Two or three batches may be written before checking: port tests report mismatches by address, so they still say which
function is wrong. Keep one commit per batch. For a crash or a fault seen only in play, turn ports off without
rebuilding with `LCS_RS_OFF` (`game/ports_off.c`): addresses, `@file` or `all`. `python tools/ports_of.py <commit>`
prints the ports of a batch:

```powershell
$env:LCS_RS_OFF = python tools\ports_of.py 8587025; build\lcs.exe
```

If the fault goes away, halve the list until one port is left. This only helps with faults that can be repeated. A
port that another port calls directly in Rust, not through `guest::call`, stays on.

`build.py` translates a library again only when the library, the translator, `game/patches.toml` or its entry list
changed (`--force-lift` translates anyway).

### Known gaps

- Functions skipped in ported classes are listed in [engine/README.md](../engine/README.md).
- Nobody has played the latest ports at length.
- Linux was built and run with the model info ports (24 December 2026, Linux Mint), not with the CStreaming ports.
- Batch 2 has started with CStreaming requests and removal (`engine/src/streaming.rs`). One of 16 scripted runs with
  these ports crashed in the animation update (`anim2::update`, reading a bad pointer) with one verification mismatch in
  `CMatrix * CVector`; 0 of 10 runs without them did. A play test on Windows was fine; cause unknown.
- CStreaming eviction (which models and texture lists are thrown out, and the loaded vehicle ring) is ported too:
  port tests 0 mismatches, 10 verified and 3 plain scripted runs clean on Windows. Not yet played by a person.
- CStreaming reading and converting (next file, channels, load all, buffer to object) is ported: port tests
  0 mismatches, 5 verified and 1 plain scripted runs clean on Windows. Not yet played by a person.
- CStreaming building and object removal and loading around a position is ported: port tests 0 mismatches, scripted
  runs on Windows. Not yet played by a person.
- The first RenderWare-like (`Rsl`) functions are ported: matrices, quaternion rotation and the node hierarchy. Port
  tests 0 mismatches. About 200 `Rsl` functions are in `libGame.so`.
- CWorld area actions and ground height are ported: port tests 0 mismatches. Of 4 verified and 1 plain scripted runs
  on Windows all finished, and one verified run had one mismatch in `CMatrix * CVector`, the same as seen in batch 2;
  the 3 verified runs after it were clean. Cause unknown (possibly another thread changing the matrix between the two runs). Not
  yet played by a person.
- CWorld searches are ported: port tests 0 mismatches. Of 4 verified and 1 plain scripted runs on Windows all finished;
  one verified run had one mismatch in `CQuaternion::Slerp` at the moment of the teleport, the other 3 none. These
  one-off mismatches in the math ports are not explained yet. Not yet played by a person.

## Stage 2: the engine's own types

Today the Rust code reads and writes the original memory layout through raw addresses. Once a subsystem is fully in
Rust, its data moves into Rust structs, with an adapter for the parts that are not ported yet. Order: math and
containers, then world and entities, then vehicles and peds, then scripts.

Done when: the subsystem has no raw offsets and builds without the translated code.

## Stage 3: everything around the game

RenderWare and `librsl`, the renderer, audio decoding, file formats and the platform layer become Rust crates.
`metal/` (the Metal renderer on macOS) is the first piece of this.

## Stage 4: drop the translator

`translator/` and the recompile step disappear, and the installer only imports game data. Models, textures, audio and
mission scripts still come from your own copy of the game.

## Not planned now

- Console versions.
- Apple Silicon: the translated code and the Rust engine target x86_64 (`-march=haswell`) today.
