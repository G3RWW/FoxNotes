# 7. Tools setup

**What you'll learn:** which tools are needed to build FoxNotes on Windows, what each one is for, and how to check a version.

## Do not install yet

You do not need any of this to read the course, review PRs on GitHub or watch Claude build. Install only when you want to run the app on your own PC.

The versions below are from TECH.md, researched on 2026-12-17. Versions change. **TECH.md is the source of truth**: the owner or Claude will confirm the versions there before anything is installed. If this page and TECH.md differ, TECH.md wins.

## For Windows

| Tool | What it is for | Version (TECH.md) |
| --- | --- | --- |
| **Git** | Saves history, talks to GitHub (chapter 2). | any recent |
| **GitHub CLI (`gh`)** | Log in to GitHub and open PRs from the terminal. Already logged in on the owner's PCs. | any recent |
| **Node.js** | Runs the TypeScript build tools (Vite, Vitest, Biome). Comes with **npm**. | 24 LTS (needs 22.12 or newer) |
| **Rust**, via **rustup** | The compiler for the backend. **rustup** installs and updates Rust, and comes with **cargo**. | latest stable |
| **Visual Studio Build Tools** with the C++ workload | Gives Rust the Microsoft linker it needs on Windows. A **linker** joins compiled pieces into the final `.exe`. | MSVC Build Tools |
| **WebView2** | The system web view the app is shown in. Already built into Windows 11, nothing to install. | Evergreen |
| **Tauri CLI** | The `tauri` command: dev, build. It is an npm package (`@tauri-apps/cli`), so it arrives with `npm install`, not separately. | 2.13.x |

TECH.md also notes: build with the environment variable `CARGO_TARGET_DIR=C:/fn-target`, because the repo's path is too long for the linker. An **environment variable** is a named setting that programs can read.

## For Android

Only needed on a PC that builds the Android app. The settings stay on that PC; they don't come with GitHub.

| Tool | What it is for |
| --- | --- |
| **Android Studio** | Brings the Android SDK tools and a bundled Java (its "JBR"). |
| **SDK Platform 37**, Build-Tools, Platform-Tools, Command-line Tools | The Android pieces the build uses. SDK means Software Development Kit. |
| **NDK** (latest stable) | Lets Rust code be compiled for Android. |
| **Rust targets for Android** | Added with `rustup`: `aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android`. |
| Environment variables `ANDROID_HOME`, `NDK_HOME`, and `JAVA_HOME` | Tell the tools where those things are. |
| **Developer Mode** in Windows settings | Lets the build make symbolic links: small files that point to another file. |

Connecting a phone is an owner-only job: Claude records such jobs under "Waiting on owner" and carries on with other work.

## Try it: check what you already have

These commands only print a version. A "not recognized" error just means it is not installed.

```powershell
git --version
gh --version
node --version
npm --version
rustc --version
cargo --version
```

Compare with the table. `rustc` is the Rust compiler itself, `cargo` is the Rust package manager.

To update Rust later: `rustup update`.

## How to install, when you decide to

1. Ask Claude: "Check TECH.md and tell me exactly what to install for Windows, in order." It will give you current links.
2. Install one tool at a time. After each, close and reopen PowerShell, then run its `--version` check.
3. Keep Visual Studio Build Tools' C++ workload ticked in the installer.

Do not install things from random websites. Use the official sources linked from TECH.md.

## Next

Next: [08 Working with Claude](08-working-with-claude.md)
