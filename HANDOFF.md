# FoxNotes build handoff

Status: free
PC: Umbra
Updated: 2026-12-29T09:22:42Z
WIP branch: none

## Where the build is
Steps 1-8 are done on Windows except the items marked "later" or "Waiting on owner" in PROGRESS.md. Done and merged on 2026-12-29: note dates (step 3), reopening drawings and layer controls (step 8), and the first Android build (step 1). No chunk is in progress.

## Next action
On a PC with the Android tools: open a vault on Android (the Storage Access Framework backend behind `VaultStorage`, step 2 in PROGRESS.md; TECH.md names `tauri-plugin-android-fs` with our own Kotlin plugin as the fallback).
On a PC without them: take a Windows item instead, such as graph local depth, filters and pan (step 8), or view filters and editing cells (step 7).

## Notes
- Only Umbra has the Android setup (ANDROID_HOME, NDK_HOME, JAVA_HOME, Rust targets, Developer Mode). It does not come with GitHub. Its C: drive is nearly full (about 14 GB free); an Android build needs about 15 GB.
- The Android app has never been started on a phone. The owner was given the steps for USB debugging; no phone was connected yet. The test APK is on Umbra only: C:/fn-target/FoxNotes-test.apk.
- Workers: never above Opus 5.6 at medium effort. Stop the loop at 40 % of the weekly limit; pause at 60 % of the 5-hour limit.
- Not tried in the real Windows app window: note dates and sorting, "Add dates to old notes" (use a copy of a vault), Meeting note, reopening drawings, layer controls, a real pen, PSD files from Photoshop or Clip Studio.
- Open decisions are under "Waiting on owner" in PROGRESS.md.
