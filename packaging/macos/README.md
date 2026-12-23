# macOS installer (Intel)

```bash
bash packaging/macos/make_dmg.sh      # -> build/installer/GTA-LCS-<version>-macOS-Intel.dmg
```

The `.dmg` holds `Install GTA LCS.app` (dialogs and a progress bar, no Terminal; the sources are inside it); no game code
or data. The player opens it and chooses where their own copy of the game comes from:

- an Android phone over USB (ADB; Android platform-tools are downloaded if `adb` is missing),
- an `.apkm` bundle,
- one merged `.apk`,
- a folder with split APKs (`base.apk`, `split_config.arm64_v8a.apk`, `split_data_main.apk`).

For the three file choices an old `main.*.obb` can be added for the radio stations. `packaging/linux/install.sh` then
recompiles the game on their Mac into `~/.local/share/lcs`, with an app in `~/Applications`. Needs the Xcode command line
tools (offered if missing). SDL3 (official framework, pinned hash), capstone, pyelftools, Rust and the crates are
downloaded only when they are not on the Mac already (the app says which before it starts); no Homebrew, no sudo.

The installer is not signed or notarised: macOS blocks it the first time. Allow it in System Settings > Privacy & Security
("Open Anyway").
