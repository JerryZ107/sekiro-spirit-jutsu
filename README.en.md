# SpiritJutsu

[简体中文](README.md) | **English**

## 1. MOD Changelog

The installer sets the height of three shop icons to 142 to keep the Inventory tabs aligned. For a known high-resolution menu layout and its matching texture pack, it also restores the three source coordinates and leaves the textures intact. To skip the fix, create an empty file named `disable_bi_tab_atlas.enable` in the affected mod folder and run the installer again.

Select a Combat Art in Skills or Equipment, or a Prosthetic Tool in Inventory. Press **F** to reach the third details page and edit its combo. The floating editor and F6/F7 shortcuts have been removed.

![SpiritJutsu changelog](announcement_en.jpg)

![Combat art combo input settings](combat_arts_en.jpg)

![Prosthetic tool combo input settings](prosthetic_en.jpg)

![Two-key prosthetic combo input](prosthetic_combo_en.jpg)

![Prosthetic keybinding profiles](prosthetic_profiles_en.jpg)

## 2. Download

Download the installer below from [GitHub Releases](https://github.com/JerryZ107/sekiro-spirit-jutsu/releases), and install it to the folder that contains `sekiro.exe`.

![Installer](install.jpg)

### Using Spirit Jutsu in multiple mod folders

Close the game, select `sekiro.exe` and choose English. **Install** updates the folder currently selected by ModEngine. Use **Manage Mods** to select other folders. Batch installation stops at the first conflict and keeps completed changes.

- **Upgrading** — Keep `BI-install.json`, `BI-data` and `BI-backups` in the game directory. Scanning alone leaves records unchanged. The first update or partial uninstall migrates older records. Install counts start at migration for older versions.
- **Switching folders** — Only enabled installations merge automatically at startup. Install into new folders manually. Keep `.spirit-jutsu.json` when moving or copying folders and use **Rescan** to verify the result.
- **Disabling and uninstalling** — Disabling restores resources and keeps the installation record. Reinstall to enable it again. **Uninstall selected** removes the chosen installations. Removing the last one also restores shared components.
- **Missing folders and conflicts** — Restore missing folders before rescanning. Use **Forget missing** only for permanently deleted folders. If files have changed or backups are damaged, keep the logs and backups and check the file named in the error.

## 3. Credits

- **[dec32](https://github.com/dec32)**: [Battle Instinct](https://github.com/dec32/sekiro-battle-instinct) original author — this MOD is based on their code and architecture
- **[Katalash](https://github.com/katalash)**: [ModEngine](https://github.com/katalash/ModEngine) original author — DLL and config are bundled in the release
- **H4SAKI and zpdmiller** — [Ashina Esoteric Arts Extended](https://www.nexusmods.com/sekiro/mods/1562)

  The Ashina Left Sidestep animation and its timing events come from this mod. We mirrored the original animation to create Ashina Right Sidestep and integrated both moves into our standalone combo system.

  Special thanks to the original creators for their work. All rights to these assets remain with their respective owners.

- [Tmsrise](https://github.com/tmsrise): [Sekiro Weapon Wheel](https://www.nexusmods.com/sekiro/mods/1058)
- [ReaperAnon](https://github.com/ReaperAnon): [Sekiro Hotkey System](https://www.nexusmods.com/sekiro/mods/1648)
- [Yuzheng Wu](https://github.com/Persona-woo): input-feel testing and improvements on the original
- **[kargoshakar](https://github.com/kargoshakar)**: [SekiroImGuiCustom](https://github.com/kargoshakar/SekiroImGuiCustom) — reference for the former overlay's Present/ResizeBuffers hooks, WndProc + RawInput input handling, software cursor, and rendering architecture
- **[rootBrz](https://github.com/rootBrz)**: [SekiroImGui](https://github.com/rootBrz/SekiroImGui) — upstream project of SekiroImGuiCustom and the original ImGui overlay implementation
- **[Sekiro: Resurrection](https://github.com/SekiroResurrection/Sekiro-Resurrection)**: we referenced its in-game mechanic implementations, including paper-doll grants and Inner enemy unlocks

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for bundled third-party components.

## Disclaimer

Please follow the upstream repository's license and the usual Sekiro MOD conventions. This repository is a personal derivative built around a different combo philosophy. Report issues in this repository, and please do not bother the original authors.
