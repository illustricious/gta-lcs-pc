# lcs_engine (Rust)

This crate holds Rust reimplementations of engine functions. It is a `no_std` static library, linked into `lcs.exe` next to the recompiled C.

## How a port replaces a function

1. Its address goes into `hooks` list in `game/patches.toml`. The recompiled body is then renamed `G_<addr>_orig`.
2. The crate exports `G_<addr>` with the same guest ABI: the arguments and the result stay in the `Cpu` registers.

Every caller, including indirect calls and PLT stubs, now reaches the Rust version.

## Verification

Set `LCS_RS_VERIFY=1` to check the ports.

- Each ported call also runs the original on a copy of the CPU, and the two results are compared bit for bit.
- New behaviour is switched off while verifying.
- The counts go to the log once a second: `engine: verified N calls, M mismatches`.

## Ported

| Function | Address | Verified |
| --- | --- | --- |
| `CSimpleModelInfo::GetLodDistance(int)` | 0x496d04 | ✓ |
| `CSimpleModelInfo::GetElementFromDistance(float)` | 0x496d20 | ✓ |
| `CSimpleModelInfo::GetLargestLodDistance()` | 0x496d80 | ✓ |
| `CSimpleModelInfo::GetLastElement()` | 0x496dc4 | ✓ |
| `CSimpleModelInfo::GetLastElement(float)` | 0x496e2c | ✓ |
| `CSimpleModelInfo::GetNearDistance()` | 0x496e80 | ✓ |
| `CHud::GetRadarPosX()` | 0x48411c | ✓ |
| `CHud::GetRadarPosY()` | 0x48416c | ✓ |
| `CHud::GetRadarSizeX()` | 0x4841c8 | ✓ |
| `CHud::GetRadarSizeY()` | 0x484224 | ✓ |
| `CRadar::AdjustForWideScreen(float)` | 0x35a400 | ✓ |
| `CRadar::TransformRealWorldPointToRadarSpace` | 0x358b34 | ✓ |
| `CRadar::LimitRadarPoint(CVector2D&)` | 0x358b98 | ✓ |
| `CRadar::CalculateBlipAlpha(float)` | 0x358bd8 | ✓ |
| `CTimeCycle::ForceUpdate()` | 0x36d570 | ✓ |
| `CTimeCycle::Update()` | 0x3705f0 | calls ForceUpdate (not shadowed: ForceUpdate has state) |
| `CTimeCycle::StartExtraColour(int, bool)` | 0x37060c | ✓ |
| `CTimeCycle::StopExtraColour(bool)` | 0x370630 | ✓ |
| `CTimeCycle::UpdateArrays()` | 0x36d194 | ✓ |
| `FillGaps<unsigned char>` | 0x36f090 | ✓ |
| `FillGaps<signed char>` | 0x36f66c | ✓ |
| `FillGaps<short>` | 0x36fd14 | ✓ |
| `CTimeCycle::Interpolate (u8, i8, i16, int, float)` | 0x3703bc, 0x370428, 0x370494, 0x370518, 0x37058c | never called (inlined in the game) |
| `CPad::GetAccelerate` | 0x345e84 | ✓ |
| `CPad::GetBrake` | 0x345c20 | ✓ |
| `CPad::GetHandBrake` | 0x345b70 | ✓ |
| `CPad::GetExitVehicle` | 0x345d94 | ✓ |
| `CPad::ExitVehicleJustDown` | 0x345de4 | ✓ |
| `CPad::JumpJustDown` | 0x345c88 | ✓ |
| `CPad::JumpDown` | 0x345cbc | ✓ |
| `CPad::GetSprint` | 0x3464e4 | ✓ |
| `CPad::GetPedWalkLeftRight` | 0x345684 | ✓ |
| `CPad::GetPedWalkUpDown` | 0x345780 | ✓ |
| `CPad::GetWeapon` | 0x345e1c | ✓ |
| `CPad::WeaponJustDown` | 0x345e48 | ✓ |
| `CPad::CycleWeaponLeftJustDown` | 0x346038 | ✓ |
| `CPad::CycleWeaponRightJustDown` | 0x346090 | ✓ |
| `CPad::CollectPickupJustDown` | 0x346758 | ✓ |
| `CPad::GetLookBehindForPed` | 0x345a20 | ✓ |
| `CPad::GetSteeringLeftRight` | 0x3452dc | ✓ |
| `CPad::GetSteeringUpDown` | 0x345490 | ✓ |
| `CPad::GetHorn` | 0x344ea0 | ✓ |
| `CPad::GetLookLeft` | 0x3458c4 | ✓ |
| `CPad::GetLookRight` | 0x345938 | ✓ |
| `CPad::GetLookBehindForCar` | 0x3459ac | ✓ |
| `CCamera::GetGameCamPosition` | 0x3135fc | ✓ |
| `CCamera::Get_Just_Switched_Status` | 0x329e10 | ✓ |
| `CCamera::GetPositionAlongSpline` | 0x329ee8 | ✓ |
| `CCamera::GetFading` | 0x329dd4 | ✓ |
| `CCamera::GetFadingStatusForScript` | 0x329de0 | ✓ |
| `CCamera::GetScreenFadeStatus` | 0x328164 | ✓ |
| `CCamera::GetFadingDirection` | 0x329dec | ✓ |
| `CCamera::FindCamFOV` | 0x3299c4 | ✓ |
| `CCamera::ShouldPedControlsBeRelative` | 0x32e3f4 | ✓ |
| `CCamera::GetLookingLRBFirstPerson` | 0x329e18 | ✓ |
| `CCamera::GetLookingForwardFirstPerson` | 0x329eac | ✓ |
| `CCamera::Using1stPersonWeaponMode` | 0x32e1f8 | ✓ |
| `CCamera::GetArrPosForVehicleType` | 0x31fb84 | ✓ |
| `CCam::GetWeaponFirstPersonOn` | 0x313a78 | ✓ |
| `CCamera::Enable1rstPersonCamCntrlsScript` | 0x32807c | ✓ |
| `CCamera::Enable1rstPersonWeaponsCamera` | 0x328088 | ✓ |
| `CCamera::DontProcessObbeCinemaCamera` | 0x327324 | ✓ |
| `CCamera::SetNearClipScript` | 0x32af08 | ✓ |
| `CCamera::SetWideScreenOn` | 0x32dffc | ✓ |
| `CCamera::SetWideScreenOff` | 0x326a20 | ✓ |
| `CCamera::ProcessWideScreenOn` | 0x32bf70 | ✓ |
| `CCamera::SetCamCutSceneOffSet` | 0x32e080 | ✓ |
| `CCamera::UpdateAimingCoors` | 0x32e438 | ✓ |
| `CCamera::TakeControlWithSpline` | 0x32e410 | ✓ |
| `CCamera::SetParametersForScriptInterpolation` | 0x32e220 | ✓ |
| `CCamera::SetZoomValueFollowPedScript` | 0x32e310 | ✓ |

### Matrix, vector and angle maths (`math.rs`)

| Function | Address | Verified |
| --- | --- | --- |
| `CMatrix::operator*=` | 0x322130 | ✓ |
| `CMatrix::UpdateRSL` | 0x33135c | ✓ |
| `CMatrix::operator=` | 0x34a1d0 | port test only |
| `Invert(CMatrix, CMatrix&)` | 0x351de8 | port test only |
| `CMatrix::Rotate(float, float, float)` | 0x5079c8 | port test only |
| `CrossProduct`, `Multiply3x3` (both orders), `CMatrix * CVector` | 0x3a5c10, 0x3a5c54, 0x3a5c98, 0x3a5d20 | ✓ |
| `CVector::Normalise` | 0x4083c0 | ✓ |
| `CGeneral::GetAngleBetweenPoints`, `LimitRadianAngle` | 0x33c88c, 0x33c914 | ✓ |
| `CGeneral::LimitAngle`, `GetNodeHeadingFromVector`, `SolveQuadratic` | 0x33c8b8, 0x33c9c0, 0x33ca3c | port test only |

