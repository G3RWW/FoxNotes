# FoxNotes

A note-taking app that works with Obsidian vaults: plain Markdown files, [[wikilinks]], YAML frontmatter and tags, so notes open in both FoxNotes and Obsidian. Built with Tauri for Windows 11 and Android.

## Progress

<!-- steps-done: 7.5 of 9 -->
<!-- progress:start -->
```text
Build plan  █████████████████░░░ 83%  (7.5 of 9 steps, Windows)
Features    ██████░░░░░░░░░░░░░░ 31%  (14 built, 26 partly, 47 to do)
```
<!-- progress:end -->

The build plan has 9 steps (details in [PROGRESS.md](PROGRESS.md)):

| Step | | Status |
| --- | --- | --- |
| 1 | Project on the current stack | Done on Windows; Android waits on setup |
| 2 | Vault core | Done on Windows; Android storage waits on setup |
| 3 | Editor | Done on Windows |
| 4 | Find and navigate | Done on Windows |
| 5 | Daily notes, Journal, tasks | Done on Windows; reminders wait on a decision |
| 6 | Settings, themes, welcome | Done on Windows |
| 7 | Table, board, gallery, calendar views | Done on Windows |
| 8 | Drawing, moodboard, graph, map and more | In progress |
| 9 | Release (installer, Play Store, updater) | Not started |

Every feature and its status is in [FEATURES.md](FEATURES.md). Update the bars with `npm run progress`.

## Obsidian compatibility

- Reads and writes a vault folder of `.md` files directly.
- Supports [[wikilinks]] and ![[embeds]], `.base` views and `.canvas` boards.
- Keeps YAML frontmatter and #tags intact.
- Never touches the `.obsidian/` config folder.

## Android setup (owner, once per PC)

1. In Android Studio, open **Settings → Languages & Frameworks → Android SDK → SDK Tools**. Tick **NDK (Side by side)** and **Android SDK Command-line Tools (latest)**, click **Apply** and accept the licences.
2. Set the three environment variables in PowerShell:

   ```powershell
   [Environment]::SetEnvironmentVariable("JAVA_HOME", "C:\Program Files\Android\Android Studio\jbr", "User")
   ```

   ```powershell
   [Environment]::SetEnvironmentVariable("ANDROID_HOME", "$env:LOCALAPPDATA\Android\Sdk", "User")
   ```

   ```powershell
   [Environment]::SetEnvironmentVariable("NDK_HOME", (Get-ChildItem "$env:LOCALAPPDATA\Android\Sdk\ndk" | Sort-Object Name | Select-Object -Last 1).FullName, "User")
   ```

3. Add the Rust Android targets:

   ```powershell
   rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
   ```

4. Close and reopen the terminal (and the Claude app) so the new variables load.
5. On the phone: **Settings → About phone**, tap **Build number** seven times, then turn on **Developer options → USB debugging**. Plug it in, allow the prompt, and check that `adb devices` lists it.
