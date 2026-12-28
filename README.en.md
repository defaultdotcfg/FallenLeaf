<p align="center">
  <img src="assets/FallenLeaf-logo.svg" width="160" alt="FallenLeaf icon: an orange oak leaf on a light square">
</p>

<p align="center"><a href="README.md">Português</a> | <b>English</b></p>

# FallenLeaf

> Animal Crossing: New Leaf running **natively** on the Nintendo Switch.

**FallenLeaf** is an unofficial port of Animal Crossing: New Leaf (Welcome amiibo) to the Switch. It doesn't use an external emulator: the code from your own copy of the game is recompiled for the console's processor, and a custom renderer draws the image on the Switch's GPU. The project has two parts:

| Part | What it is | What it does |
|---|---|---|
| **Game** | New Leaf adapted to a single screen. | The top screen fills the whole TV, and the bottom one becomes panels, buttons and shortcuts that show up when they are needed. |
| **Launcher** | The menu that opens before the game, in Portuguese, English and Spanish. | Handles profiles, save backups, character looks, town creation and performance. |

> [!IMPORTANT]
> **No game files are distributed here, and neither is a ready-made `FallenLeaf.nro`.** The executable contains the game's recompiled code, so each person has to build their own from their own copy.

> [!NOTE]
> This is a fan project, made with the help of AI tools. It may still have bugs. If you find one, open an issue.

**Tested platform:** modded Nintendo Switch, docked and handheld.
**Game language:** whatever your copy uses. The language selector only changes the launcher and FallenLeaf's own messages.

---

## Contents