"✓" was called in a scripted session (title, load, safehouse interior). "Port test only" was not reached there and was checked with random inputs (`LCS_PORT_TEST=1`). Both runs had 0 mismatches (8 Dec 2026). The street, driving and combat were not covered.

### CPhysical and CEntity (`physics.rs`)

| Function | Address | Verified |
| --- | --- | --- |
| `CPhysical::ApplyMoveForce(f, f, f)`, `ApplyTurnForce(f x6)`, `ApplyMoveSpeed`, `ApplyTurnSpeed` | 0x348500, 0x348568, 0x3487c4, 0x34de84 | ✓ |
| `CEntity::GetIsTouching` (entity, sphere) | 0x3319b0, 0x331afc | ✓ |
| `CEntity` reference list: `RegisterReference`, `CleanUpOldReference`, `ResolveReferences`, `PruneReferences` | 0x35dc00, 0x35dc58, 0x35dc9c, 0x35dd0c | ✓ |
| `CPhysical::ApplyFriction`, `ApplyAirResistance`, `GetSpeed`, `GetHasCollidedWith`, friction and `CVector` forms of the forces | 0x348afc, 0x348b4c, 0x34a078, 0x34de44, 0x348c4c, 0x348c80, 0x34e374, 0x34e3d8, 0x350064 | port test only |
| `CPhysical::ApplyTurnForceMultiplayer`, `ApplySpringCollision`, `ApplySpringCollisionAlt`, `ApplySpringDampening` (`physics3.rs`) | 0x348688, 0x3506fc, 0x3508d0, 0x350af0 | ✓ shadow + random test, 14 mutations caught |
| `CPhysical::ApplyFriction(float, CColPoint&)` (`physics4.rs`) | 0x350e70 | ✓ except the spark path (see below) |
| `CPhysical::ApplyGravity` (`physics5.rs`), including the gravity cheat | 0x348810 | ✓ shadow + random test with a faked ground probe, 13 mutations caught; the cheat path has not run in a real world |
| `CPhysical::ProcessCollision` (`physics6.rs`) | 0x348ff8 | differential test against the original with faked callees (20,000 rounds), mutations caught; not shadowed |
| `CPhysical::ApplyCollisionAlt` (`physics7.rs`) | 0x350148 | shadow-verified in the port test, mutations caught |
| `CEntity::GetBoundCentre` | 0x3ed78c | not exercised |
| `CPhysical::ApplyFriction` and `ApplyCollision` between two bodies, `ApplyCollision` against a fixed one (`physics8.rs` to `physics10.rs`) | see [PROGRESS.md](../PROGRESS.md) | shadow and random test; the glass, money and particle paths of objects that cannot run twice are not tested |
| `CPhysical::GetSpeed(x, y, z)`, `GetBoundRect` (`physics11.rs`) | 0x54b9ac, 0x347a44 | shadow and random test |

The scripted run for these reached a Portland street with traffic (`--teleport 1144 -600 16 0`): 37,891,951 verified calls, 0 mismatches (8 Dec 2026). Reference lists longer than 19 entries are not verified.

`ApplyFriction(float, CColPoint&)` spawns four sparks through `CParticle::AddParticle` (0x48bcc8) on some surfaces, which the original would repeat in the shadow run. A call that plans sparks is therefore not shadowed (the speeds are computed by the same code as without sparks); the spark gate (`CColPoint+0x26` not 2 or 4, surface table 0x36a450 returns 1) and the spark vector are checked by reading only, not by test. The random test uses surfaces that do not spark and draws real time steps (0.2 to 5) and very small speeds, because with the idle time step of the start-up the stopping impulse was never the one chosen.

### CSurfaceTable (`surface.rs`)

`GetAdhesiveLimit`, `GetAdhesionGroup`, `GetWetMultiplier`, `IsSoftLanding` (0x36a3f8, 0x36a450, 0x36a478, 0x36a530): shadow and random test, scripted street run.

### CCarCtrl (`carctrl.rs`)

| Functions | Address | Verified |
| --- | --- | --- |
| maximum steer angle, speed multiplier for a turn, path direction | 0x3bc788, 0x3ba214, 0x3b9bf8 | shadow and random test, mutations caught |
| recent-vehicle list, id test, lane state, reset | 0x3bc7a8, 0x3bc824, 0x3bc854, 0x3ba1e4, 0x3bc864, 0x3ba14c | shadow and random test |
| steering, gas and brake towards a point | 0x3bab9c | shadow and random test; state 2 only in the street run |
| drive at a moving target, ramming mission | 0x3bae38, 0x3baf08 | random test (`0x3bae38` needs a loaded world: `LCS_PORT_TEST_AT=2000`); the 2.5 s timer branch of `0x3baf08` needs the player in a car and is not tested |

### CVehicle, CAutomobile, CBike queries (`vehicle.rs`)

29 functions: passengers and driver, upside down / on its side, entering and jumping out, siren and police models, door locks, roof, alarm and horn timers, nearest tyre, appearance, height above road, sphere against the vehicle box.

- Called in a scripted street session: `GetVehicleAppearance` (0x4f71a0), `IsPassenger(int)` (0x4f917c), `IsDriver(int)` (0x4f9280), `IsUpsideDown` (0x4f9468), `ProcessCarAlarm` (0x4f97c0).
- Port test only (random inputs): the other 21, except the three below.
- Not exercised: `GetHeightAboveRoad` (0x4e7178), `IsSphereTouchingVehicle` (0x4f9820), `IsVehicleNormal` (0x4f9ad4).

0 mismatches in both runs, over 55 million verified calls each (8 Dec 2026).

### CPed queries and small state changes (`ped.rs`)

26 functions: in control, player, gang member, shootable, arrest, weapon slot, stored state and objective, look and objective timers, aim flag, follow path, lock-on reach, driving off.

- Called in a scripted street session: 0x41b178, 0x41b1ac, 0x425314, 0x41de58, 0x42cbe0, 0x434ab0, 0x41b1bc, 0x433dd0.
- Port test only (random inputs): 17 more.
- Not exercised: `CanWeRunAndFireWithWeapon` (0x41cecc).

0 mismatches in both runs, over 59 million verified calls each (8 Dec 2026).

Functions that write through a pointer are verified with `verify::port_mem`; functions that write several object fields and globals (CTimeCycle) use `verify::port_regions`, whose scratch is a stack because verified ports call other verified ports. The memory is restored between the original and the port, and both the memory and the return register are compared.

Ports call other guest functions through `guest::call`, which saves and restores the CPU. ARM64 `fmadd`/`fmsub` map to `guest::fma`, a single-rounding FMA identical to the `fmaf` used by the recompiled C. `fsqrt` maps to `guest::sqrt`.

The second verification run, after the HUD ports, covered over 1,000,000 calls with 0 mismatches. The run after CTimeCycle (title, load, safehouse interior with its extra colour, street) covered 2,071,130 calls with 0 mismatches. With the CPad and CCamera ports added: 3,275,492 calls, 0 mismatches; with steering, horn and look: 2,514,255 calls, 0 mismatches.

