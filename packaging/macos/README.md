# macOS installer (Intel)

```bash
bash packaging/macos/make_dmg.sh      # -> build/installer/GTA-LCS-macOS-Installer.dmg
```

The `.dmg` holds the sources and `Install GTA LCS.command`; no game code or data. The player double-clicks it, picks their own
`.apkm` or merged `.apk`, and `packaging/linux/install.sh` recompiles the game on their Mac into `~/.local/share/lcs`, with an app
in `~/Applications`. Needs the Xcode command line tools (offered if missing). SDL3 (official framework, pinned hash), capstone,
pyelftools, Rust and the crates are downloaded; no Homebrew, no sudo.

The installer is not signed or notarised: macOS asks the player to allow it (right-click, Open, or System Settings > Privacy &
Security).