- [Features](#features)
- [Launcher](#launcher)
- [Playing](#playing)
  - [What you need](#what-you-need)
  - [Compatible files](#compatible-files)
  - [Building the executable](#building-the-executable)
  - [What each folder contains](#what-each-folder-contains)
  - [Installing on the Switch](#installing-on-the-switch)
- [Performance](#performance)
- [Controls](#controls)
- [What's still missing](#whats-still-missing)
- [Common problems](#common-problems)
- [Acknowledgements](#acknowledgements)
- [License](#license)

---

## Features

- **1080p image when docked**, with the scene drawn at 4x the original resolution, and 720p in handheld mode.
- **Three handheld profiles**, from the most power-efficient to the best-looking.
- **Three town cameras:** the original, the classic GameCube one and a free 360° camera.
- **Integrated second screen:** minimap, full-screen map, inventory and answers, all by button or touch.
- **Switch keyboard** for names and chat.
- **Profiles and backups:** several towns on the same SD card, with a copy of the save made before each change.
- **Character editor:** hairstyle, face, colors and starting clothes.
- **New town assistant:** choose the name, birthday, map, tent location and first five villagers.
- **PNG photos**, saved in the game's folder.
- **amiibo card reading on the Switch**, tested with the Joy-Con and the Pro Controller.

---

## Launcher

<p align="center">
  <img src="assets/launcher/inicio.png" width="800" alt="Launcher home screen, with two profiles, the Play button and the looks and backup options">
</p>

| Create a profile | Restore a backup |
|---|---|
| <img src="assets/launcher/novo-perfil.png" width="400" alt="Screen asking how to start: set up the town in the launcher or start the game's own way"> | <img src="assets/launcher/backups.png" width="400" alt="List of backups with date, character and reason"> |

The screenshots show the launcher in Portuguese, with example profiles. The `?` stands in for the character's portrait, which is generated from your copy of the game and so isn't shown here.

---

## Playing

### What you need

| Item | Details |
|---|---|
| Console | Modded Nintendo Switch, running Atmosphère |
| Game | Animal Crossing: New Leaf, from **your own copy**, already decrypted, named `game.cci` |
| Update | Welcome amiibo, also from your own copy and decrypted, named `update.cia` |
| SD card space | About 1.5 GB |

This project doesn't provide these files and doesn't help you find them.

### Compatible files

> [!IMPORTANT]
> **Both files must be decrypted.** FallenLeaf doesn't open encrypted files and doesn't decrypt them.

The port was made for **one specific version** of the game and of the update. Check that your files are these:

| | Base game | Update |
|---|---|---|
| **Name** | Animal Crossing: New Leaf | Animal Crossing: New Leaf (Welcome amiibo) |
| **Region** | USA | USA |
| **Title ID** | `0004000000086300` | `0004000E00086300` |
| **Product code** | `CTR-P-EGDE` | `CTR-U-EGDE` |
| **Version** | 3.0.0 (`v3072`) | 6.3.0 (`v6192`) |
| **Format** | Decrypted `.cci` | Decrypted `.cia` |
| **File name** | `game.cci` | `update.cia` |
| **Approximate size** | 776 MB | 276 MB |

- **Both files are required.**
- **Just changing the extension doesn't work:** the base game has to be actually converted to `.cci`.
- **The update may show up as 6.0.0** (`v6144`) after being decrypted. That's normal: some tools only write back the major version number.
- **Other versions are not compatible**, such as the European, Japanese and Korean ones, or the *Welcome amiibo* edition sold as a full game. Their code is different.

### Building the executable

FallenLeaf puts everything together for you: choose your `game.cci` and `update.cia`, click **Build the NRO** and get a `FallenLeaf.nro` ready to copy to the SD card. There are two versions, and the result is the same:

| Version | How to use it |
|---|---|
| **[Browser](https://defaultdotcfg.github.io/FallenLeaf/)** | Open the page in Chrome or Edge, on a computer. Nothing to install. |
| **[Windows](https://github.com/defaultdotcfg/FallenLeaf/releases/latest/download/FallenLeaf.zip)** | Download the `.zip`, extract the whole folder and open `FallenLeaf.exe`. |

- **The game files stay on your computer.** Nothing from them is sent to the internet.
- **If you close it halfway, you can carry on:** choose the same files again.
- **The Windows program tells you when there is a new version** and updates itself with one button. The page is always on the latest version.

#### Minimum requirements and estimated time

| | Browser | Windows program |
|---|---|---|
| **System** | Up-to-date Chrome or Edge, on a computer | 64-bit Windows 10 or 11 |
| **Processor** | 4 cores | 4 cores |
| **Memory** | 8 GB | 8 GB |
| **Free disk space** | 4 GB | 4 GB |
| **Download** | 37 MB, done by the page itself | 71 MB |
| **Time at the minimum** (estimate) | 2 to 3 hours | 1 hour to 1 hour and a half |
| **Time on an 8-core PC** (measured) | About 35 minutes | About 20 minutes |

The measured times are from a PC with a Ryzen 7 5700 and 40 GB of memory. The minimum ones are an estimate calculated from them, and may vary with the processor and with whatever else is running.

> [!NOTE]
> The program isn't digitally signed, so Windows may show a warning the first time you open it.

<details>
<summary><b>Building from the command line (advanced)</b></summary>

<br>

You will need [Docker](https://www.docker.com/), Python 3 and [3dsrecomp](https://github.com/fearkov/3dsrecomp), at commit `df82e6e`. devkitPro comes in the Docker image, and Rust is installed by the first script. Download this repository and open a terminal in its folder.

**1. Turn the game's code into C.** Put `game.cci` and `update.cia` in the `game` folder and run:

```
python tools/cxi.py game/update.cia game/update.cxi
3dsrecomp port game/update.cxi game/port
```

**2. Start the container**, in the project folder. This command is for PowerShell:

```
docker run -d --name fallenleaf -v "${PWD}:/repo" -v "${PWD}/game:/work/game" devkitpro/devkita64 sleep infinity
```

**3. Prepare, compile and build:**

```
docker exec fallenleaf bash /repo/scripts/1-prepare.sh
docker exec fallenleaf bash /repo/scripts/2-game.sh /work/game/port/code
docker exec fallenleaf bash /repo/scripts/3-build.sh
```

At the end, the output must show `rc=0` and `game functions linked: 79100`. The second script takes the longest.

**4. Adjust the size of the speech balloons, the logo and the Bells balance**, and copy the result:

```
docker exec fallenleaf python3 /repo/tools/mkmod.py /repo/game 0.6 0.6
docker cp fallenleaf:/work/FallenLeaf.nro game/
```

Step 4 creates the `game/mods` folder, made with files from your copy. Don't share it.

> **When built from this repository alone, the launcher opens without portraits and without the new town assistant.** Both depend on images and data taken from the game (`looks.bin`, `wear.bin` and `town.bin`, in the `data` folder), which the page and the Windows program generate on their own. The code that does this is in `builder/portraits`. The town can still be created the original way, on the train ride. Without `setups.bin`, visual effects are prepared the first time they appear, which may cause small stutters at the start.

Tested with `rustc 1.103.0-nightly (9431e4e32 2026-12-23)`. Other Rust versions may need changes to `patches/libc-newlib.patch`.

</details>

### What each folder contains

| Folder | Contents |
|---|---|
| `src` | Launcher, controls, second screen, cameras, sound and the C part that talks to the Switch |
| `gl` | OpenGL renderer and reading the game from the SD card |
| `patches` | Changes to zakuro and to Rust's libc |
| `scripts` | The three-step build |
| `tools` | Update extraction and layout adjustments |
| `builder` | NRO generation: page, Windows program, converter and portrait generator |

### Installing on the Switch

1. Create the `/switch/acnl/` folder on the SD card.
2. Copy `FallenLeaf.nro`, `game.cci` and `update.cia` into it. If you built from the command line, copy the `mods` folder too; the NRO made by the page or the Windows program creates it on its own.
3. Open hbmenu by **holding R while starting an installed game**, or use a Sphaira shortcut. It doesn't work through the Album, because there isn't enough memory.
4. Choose **FallenLeaf**, create a profile and press **Play**.

The first launch takes longer, because it prepares the visual effects. The next ones are faster.

---

## Performance

The game runs at its original speed, without overclocking the processor.

| Mode | Scale | GPU | Average FPS |
|---|---|---|---|
| Docked | 4x at 1080p | System default speed (768 MHz) | **59.7** |
| Docked | 3x | System default speed (768 MHz) | **60** |
| Handheld: Power saver | 2x | 307 MHz | **57.8**¹ |
| Handheld: Balanced | 3x | 384 MHz | **57.4** |
| Handheld: Maximum | 3x | 460 MHz | **59.8** (worst stretch: 51.6) |

The tests were done on a **Nintendo Switch V2 (HAC-001(-01))**. I can't say how it performs on the V1 model.

¹ Measured only during the game's opening, for about 25 seconds. The other profiles have longer measurements.

The game is capped at 60 fps. Power saver and Balanced were measured on v0.1; the others, on earlier test versions.

To change the profile, use L/R in the launcher. While playing, hold down the left stick and press the D-pad.

---

## Controls

The main buttons work as on the 3DS. The port's shortcuts are:

| Button | Action |
|---|---|
| X | Inventory |
| L / R, with the menu open | Switches between inventory, designs and encyclopedia |
| − | Chat, with the Switch keyboard |
| Right stick click | Turns the minimap on and off |
| Right stick held down for 1 second | Full-screen map |
| D-pad ↑ (hold, in town) | Changes the camera |
| Right stick, with the free camera | Rotates the camera |
| L + R | Takes a photo |
| Left stick held down + D-pad | Changes the profile in handheld mode, or 3x/4x when docked |
| Left stick held down + L / R | Saves the state / goes back to it |
| + and − for 1 second | Returns to the launcher |

> [!CAUTION]
> Returning to the launcher discards anything not saved **in the game**. Save first.

---

## What's still missing

- Confirming whether the console's **local room** works. The feature is written, but hasn't been tested yet.
- Measuring the free camera at 4x for longer.

---

## Common problems

**FallenLeaf closes when it opens, or says there isn't enough memory.**
It was opened through the Album. Open hbmenu by holding R while starting a game.

**The launcher opened without portraits or without the town assistant.**
This happens when building from the command line, if the files in the `data` folder are missing. With the page or the Windows program, they are already in the NRO. The game works normally without them.

**The game didn't load.**
Check that your files are the ones in [Compatible files](#compatible-files), the names `game.cci` and `update.cia`, the `/switch/acnl/` folder, and that both are decrypted.

**It's slow in handheld mode.**
Switch to the Maximum profile, which uses more of the GPU. If you want less heat and more battery life, use Power saver.

**How do I change the language?**
At the top of the launcher, press the button with the language's name. Your choice is remembered.

**The Updates button says there is no repository.**
Create the file `atualizacoes.txt` in `/switch/acnl/` with a single line: `defaultdotcfg/FallenLeaf`.

**Where are my saves?**
Profile 1 is in `/switch/acnl/user/`, the others in `/switch/acnl/perfis/` and the backups in `/switch/acnl/backups/`.

**I want to report a bug.**
Open an issue describing what you were doing and attach `/switch/acnl/log.txt`. If you have already opened FallenLeaf again since the error, attach `log_anterior.txt` instead.

---

## Acknowledgements

- **[Lucas4411](https://github.com/Lucas4411)**, for [ACNL-Recomp](https://github.com/Lucas4411/ACNL-Recomp), which inspired this port
- **[fearkov](https://github.com/fearkov)**, for [3dsrecomp](https://github.com/fearkov/3dsrecomp) and [zakuro](https://github.com/fearkov/zakuro)
- **[devkitPro](https://devkitpro.org/)** and **libnx**, for the Switch development tools
- **Mesa and nouveau**, for the video driver

---

## License

FallenLeaf's code uses the [MIT license](LICENSE). The parts that come from zakuro, in `gl` and `patches`, keep the original notice in [`patches/LICENSE-zakuro.txt`](patches/LICENSE-zakuro.txt).

The page and the Windows program include tools from other projects, each under its own license: see [`builder/web/page/LICENSES.txt`](builder/web/page/LICENSES.txt).

The license covers only the code in this repository. It doesn't apply to the game, to files extracted from it or to Nintendo's trademarks.

*Animal Crossing is a trademark of Nintendo. This is a non-profit fan project, not affiliated with Nintendo, and it includes no game files.*