## Per-action bindings (`pad.rs`)

The CPad getters keep the original rules (disabled controls, control scheme, touch widgets) and only swap the final
button read for a host binding when one exists for that action in the player's context (`FindPlayerVehicle`):
`foot_<action>` or `car_<action>` in lcs.ini (see rt/main.c `host_action`). Bindings are ignored while verifying.

## Radar placement (`hud.rs`)

`lcs_radar_layout()` runs once per frame. It moves the HUD layout's radar widget to the bottom-left corner (`radar`, `radar_margin`) and scales it (`radar_scale`, Graphics → RADAR SIZE). Because everything reads that widget, the ring sprite, the map, the blips and the getters all follow.

When the engine rebuilds its layout, the original values are recorded again. This replaces the old C code that rewrote only the widget's y.

The verification run covered more than 1,000,000 calls in gameplay with 0 mismatches (18 Nov 2026).

## `far_lod_scale` (set from `draw_distance`)

`far_lod_scale` lengthens the draw distance of big-building LOD models (flag `0x10`) without moving the swap to the detailed model.

In LCS mobile, however, the city is not drawn through these models. On a Portland street the `CRenderer` list held 73 entities and none of them were big buildings. Buildings and roads are sector geometry drawn by `cWorldStream::Render`, which uses `cWorldGeom` instances with near/far distances (`cWorldGeom::IsVisible`, `SetLodDistance`).

The next ports for draw distance are therefore:
1. `cWorldGeom::IsVisible`, `cWorldGeom::SetLodDistance`
2. `cWorldStream::Render`, `cWorldStream::Update`, `SwapToStreamedSector`

## Build

`build.py` runs `cargo build --release` for the toolchain in use:
- `x86_64-pc-windows-msvc` with Visual Studio's clang;
- `x86_64-pc-windows-gnu` with llvm-mingw.

Without cargo, as in the installer, the build uses `prebuilt/x86_64-pc-windows-gnu/liblcs_engine.a`. Rebuild that file after changing the crate:

```
cargo build --release --target x86_64-pc-windows-gnu --manifest-path engine/Cargo.toml --target-dir build/recomp/engine
```

Build it with `--remap-path-prefix` for the repository folder and your home folder (set through `CARGO_ENCODED_RUSTFLAGS`), so no local paths end up in the library. Then copy `liblcs_engine.a` into `prebuilt/`.

## CPlayerPed and CWeapon (9 Dec 2026, `player.rs`)
- 14 more ports: sprint energy (RestoreSprintEnergy, UseSprintEnergy), AnnoyPlayerPed, ClearAdrenaline, UpdatePickupTimer,
  RemoveUberPickup, GetPlayerInfoForThisPlayerPed, the aiming queries (IsTargetFreeAimTarget,
  MovementDisabledBecauseOfTargeting, IsThisPedAnAimingPriority) and CWeapon IsTypeMelee / IsType2Handed /
  HasWeaponAmmoToBeUsed / Reload. Behaviour unchanged.
- Verified: a scripted session (12.2M port calls overall) and 6000 random rounds (`LCS_PORT_TEST=1`) with 0 mismatches.
  The three functions that call `GetWeaponInfo` (MovementDisabledBecauseOfTargeting, IsTypeMelee, Reload) are only
  covered by play, not by random tests (a random weapon type would crash the table lookup).
- `verify::port_regions` pitfall: never repeat a region in the list (the memory is restored between the two runs, so a
  duplicate compares against the wrong snapshot); pad with `(0, 0)`.

## CWorld (9 Dec 2026, `world.rs`)
- 5 ports: GetClosestSirenVehicle, FindPlayerSlotWithPedPointer (shadow-verified), and three sweeps over the entity
  pools: SetAllCarsCanBeDamaged, StopAllLawEnforcersInTheirTracks, ClearScanCodes.
- The sweeps only store constants into pool objects, so a shadow run would compare nothing. `LCS_PORT_TEST=1` instead runs
  the original and the port on two copies of random pools (300 rounds, 0 differences); a scripted session had 0 mismatches
  over 10.7M port calls.
- Not ported: the CWorld functions that call into collision or the entity vtables (FindGroundZ*, Add, Remove, ...).

## CPathFind (9 Dec 2026, `path.rs`)
- 6 ports: TestForPedTrafficLight, TestCrossesRoad (link table lookups), TakeWidthIntoAccountForCoors / ForWandering
  (lane offset from the road width), GetNodesToCheck (the 100 x 100 grid of 40-unit cells around a point) and
  RemoveBadStartNode. Behaviour unchanged.
- Verified with 6000 random rounds of nodes and link tables (`LCS_PORT_TEST=1`) and a scripted session (11.2M port calls
  overall), 0 mismatches.
- Pitfall found on the way: `0x42200000` is 40.0, not 10.0. Check float literals with `struct.unpack` before porting.

## More CPed / CPlayerPed (9 Dec 2026, `pedx.rs`)
- 13 ports found by filtering the unported CPed functions for bodies without calls (`bl`/`blr`/PLT tail calls): SetPedStats,
  HoldPosition, UpdateHoldPosition, TeamId, Say, SetLookFlag, ForceStoredObjective, SetObjective, AdjustFrontSeatPosition,
  FinishDieAnimCB, HaveReachedNextPointOnRoute, and CPlayerPed MakeObjectTargettable / RemovePedFromMeleeList.
- Verified with 6000 random rounds (fake object and stats pools swapped in through their global pointer) and a scripted
  session (11.1M port calls overall), 0 mismatches.
- The remaining small CPed functions all call other game functions (animation, PLT helpers); porting them needs those first.

## CQuaternion (9 Dec 2026, `quat.rs`)
- 20 ports: Multiply, Add/Subtract and their operators, Scale/`*=`/`/=`, Invert, Normalise, GetLengthSquared, DotProduct, InitSlerp
  and both Slerp variants (they call the guest `sinf` / `acosf` through `call_f`). Fused multiply-adds follow the original
  instruction by instruction (`fnmsub` is `a*b - c`), and reads and writes keep their order so aliased results match.
- Verified with 6000 random rounds including aliased results, zero and negative-zero components, and a scripted session
  (14.0M port calls overall), 0 mismatches.
- Known difference outside the game's range: given a NaN input, the sign of the NaN result can differ (x86 operand order); the
  random test skips NaN inputs and parallel quaternions (inf * 0).

