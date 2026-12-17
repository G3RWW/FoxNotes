# FoxNotes build handoff

Status: active
PC: Umbra
Updated: 2026-12-17T20:25:24Z
WIP branch: none

## Where the build is
Step 1 (fresh project on the current stack) not started. The loop on Umbra only waited for the 5-hour limit and built nothing yet.

## Next action
Start step 1: create the fresh Tauri 2.13 + Solid 2 + Vite 8 + TS 7 project per TECH.md, porting reference/old-scaffold/.

## Notes
- Owner rules for the loop: pause at 60% of the 5-hour limit, stop at 60% weekly used, merge chunks once Biome and tests pass.
- Android SDK/NDK, phone and signing keys still need the owner.