## CAnimBlendNode pose evaluation (9 Dec 2026, `anim2.rs`)
- 7 ports: Update (translation, rotation and the move to the next key frame), NextKeyFrame, FindKeyFrame, CalcDeltas,
  GetCurrentTranslation, GetEndTranslation and `operator-` of CompressedAnimVector (half-float subtraction, with the
  game's own float to half conversion: flush below 2^-14, saturate to infinity, truncated mantissa).
- Verified with 6000 random sequences (rotation only, translation, 0 to 8 frames, looped or not) and a scripted session
  (15.3M port calls overall), 0 mismatches.
- Pitfalls: ARM `b.hi` after `fcmp x, #0.0` also takes NaN (`hi()` in the file); and the test helper `pick()` returns 0
  one time in twelve, so a duration drawn with it made FindKeyFrame loop forever in the original as well (use `frnd`).
- Still recompiled C: the per-bone callbacks (NodeUpdateCallBack*) that apply these results to the skeleton.

## Per-bone pose callbacks (9 Dec 2026, `anim3.rs`)
- 5 ports: NodeUpdateCallBackSkinned / NonSkinned (blend the nodes of every association in play into the bone's frame, with the
  hemisphere flip for skinned bones), NodeUpdateCallBackOffscreen, RslAnimBlendNodeUpdateKeyframes, and
  CQuaternion::Get(RslMatrix *) (quaternion to matrix).
- Bones flagged 8 (velocity extraction, while the clump flag is set) are routed to the four velocity callbacks, which are still
  recompiled C (0x2e97e4, 0x2e9a88, 0x2e9dc8, 0x2ea0ac); the ports call them through their PLT entries so they can be ported later.
- Verified: 3000 random skeleton updates (up to 3 associations, 4 bones, flags 2/4, priority weights), shadow verification of
  both callbacks over every region they write (update data, first node of each association, the bone's frame), a direct
  original-vs-port comparison for UpdateKeyframes (its nodes are too many for regions), and a scripted session (16.6M port
  calls overall), 0 mismatches. The bone flags 8 path is not covered by the random test (it needs a clump).

## cWorldGeom::SetLodDistance / IsVisible (9 Dec 2026, `worldgeom.rs`)
- 2 ports. They fill and test the visible range `[near, far)` of a sector model instance. Behaviour unchanged.
- Finding: every caller is in the world builder (`cWorldGeom::Build`, `BuildCell`, `AddInstance`, `Save`, `Write`,
  0x389054..0x38f948), a script command, not in the render path. At run time the city is drawn from baked sectors, so
  these two cannot lengthen the draw distance; see `docs/LOD_PLAN.md` (re-baking the sectors) for that. A far scale
  tried here had no effect at run time and was removed.
- Verified with 6000 random rounds over a fake model map and model table (`LCS_PORT_TEST=1`) and a scripted street session
  (3.0M port calls overall), 0 mismatches. A model that is missing from the map falls back to the original (which
  would crash on its own).

## Small handling, vehicle and animation manager functions (9 Dec 2026, `vehx.rs`, `animmgr.rs`)
- 17 ports found by filtering for leaf functions: `cHandlingDataMgr::ConvertDataToWorldUnits`, `GetFlyingPointer`,
  `GetBoatPointer`, `CAutomobile` / `CBike` `ResetSuspension`, `CAutomobile::SetBusDoorTimer`, `SetTaxiLight`,
  `SetAllTaxiLights`, `CBike::Fix`, `CAnimBlendAssociation::GetNode` / `SetDeleteCallback` / `SetFinishCallback`, and
  `CAnimManager` `AddAnimBlockRef`, `RemoveAnimBlockRefWithoutDelete`, `GetNumRefsToAnimBlock`, `GetNumAnimations`,
  `IsAnimPlaying`. Behaviour unchanged.
- Verified with 6000 random rounds (fake animation manager, random handling and vehicle records) and a scripted street
  session (3.0M port calls overall), 0 mismatches. Most of these are not reached in a short session, so the random run is
  the real check.
- Not done here: the velocity-extraction bone callbacks, which are in the next section.

## Velocity extraction bone callbacks (9 Dec 2026, `velocity.rs`)
- 4 ports: `NodeUpdateCallBackWithVelocityExtractionSkinned` (0x2e9a88), `...With3dVelocityExtractionSkinned` (0x2e97e4),
  `...WithVelocityExtractionNonSkinned` (0x2ea0ac) and `...With3dVelocityExtractionNonSkinned` (0x2e9dc8). Behaviour unchanged.
  They blend the pose like the plain callbacks in `anim3.rs`, and collect the root motion of the associations flagged 0x40
  into the clump's velocity vector (`*(*CLUMP + 0x18)`). This completes the per-bone pose path: nothing in a skeleton
  update is recompiled C any more except the callers.
- Verified: shadow verification over the update data, the first node of each association, the bone frame and the velocity
  vector. 3000 random skeleton updates now also call one velocity callback per round (a fake clump, associations with
  flags 0x40 / 0x80, translation sequences, 2D and 3D, with and without associations), and a scripted street session
  (4.1M port calls overall), 0 mismatches. To check the test can fail, two formulas were broken on purpose: 1761
  mismatches, then restored.
- Pitfalls: `fcsel` with `-0.0` (a flag that is clear adds `-0.0`, which changes nothing as the sums start at `+0.0`), and
  the 2D skinned variant returns without writing anything when there is no association, while the non-skinned one still
  writes a zero pose. The 3D variants dereference the first association without a null check, like the original.

## Core queries: pool handles and sector list scans (9 Dec 2026, `worldq.rs`)
- 12 ports of functions the whole game calls constantly: `CPools::GetPedRef` / `GetPed`, `GetVehicleRef` / `GetVehicle`,
  `GetObjectRef` / `GetObject` (handle to object and back), `CGame::CanSeeOutSideFromCurrArea` / `CanSeeWaterFromCurrArea`,
  `CPhysical::RemoveRefsToEntity`, and the sector scans `CWorld::FindObjectsInRangeSectorList`,
  `FindObjectsOfTypeInRangeSectorList` and `CastShadowSectorList`. Behaviour unchanged.
- `Get*Ref` recovers an index from an object address with the multiplicative inverse of the odd part of the object size
  (0x6fb586fb586fb587 for the 0xdc0-byte ped, 0x2fdeb2fdeb2fdeb3 for the 0x7b0 vehicle, 0x6f96f96f96f96f97 for the 0x270
  object), after an arithmetic shift by 6 or 4. The multiplication is 64 bit and wraps; only the low 32 bits are used.
- `Get*` does not bounds-check the index against the pool size (only the flag byte), like the original.
- The scans mark every visited entity with the scan code (entity +0x78) even when it is out of range or of another type, so
  an entity is visited once per scan. `FindObjectsOfType` compares the entity's i16 type sign-extended with the 32-bit argument.
- Verified with 6000 random rounds (fake pools with random flag bytes, stale / negative / garbage handles, lists of up to
  12 entities with random scan codes, 2D and 3D, with and without an output array) and a scripted street session
  (2.8M port calls overall), 0 mismatches. Breaking three conditions on purpose gave 1651 mismatches; a boundary-only
  change (`<=` for `<` in the radius test) was not caught, as exact ties never happen with random floats.
- Verified lists are limited to the first 600 entities, and an output array over 8000 entries falls back to unchecked.

## Entity lists (9 Dec 2026, `worldadd.rs`)
- 5 ports: `CWorld::Add` / `Remove` (0x37359c, 0x373250), `CPhysical::AddToMovingList` / `RemoveFromMovingList`
  (0x34842c, 0x348484) and `CPhysical::Remove` (0x347d78). They link and unlink pool nodes (`CPtrNode`, 0x18 bytes, and
  `CEntryInfoNode`, 0x28 bytes) and call the recompiled pool functions (0x357104 new, 0x35719c / 0x3331cc delete), the
  streaming reference counter (0x30f948) and the entity's own virtual Add / Remove. Behaviour unchanged.
- `CWorld::Remove` removes every node of the entity from its big-building list, not just the first.
- **Not shadow-verified at run time.** A shadow run cannot undo pool allocations, so the ports do not use `LCS_RS_VERIFY`.
  Instead `rt/porttest.c` builds 3000 random worlds (entities with random flags, nodes allocated from the real pool
  functions on fake pools, hand-built sector entry chains), runs the original on a copy and the port on another copy of the
  same snapshot, and requires the whole arena (lists, nodes, both pools, even stale bytes) to be identical. Two
  conditions broken on purpose gave 77 differing runs.
- The path where the entity's flags request a model reference (flags bits 2-3 = 1, which calls the streaming counter) and
  the virtual Add / Remove path are not in that test, since their callees cannot be repeated on a copy. They were exercised
  in a 3000-frame street session (10M verified port calls overall, no exception, normal render).

## CEntity::Add (10 Dec 2026, `worldadd.rs`)
- `CEntity::Add` (0x3321bc): calls the entity's virtual `GetBoundRect` (vtable slot 0x48), which returns four floats in
  s0..s3 as (min x, max y, max x, min y), and puts the entity into the sector list of every 40-unit sector the rect touches
  (a 100 x 100 grid centred on the origin, cell = `(v / 40 + 50)` truncated, then clamped to 0..99). The sector that holds the
  rect's centre gets the entity in the "centre" list, all others in the "other" list; which list depends on the entity type
  (flags +0x58 bits 1-3, 1..5): offsets `0x00 0x28 0x38 0x18 0x48` for the centre and `0x08 0x30 0x40 0x20 0x50` for the rest
  (jump tables at 0x23a37d and 0x23a378). Each insertion allocates a `CPtrNode` and links it at the head of the list.
- A type outside 1..5 reads address 0 right after allocating a node in the original, and does the same here.
- Verified like the other list ports: 1500 random worlds (entities of every type, rects from far outside the grid to
  inside one sector, empty rects, existing lists), original on one copy and port on another copy of the same snapshot, the whole
  arena including all 10000 sectors identical; 1395 of the rounds changed the world. Breaking the centre test and the row clamp
  on purpose gave 900 differing runs. The test stands in for the virtual call with a host thunk (`rt_thunk`).
  Street session: 3000 frames, 10M verified port calls from other ports, no exception, identical frame.

## CEntity::Remove (10 Dec 2026, `worldadd.rs`)
- `CEntity::Remove` (0x332418) walks the same sectors as `Add` (same bound rect, same centre / other lists per entity type, same
  jump-table offsets: the tables sit at 0x23a387 and 0x23a382 here, 0x23a37d and 0x23a378 in Add) and removes **every** node
  of the entity from each list, freeing it with the pool's delete (0x35719c). Add and Remove now share `bound_cells` and
  `each_sector_list`.
- For an invalid type (not 1..5) the original does not reset its list register and reuses the one from the previous sector,
  or the caller's x28 in the first sector; the port keeps the same slot variable (undefined behaviour either way).
- Verified with the same differential test as Add: for each of 1500 random worlds the entity is added once or twice with the
  original, its rect is sometimes moved (so the removal walks sectors where it is missing), and the original and the port
  each remove it from a copy of the same snapshot; the whole arena must be identical. 1288 rounds removed something. Breaking
  the head update gave 881 differing runs. Street session: 3000 frames, 9.8M verified port calls from other ports, no exception.
- Run-to-run note: now and then the host fails at start-up with "cannot map libopenal.so at its link base 0x210000000"
  (seen twice, never twice in a row); starting again works.

## Fix: pedestrians processed twice (10 Dec 2026, `worldadd.rs`)
- **Symptom (reported while playing at 60 and 120 fps):** some pedestrians animated about twice as fast (a carjacked driver
  stepped out before Toni's throw animation had played), and some cars and helicopters lunged at the player.
- **Cause:** `CWorld::Remove` decides whether to take the entity out of the moving list with the same test as `Add`. Its code
  ANDs two immediates, `0x1ffffffff800` and `0xfffff00000000fff`, and I reduced them by hand to `0x1fff00000800`; they reduce
  to `0x100000000800` (bits 11 and 44, as in `Add`). Entities with a flag in bits 32-43 were therefore never removed, their node
  stayed in the list, and when the pool slot was reused the same entity was in the list twice, so `CWorld::Process` ran
  `UpdateAnim` and `ProcessControl` twice per frame for it. About 5 of 22 nearby pedestrians were affected, and it was
  independent of the frame rate.
- **How it was found:** `--verbose` logs `movlist: N nodes, M entities listed again`, and a per-group measurement of the animation
  step per real second showed 2.0 for those pedestrians and 1.0 for the player. With the original recompiled list functions
  there were no duplicates, and bypassing the ports one by one (then `CWorld::Remove` alone) isolated it.
- **Why the test missed it:** the random worlds almost never set a flag in bits 32-43 (only bit 40 was drawn, rarely). The generator
  now draws random bits 32-43 and 48-63. With the old mask the test now reports 98 differing runs; with the fix, 0.
- **Lesson:** compute immediates with a script, not by hand (`python -c "print(hex(a & b))"`), and give random tests every bit
  the code can look at, not just the ones it is expected to.
- After the fix, at 30, 60 and 120 fps: no entity listed twice in the moving list, and every nearby pedestrian's animation
  advances 1.0 s per real second.

## CPhysical control and collision bookkeeping (10 Dec 2026, `physics2.rs`)
- 5 ports: `CPhysical::ProcessControl` (0x348d74), `CheckCollision` (0x34a148), `CheckCollision_SimpleCar` (0x349ff0),
  `AddCollisionRecord` (0x34dd44) and `AddCollisionRecord_Treadable` (0x34dd20). Behaviour unchanged. Every constant (the flag
  mask `0xfffffffdffed6fff`, the float immediates) was computed with a script from the assembly.
- `ProcessControl`: clears the per-frame state, puts bodies that have hardly moved for 11 frames to sleep (it averages the last
  speeds, compares the squared speed with `(timestep * 0.003)^2`, and stops them with the stop vector), then calls
  `ApplyGravity` (still recompiled) and applies the damping `powf(damping, timestep)` (or `powf(1 - speed * damping, timestep)`
  with 0.99 on the turn speed when the damping is 0.1 or less) to the speeds and forces. The NEON `fmla` lane operations are fused
  multiply-adds (`fma(x, x, y * y)`).
- `CheckCollision`: bumps the global scan code (0xffff wraps through `ClearScanCodes` to 1), clears flag 0x400, and asks each sector
  the object is in, stopping at the first that reports a collision.
- `AddCollisionRecord`: marks both objects, stores the time, and records the other entity (at most 7) when the object keeps
  collision records; a kind-2 other entity is told through virtual slot 0xa0.
- **Verification.** `ProcessControl` and `AddCollisionRecord` are shadow-verified over the fields they write; `ProcessControl` is
  not verified when `ApplyGravity` would probe the ground under the player's vehicle (it marks entities with the scan code, which a
  second run would see), and `AddCollisionRecord` not when the other entity is kind 2 (its virtual notice would run twice).
  `rt/porttest.c` runs 8000 random rounds with every flag bit random (including the kind, sleep and record bits), tiny and large
  speeds around the sleep limit, damping above and below 0.1 and stale collision lists. `CheckCollision` is compared original
  against port on copies of the same entity: the plain variant only with no sector (it needs a real model once it has one), the
  simple-car variant with up to four empty sectors; the 0xffff wrap is left out there because it clears the real world.
  Mutations (plain multiply-add instead of fma, a record limit of 7 instead of 6, clearing the wrong flag) gave 135 shadow
  mismatches and 1928 differing CheckCollision runs. Street session at 30, 60 and 120 fps: 19M, 55M and 124M verified port calls,
  0 mismatches, no exception, no entity listed twice in the moving list.
- Not ported: `ApplyGravity` (function-local statics with guards and a ground probe), `ProcessCollision`, the sector-list collision
  functions, `ApplyCollision*` and `ApplySpring*`.


## Small pure functions (22 Dec 2026, `small.rs`)

Eleven leaf functions with no calls: `CStats::ConvertToMins/ConvertToSecs`, `CClock::GetGameClockMinutesUntil/From` (read the clock bytes
through GOT 0x770 / 0x788), `CRange2D::IsInRange`, the three `IsFullyOpen` of `CDoor`, `CTrainDoor` and `CFerryDoor` (identical code), and
`CCollision::TestSphereSphere` (fused multiply-add in the original order). Comparisons follow the ARM64 flags, so NaN fails every test as in the
original (`b.le`/`b.pl` skip on unordered, `cset mi/ls` give 0).
`game/porttest.c` `test_small` runs 20,000 rounds with edge values (59/60/119/120 seconds, negative and `INT_MIN`, NaN and infinities, clock bytes above 23/59,
upper bits in the hour argument). Mutations (min 58 instead of 59, `-0.4` instead of `-0.5`, `>=` instead of `>`, `<=` for the range, a plain multiply-add)
gave 3,495 shadow mismatches in 25 s; the unmodified port gives 0 over 15.5M verified calls. Built on Linux (Ubuntu 24.04), lift 190 s plus 6 files compiled.

### CPad getters without a key binding (`padraw.rs`)

52 functions: d-pad and stick reads, the menu edge detectors (`Gui*`, `GetAnaloguePad*`), camera and sniper look, car gun,
`DoubleJump`, `Clear`. Shadow and random test (6,000 rounds, both d-pad modes) on an Intel Mac: 10,559,386 verified calls in
the whole run, 0 mismatches (22 Dec 2026).

### cAudioManager and CGarage (`audio.rs`, `garage.rs`)

32 audio functions (volume and pan maths, entity and mission audio bookkeeping, crime ageing, skid values) and 30 garage
functions (door state, collect-these-cars lists, point-in-garage tests). Shadow and random test (4,000 rounds) on an Intel
Mac: 10,789,423 verified calls in the whole run, 0 mismatches (22 Dec 2026). The random test uses only finite values for
the camera and points of `GetDistanceSquared` and `TranslateEntity`: with NaNs of both signs their results differ from the
original in the NaN's sign bit.

### CStats and CRadar (`stats.rs`, `radar.rs`)

43 statistics functions (records, counters, favourite radio station, criminal rating) and 15 radar functions (creating and
changing blips, radar/world transforms, the blip part of a save). Shadow and random test (4,000 rounds) on an Intel Mac:
11,051,810 verified calls in the whole run, 0 mismatches (22 Dec 2026). `FindCriminalRatingNumber` reads counters that the
test sets to small values; the radar transforms are tested with finite inputs.

### CDebug, CTheZones, CPhoneInfo and CSprite2d (`debug.rs`, `zones.rs`, `zonetree.rs`, `phone.rs`, `phoneupdate.rs`, `sprite.rs`, `spritedraw.rs`)

All 104 functions of these classes are Rust (two `CSprite2d::Draw` variants are the HUD ports in `hud.rs`): 48 leaf
functions first, then the 54 that call other functions or were left over.

Leaf functions use `change!` (`change.rs`), which compares with the original under `LCS_RS_VERIFY=1`. Functions that
call the renderer, audio, pads or allocators use `effect!` (`effect.rs`) and have no shadow run; `porttest.c` runs each
against the original on the same memory with those callees replaced by recorders, and compares the calls, the memory and
the result. Intel Mac, 22 Dec 2026: 0 mismatches, 13,497,606 verified calls in the whole run. Not checked: Linux and
Windows builds, and what the screen shows while playing.

### CCollision, CWaterLevel, CPathFind, CPickups, CFerry, CColStore, CTexListStore and CModelInfo (`collision.rs`, `water.rs`, `pathfind.rs`, `pickups.rs`, `ferry.rs`, `colstore.rs`, `texlist.rs`, `modelinfo.rs`)

218 functions. Not ported (12): `CCollision::Init`, `Shutdown`, `SortOutCollisionAfterLoad`; `CWaterLevel::RenderWater`,
`RenderTransparentWater`; `CPathFind::PreparePathDataForType`, `Write`; `CPickups::DoPickUpEffects`, `RenderPickUpText`;
`CFerry::ProcessControl`, `Init`, `Write`.

The port tests of these classes are in `game/porttest_collision.c`, `porttest_path.c` and `porttest_model.c`, with a
shared harness in `porttest_fx.h` / `porttest_fx.c`. Intel Mac, 23 Dec 2026: 0 mismatches, 13,476,541 verified calls with
the port tests, 7,587,281 without them. Limits:

- The scripted session only reaches a few seconds of gameplay (no walking or driving), so most of these functions are
  checked by the random tests, not by real game data.
- Road switching, level marking and flood fill list the whole node array as written; on the real map that is likely too
  large for the verify scratch buffer, so the start-up test is their main check.
- `AllocatePathFindInfoMem` is only checked for zeroed buffers of the expected size, and `PreparePathData` runs against a
  fake per-type step.
- `CrossProduct` treats any NaN as equal to any NaN under verification (the sign bit depends on the compiler's FMA
  operand order).
- Not checked: Linux and Windows builds, what the screen shows while playing, and `engine/prebuilt` (not rebuilt).

### CDamageManager, CCullZones, CWanted and CWeather (`damage.rs`, `cullzones.rs`, `wanted.rs`, `weather.rs`)

73 functions. Not ported: `CWeather::RenderRainStreaks`.

The port tests are in `game/porttest_game.c`. Intel Mac, 23 Dec 2026: 0 mismatches, 13,599,389 verified calls with the
port tests, 7,690,227 without them. A value changed on purpose in `cullzones.rs`, `wanted.rs` and `weather.rs` showed up
as mismatches. Not checked: Linux and Windows builds, what the screen shows while playing, and `engine/prebuilt` (not
rebuilt).

### CAccidentManager, CRestart, CPacManPickups and CTrafficLights (`accident.rs`, `restart.rs`, `pacman.rs`, `trafficlights.rs`)

Not ported: `CTrafficLights::ScanForLightsOnMap` and `DisplayActualLight`.

The port tests are in `game/porttest_small.c`. Intel Mac, 23 Dec 2026: 0 mismatches, 13,924,692 verified calls with the
port tests. Not run for this batch: verification without the port tests, plain runs, Linux and Windows builds.

### CDarkel (`darkel.rs`)

14 functions: kill frenzy start, update, kill and car counting, the weapon swap at the end. Not ported:
`CDarkel::DrawMessages` and `DrawTimer` (they print through `CFont::PrintString`, which the host menu hooks).

The port tests are in `game/porttest_darkel.c`. Intel Mac, 23 Dec 2026: 0 mismatches, 14,084,075 verified calls with the
port tests, 7,801,966 without them. Values broken on purpose in `darkel.rs` showed up as mismatches. Limits: the
multiplayer frenzy is only tested with a text lookup that succeeds; no rampage has been played. Linux and Windows builds
and `engine/prebuilt` were not rebuilt.

### CWeaponEffects, CProjectileInfo, CGameLogic and CPlayerInfo (`weapon_effects.rs`, `projectile.rs`, `gamelogic.rs`, `playerinfo.rs`)

52 functions: the target marker, projectiles (create, remove, range query), the clock and the taxi short cut with its
save block, and the player's record (save and load, wasted and busted, the search for a car to take). Not ported:

- `CWeaponEffects::Render` and `DrawBoxCrossHair`
- `CProjectileInfo::AddProjectile` and `Update`
- `CGameLogic::Update`, `UpdateShortCut` and the two `RestorePlayerStuffDuringResurrection` functions
- `CPlayerInfo::Process` and `MakePlayerSafe`

The port tests are in `game/porttest_batch1.c`. Intel Mac, 23 Dec 2026: 0 mismatches, 14,277,715 verified calls with the
port tests, 7,889,072 without them. Values broken on purpose in each of the four files showed up as mismatches. Limits:
`CPickups::PassTime` and `CTimer::Update` run for real under `PassTime` and `SortOutStreamingAndMemory`, so their effects
are not compared; `ClearScanCodes` on a wrapped scan code is not tested; dying, rockets and the taxi short cut have not
been played. Linux and Windows builds and `engine/prebuilt` were not rebuilt.

### CStateTracker, CRadar logic and small CStats functions (`statetracker.rs`, `radar_state.rs`, `stats.rs`)

41 functions: the renderer's cache of GL vertex attribute and buffer bindings (all of `CStateTracker`), clearing,
restyling and loading radar blips, the radar colours, the cached camera angle, the streaming of the map tiles, and ten
setters and getters of `CStats`. Not ported: the other 21 `CRadar` functions (mostly drawing) and `CStats::Init`, the
radio station list, the two rating strings and `SaveStats`/`LoadStats`.

The port tests are in `game/porttest_batch2.c`. Intel Mac, 23 Dec 2026: 0 mismatches, 14,612,653 verified calls with the
port tests (tree holding only this batch), 7,892,242 without them (tree with other uncommitted work too). Values broken
on purpose in each of the three files showed up as mismatches; the first such run missed a broken comparison in
`statetracker.rs` until the test refreshed the cached state before every case. Limits: GL calls, `RemoveMapSection` and
`CCamera::GetLookDirection` are recorders in the tests; the screen was not compared by eye. Linux and Windows builds and
`engine/prebuilt` were not rebuilt.

`tools/rust_progress.py` now also counts `query64!`, `empty!` and macro calls split over lines, which adds 22 functions
ported earlier (the `CPacManPickups` stubs among them).

### CRadar drawing (`radar_draw.rs`, `radar_state.rs`)

18 functions: loading and freeing the radar's textures, its frame update and range, the blips (sprites, height marks,
3D markers, fading at the edge), the player arrow, the legend with its text, the clipping and drawing of map tiles,
`Initialise` and `ClearBlipForEntity`. That is the rest of `CRadar` except `DrawRadarMap`, `DrawRadarMask` and
`TransformRadarPointToScreenSpace`, which the HUD code hooks. The modern HUD tells blips from map corners by the
address the screen transform is called from, so the port passes the original's addresses.

The port tests are in `game/porttest_batch3.c`. Intel Mac, 23 Dec 2026: 0 mismatches, 14,660,299 verified calls with the
port tests and 7,896,997 without them (tree with other uncommitted work too). One value or condition broken on purpose
in each of the 18 functions showed up as a mismatch; two of them (blink timing) only after the test got the exact limits.
The radar was compared by eye with a build from before the port, in both HUD styles, standing next to a car. Limits: the
menu map and its legend have not been looked at; the port tests keep the screen transform on its menu-map path and fake
3D markers, textures, render states and the player queries; printed legend text is not compared (the string is left
empty), only which text is looked up. Linux and Windows builds and `engine/prebuilt` were not rebuilt.

### Model infos (`modelinfos.rs`)

89 functions of `CBaseModelInfo`, `CElementGroupModelInfo`, `CSimpleModelInfo`, `CTimeModelInfo`, `CMloModelInfo`,
`CPedModelInfo` (with the ten-sphere hit collision model), `CWeaponModelInfo` and `CXtraCompsModelInfo`. Not ported:

- `CBaseModelInfo::GetColModel`, `GetColModelPtr`, `Init2dEffects`, `SetTexList`, `AddRef`, `RemoveRef`,
  `CSimpleModelInfo::Init`, `CWeaponModelInfo::Init`, `GetWeaponInfo` and `CElementGroupModelInfo::FillNodeArray`:
  the older port tests replace these callees, and a ported function cannot also be replaced.
- `CBaseModelInfo`'s deleting destructor (a trap).
- `CVehicleModelInfo` (51 functions, a batch of its own).

The port test is `game/porttest_models.c` (3,000 random rounds, renderer, streaming, animation and allocator callees
replaced by recorders). Linux (Linux Mint, x86_64), 24 Dec 2026: 0 mismatches, 6,932,276 verified calls with the port
tests. It found one real bug: `CPedModelInfo::DeleteRslObject` clears the collision model pointer with chunk files too.
Seven values or conditions broken on purpose each showed up as a mismatch. A scripted new game (teleported to a street
in Portland, 14,000 frames) ran with 84,429,317 verified calls, 0 mismatches, and a plain run of the same script exited
cleanly. Limits:

- Only those seven functions were mutation checked, not all 89.
- Which of these functions the scripted session called is not known (ports with side effects have no shadow run), and
  nobody has walked, driven or looked at the screen beyond one screenshot.
- Windows and macOS builds and `engine/prebuilt` were not rebuilt.

## CStreaming: requests and removal

`streaming.rs` ports 25 functions: `RequestModel`, `RemoveModel`, the "no longer needed" calls, the request list,
channel flushing, unused model and building removal, the initial loads and the save block. Tested by
`game/porttest_stream.c` (random records and lists, callees recorded; five deliberate mistakes were all reported).
`RequestModel` hands over to the original while the world stream object does not exist yet. Four ports are also
recorded by older tests through `porttest_faked()`.

## CStreaming: eviction and loaded vehicles

29 more functions in `streaming.rs`: what is still wanted by requested models, the least used and unused model and
texture list removal, the ring of 20 loaded vehicles, `RequestAllModels`, and the functions that are empty in this
build. Tested by `game/porttest_stream.c`; seven deliberate mistakes were all reported (one only after the fake
`RemoveModel` learned that removing a model can free another). Not ported: `RegisterInstance` and the other
register functions that the older tests replace.

## CStreaming: reading and converting

11 more functions in `streaming.rs`: choosing the next file on the disc, the two read channels,
`LoadAllRequestedModels`, retrying after an error, and turning a read buffer into a model, texture list, collision
file or animation block (from a stream or a relocatable chunk). Tested by `game/porttest_stream.c`; nine deliberate
mistakes were all reported (the image offset one only after the test learned to hit the exact boundaries).

## CStreaming: buildings, objects and surroundings

14 more functions in `streaming.rs`: throwing out buildings and objects (by level, by area, by distance from the camera
or the player, everything), the island models, `ReInit`, and requesting or creating what is around a position. Tested by
`game/porttest_world.c`. Kept as in the original: `DeleteRslObjectsInOverlapSectorList` stops after the first object that
is far in x, but goes on after one that is far in y.

## RslMatrix and RslNode

24 functions in `rsl.rs`, the first of the RenderWare-like library inside `libGame.so`: matrix scale, translate, rotate,
multiply, transform, invert and point transforms, quaternion rotation, and the node (frame) hierarchy with its world
matrices. All but the three that walk the tree are shadow-verified under `LCS_RS_VERIFY=1`. Tested by
`game/porttest_rsl.c`.

## CWorld: areas and ground height

22 functions in `worldarea.rs`: setting peds and cars on fire and choking peds in an area, clearing cars and peds from a
box, putting out car fires, calling off a police chase, putting fallen peds and cars back on a path node, the detonator,
removing the static map objects, and the height of the ground or roof at a point. They call into unported code, so they
are not shadow-verified; `game/porttest_area.c` runs each next to the original with the callees replaced by recorders.

## CWorld: searches

17 functions in `worldfind.rs`: finding the entities in range of a point, of one model, touching a sphere, a box or a
turned box, and mission entities in a box; dropping every reference to a deleted entity; and six functions that are empty
in this build. Tested by `game/porttest_area.c`; not shadow-verified.

## MP3 decoding (mpg123)

`mp3.rs` replaces `libVendor_mpg123.so`, which is no longer translated. It implements the 12 `mpg123_*` functions the
game imports (bound in `game/mp3.c`) on the pure Rust decoder `nanomp3`, with libmpg123's gapless trimming from the
`Info` frame. Compared on the 21 streams of `data_music.wad` against the translated library
(`LCS_MP3_DUMP=<folder> lcs --radio-probe`): the PCM of a stream played from the start has the same length and differs
by at most 1 per sample. After a jump the first fraction of a second differs, and going back to the start no longer
plays the extra frame the old library produced.

The committed `prebuilt/` libraries do not contain these functions yet: rebuild them before building without cargo.

## Texture PNGs (libpng)

`png.rs` ports `prepareForUploadPNG` (`0x598310`), the only caller of libpng, onto the Rust decoder `zune-png`.
The port was compared with libpng on 729 files (all identical) before the original was removed (`replaced` in `game/patches.toml`; the probe is in the history at `ba3ab3f`).
description: 729 of 729 PNGs of an installed game were identical (none of them 16 bits per channel). libpng is still
translated, only unused; dropping it needs a way to leave functions out in `lift.py`.

## zlib

`zip.rs` ports `Inflate` (`0x526d78`) and `Deflate` (`0x3868b4`) onto `miniz_oxide`. Before the originals were removed, `Inflate` returned the same code and bytes in 2000 cases and every `Deflate` result read back to its input (probe in the history at `ba3ab3f`). The telemetry code still calls the translated zlib.

## Dropped functions

`drop` in `game/patches.toml` lists functions that `lift.py` translates as a trap only: 3423 regions (117635 of
1329933 instructions) that `python tools/dead_code.py <libGame.so>` finds unreachable. Rerun it after changing the
engine or the host, since an address they start to call by number counts as reachable only once it is written down.
A wrong entry shows up as `GUEST TRAP ... dropped function`; take it off the list and rebuild.

## Switched off functions

`stub` in `game/patches.toml` lists functions translated as "return 0": the Social Club network calls (sign-in, cloud save, telemetry, title files). The session was already offline; this keeps the game from starting any of them.

## Gangs, explosions, fires, garages, planes, population, vehicles, pads and peds (29 Dec 2026)

- `gangfire.rs`, `garplane.rs`, `vehpad.rs`, `pedstate.rs`, `pedwork.rs`: 118 ports, each file with a test of the same
  name in `game/porttest_*.c` (3000 random rounds, original against port, callees recorded), 0 failures.
- One scripted game run per batch. Save/load, missions and combat were not tested.
- Skipped: `CGarages::SetupAnyGaragesForThisIsland` and `CPopulation::RemovePed` (older tests use them as recorders);
  `CPed::CheckForGunShots` and `RequestDelayedWeapon` (they need recorders for the ped pool and model streaming).

## Vehicles, peds, camera, entities, objects and file/cutscene handling (29 Dec 2026)

- `vehicles_1..4.rs`, `peds_1..3.rs`, `world_1..4.rs`: 275 ports, each file with a test of the same name in
  `game/porttest_*.c` (3000 random rounds), 0 failures after merging; one scripted game run. Save/load, missions and
  combat were not tested.
- A port that another file's test records calls `porttest_hook` first (`game/porttest_fx.c`); a recorder that two test
  files need is a FAKE in one and a case of `porttest_<file>_fake` in the other.
- `peds_4.rs`: 19 more ports.
- `umd.rs`: `cUmdStream::UmdThread` is rewritten, not just ported. The original takes the head of its empty queue for a
  request when `cUmdStream::Wait` signals it just after the last read, and crashes. Two scripted game runs finished.
- `misc_1.rs`: 31 leaf functions (31 Dec 2026), 0 failures in 3000 rounds, one scripted game run.
- `misc_2.rs`, `misc_3.rs`: 81 more leaf functions, 0 failures in 3000 rounds each, one scripted game run per batch.
- `misc_4.rs`, `misc_5.rs`: 20 larger leaf functions (140 instructions on average), 0 failures in 3000 rounds each, one scripted game run per batch.
- `misc_6.rs`, `misc_7.rs`: 30 more small functions, 0 failures in 3000 rounds each, one scripted game run per batch.

### Pools, messages, car checks, visibility (`misc_8.rs`)

`operator new`/`delete` of `CPtrNode`, `CEntryInfoNode`, `CBuilding`, `CTreadable` and `CDummy`; `CMessages` clearing and button icons; `CStuckCarCheck`, `CUpsideDownCarCheck`; four `CVisibilityComponents` functions (20 in all). Random test with 0 failures (deliberate mistakes were caught), three scripted runs into gameplay on Windows finished (these ports are not shadow-verified, and whether they were called there is not checked). Not yet played by a person.

### Keys, references, shadows, menu and particle objects (`misc_9.rs`)

`CKeyGen`, `CReferences::Init`, `CRenderer::ClearForFrame`, shadow and car generator registration, `CWaterCannons::Init`, `CWindModifiers`, `cHSV`, `cJoyPad::Open`, `COcclusion::OccluderHidesBehind`, two `CMenuManager` functions, `CHud::SetBigMessage` and `CParticleObject` set-up and removal (16 in all). Random test with 0 failures (a deliberate mistake in each was caught), three scripted runs into gameplay on Windows finished (these ports are not shadow-verified, and whether they were called there is not checked). Not yet played by a person.

### Larger core functions (`core_1.rs`)

`CPhysical::Add`, `CWorld::CastShadow`, `CPed::SetObjective(eObjective, CVector)`, `CPed::SelectGunIfArmed`, `CCarCtrl::SteerAICarWithPhysics` and `CPopulation::RemovePedsIfThePoolGetsFull`. They have side effects and are not shadow-verified. Random test against the originals (4,000 rounds) with 0 failures, deliberate mistakes in all six caught; three scripted runs into gameplay on Windows finished. Not yet played by a person.

### Couples, tyres, sirens, explosions and sexy cars (`core_2.rs`)

`CPopulation::ChooseCivilianCoupleOccupations`, `CPed::DeadPedMakesTyresBloody`, `CWorld::MakeSirenList`, `CWorld::TriggerExplosion` and `CPed::LookForSexyCars`. Not shadow-verified. Random test against the originals (4,000 rounds) with 0 failures, a deliberate mistake in each caught; three scripted runs into gameplay on Windows finished. Not yet played by a person.

### Objectives, vehicle occupants and water on fire (`core_3.rs`)

`CPed::ClearObjective`, `CVehicle::CanBeDeleted`, `CVehicle::SetDriver`, `CVehicle::SetupPassenger` and `CFireManager::ExtinguishPointWithWater`. Not shadow-verified. Random test against the originals (4,000 rounds) with 0 failures, a deliberate mistake in each caught; three scripted runs into gameplay on Windows finished. Not yet played by a person.

With `LCS_RS_VERIFY=1` this test reports differences in `CPhysical::ApplyTurnForce`, which `SetDriver` calls: its random data produces NaN there, and the ports give NaN with the other sign bit. Gameplay runs report none.
