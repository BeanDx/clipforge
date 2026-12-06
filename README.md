<div align="center">

<img src="docs/banner.webp" alt="clipforge" width="100%">

Turns CS2 demos into highlight clips. You open a demo, it finds your good rounds,<br>
you look at them in 3D if you want, and CS2 records them through HLAE.

[Download](https://github.com/BeanDx/clipforge/releases/latest) · English · [Русский](README.ru.md)

[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0c1016?style=for-the-badge&logo=windows&logoColor=2ee6c0)](#requirements)
[![Release](https://img.shields.io/github/v/release/BeanDx/clipforge?style=for-the-badge&color=8b7cff&labelColor=0c1016)](https://github.com/BeanDx/clipforge/releases/latest)
[![License](https://img.shields.io/badge/license-MIT-0c1016?style=for-the-badge&logoColor=2ee6c0)](LICENSE)
[![Stars](https://img.shields.io/github/stars/BeanDx/clipforge?style=for-the-badge&color=f5c518&labelColor=0c1016)](https://github.com/BeanDx/clipforge/stargazers)

</div>

<br>

<a href="docs/demo.mp4"><img src="docs/demo.webp" alt="clipforge: opening a FACEIT match, player card, whole match on the map, 3D preview, render, highlights" width="100%"></a>

<p align="center"><sub>Recorded in the app itself, a few boring parts sped up. <a href="docs/demo.mp4">MP4 with sound</a></sub></p>

Scrubbing through a demo for that one 4K and then cutting it by hand takes forever. With clipforge you open the demo, tick the moments, hit render and press F10 once CS2 has loaded it. When it's done the clips are in a folder with slow-mo, kill flashes and music already on them.

## What comes out

Both clips below are straight out of clipforge: no video editor, no manual cutting, one render button.

<table>
  <tr>
    <td width="50%"><a href="site/media/ace-5k.mp4"><img src="docs/showcase/ace-5k.webp" alt="A 5K from a demo: slow-mo, kill flashes, victim POV"></a></td>
    <td width="50%"><a href="site/media/bodycam.mp4"><img src="docs/showcase/bodycam.webp" alt="A round from a demo as bodycam footage, rendered in Unreal Engine 5"></a></td>
  </tr>
  <tr>
    <td align="center"><sub><b>5K on Dust2</b>, recorded by CS2 through HLAE: slow-mo, kill flashes, victim POV. <a href="site/media/ace-5k.mp4">MP4 with sound</a></sub></td>
    <td align="center"><sub><b>Bodycam</b>, a round from a demo re-rendered in Unreal Engine 5. <a href="site/media/bodycam.mp4">MP4 with sound</a></sub></td>
  </tr>
</table>

## What it can do

### Finds the moments for you

Every round of every player gets a score. Multi-kills count more when they're fast ("3K in 2.1 s"), clutches only count if you really were the last one alive, and there are extra points for wallbangs, kills through smoke, no-scopes, jump shots, knife and zeus kills, long shots and collaterals. Opening kills, eco rounds and the round that decided the match matter too.

You get a list from Good to Legendary, sorted, with the best ones already ticked.

<p align="center"><img src="docs/screenshots/moments-en.webp" alt="Moments picked from a match" width="100%"></p>

### 3D preview

The **3D** button on a moment plays it inside the app before you start CS2. Map geometry, weapon models and killfeed icons are exported from your own CS2 install (clipforge itself doesn't ship any Valve files).

You can watch from the player's eyes with their real angles and the weapon they're holding, or switch to a free camera. **With orbit** plays the same `mirv_campath` that HLAE will get, so you know where the camera goes before recording anything. Shots, tracers and recoil are there for all ten players, and voice chat plays along on FACEIT and community demos.

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/preview3d-en.webp" alt="3D preview: player POV"></td>
    <td width="50%"><img src="docs/screenshots/preview3d-free-en.webp" alt="3D preview: free camera with the orbit path"></td>
  </tr>
</table>

### Whole match on the map

This one is new in 0.18. It draws all your rounds on the map at the same time, so you can see where you actually walk every round, where you get your kills and where you keep dying. A round plays in 10, 20 or 40 seconds, you can show only T or CT side, only wins or losses, and switch between the real map and a hologram look.

<p align="center"><img src="docs/screenshots/match-map-en.webp" alt="Whole match on the map on de_anubis" width="100%"></p>

### Effects

- Slow-mo around kills with smooth ramps (the audio goes through Rubber Band, so shots don't turn into mush)
- Kill flash in pink, white or gold, zoom on headshots
- Zoom and shake on the beat of your track
- Night, fog, sunset or neon: a color grade plus actual fog and sky in the game
- Damage numbers, a full match HUD built from the demo, or just the killfeed
- Graphics as in game, Cinematic (ReShade with soft shadows, reflections and bloom), or Max quality, which records at 2× and scales down. For that one you need AMD VSR or NVIDIA DSR turned on once
- If you ran across the whole map between two kills, the running gets cut out
- Any resolution, stretched 4:3 (1440×1080 too), frame blending, GPU encoding on NVENC, AMF or Quick Sync

<p align="center"><img src="docs/screenshots/studio-effects-en.webp" alt="Effects step" width="100%"></p>

<details>
<summary><b>Music, camera tricks, skins, edits</b></summary>
<br>

You can put your own track on a clip. Lyrics are pulled from LRCLIB with timings (or paste them and tap Space on each line), and they float in 3D inside the map like karaoke. The chorus is placed so it hits on your last kill.

After the clip, each kill can be replayed from the eyes of the guy you killed. There's also an orbit around you after the last kill, and if the moment ended the round, the clip jumps to the next spawn so you hear your team react on voice.

Skins: weapons, knife, gloves. It writes a modified copy of the demo and records from that, your inventory and game files aren't touched.

Besides clips there's an **Edit** mode with two presets, Night Edit and Cinematic, where every kill lands on a beat. Moments can come from several demos and still go into one video in one CS2 run.

</details>

### Match stats, FACEIT, profile

The dossier shows stuff the scoreboard doesn't: crosshair codes you can copy, accuracy, counter-strafing, time to kill, opening duels, how far everyone ran, chat and server settings. FACEIT demos get their own tab that looks like the faceit.com scoreboard (overview, entries, clutches, grenades), you need your own FACEIT API key for it.

There's a 1080×1920 player card for stories or Discord, a profile with Steam and FACEIT stats and achievements, friends and a compare view. And an experimental thing for MM and Premier that shows both teams with ratings and possible smurfs while you're in a match. It reads SteamIDs from CS2 memory, so it's off by default and you turn it on at your own risk.

<table>
  <tr>
    <td width="38%"><img src="docs/screenshots/card-en.webp" alt="Player card"></td>
    <td width="62%"><img src="docs/screenshots/demo-en.webp" alt="Match dossier"></td>
  </tr>
</table>

### Other stuff

A gallery with all your finished clips and a player, a before/after slider (raw demo vs final clip), a hint over CS2 that tells you when to press F10 and doesn't end up in the video, a notification when it's done. On first launch a wizard finds CS2 and HLAE and records a 5 second test. Updates install themselves.

Two looks, Lumen (sidebar, clips step by step) and the older Tactical one. English and Russian.

And there's a chicken at the bottom of the window. You can pet it and throw it around, it puts on headphones during render and points at the Next button in Lumen. If it annoys you, it can be turned off.

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/gallery-en.webp" alt="Highlights gallery"></td>
    <td width="50%"><img src="docs/screenshots/overlay-en.webp" alt="In-game hint and notification"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/steps-en.webp" alt="Lumen: the render step with the chicken"></td>
    <td width="50%"><img src="docs/screenshots/themes-en.webp" alt="Tactical and Lumen looks"></td>
  </tr>
</table>

## How it works

```
 .dem ──► demoparser2 ──► moments + stats ──► you pick the clips
                                                    │
     3D preview? ──► map + weapons from your CS2 ◄──┤
                                                    │
        skins? ──► source2-demo rewrites a copy ◄───┘
                                                    │
 CS2 + HLAE plays the demo, you press F10 ──► raw frames + audio
                                                    │
 ffmpeg: blend, slow-mo, HUD, lyrics, flash, zoom, music ──► .mp4
```

demoparser2 reads kills, damage, positions and rounds out of the demo. For the 3D views, Source 2 Viewer exports the map and weapons from your CS2 once and caches them, three.js draws them. If you changed skins, source2-demo rewrites a copy of the demo. Then CS2 starts through HLAE, HLAE records frames straight from the engine when you press F10, and ffmpeg builds the final clip.

## Requirements

- Windows 10 or 11
- [Counter-Strike 2](https://store.steampowered.com/app/730) from Steam
- [HLAE](https://www.advancedfx.org). clipforge uses its ffmpeg, so you don't need to install one

ReShade (~10 MB) and Source 2 Viewer CLI (~53 MB) get downloaded the first time you use the features that need them.

To build it yourself you also need [Node.js](https://nodejs.org) 18+, [Rust](https://rustup.rs) stable with the Visual Studio C++ build tools, and WebView2 (Windows 10/11 already has it).

## Getting started

Grab `clipforge_x.y.z_x64-setup.exe` from [Releases](https://github.com/BeanDx/clipforge/releases) and run it. Node.js for demo parsing is bundled, and it updates itself after that.

From source:

```bash
git clone https://github.com/BeanDx/clipforge.git
cd clipforge
npm install
npx tauri dev
```

`npx tauri build` makes an installer in `src-tauri/target/release/bundle/`.

First time:
1. Go through the setup wizard (it's also in Settings later).
2. Drop a `.dem` on the Demo tab, or press **Open** next to a match on Home.
3. Pick a player, tick the moments, go through the steps. **3D** on a moment if you want to check it first.
4. **Start render**, wait until the demo loads in CS2, press **F10**.
5. You can alt-tab away while it records. You'll get a notification, and the clips will be in Highlights.

## FAQ

<details>
<summary><b>Can I get VAC banned for this?</b></summary>
<br>
CS2 is started through HLAE with <code>-insecure</code>, so VAC is off for that session and you can't join secured servers with it anyway. clipforge only plays demos on your PC and closes the game when it's done. Before matchmaking just start CS2 normally.
</details>

<details>
<summary><b>Does it lower my FPS if I keep it open while playing?</b></summary>
<br>
Not really. Same spot on the map, CS2's FPS counter, clipforge closed on the left and open on the right:
<br><br>
<img src="docs/screenshots/fps-en.webp" alt="FPS without and with clipforge open" width="100%">
<br>
1005 vs 977 average, about 3%, which is normal run-to-run noise. While the game is focused clipforge pauses its animations, sits at about 0% CPU and ~270 MB of RAM.
</details>

<details>
<summary><b>Do I need a FACEIT API key?</b></summary>
<br>
Only for FACEIT levels, Elo and the FACEIT tab. The rest works without it.
</details>

<details>
<summary><b>Can other people see the skins I change?</b></summary>
<br>
No. It's a modified copy of the demo on your PC. Your inventory, the game and the original demo stay as they were.
</details>

<details>
<summary><b>Does the 3D preview ship game files?</b></summary>
<br>
No. Everything is exported from the CS2 you have installed, using the open-source Source 2 Viewer, and cached in <code>%LOCALAPPDATA%\clipforge</code>. When Valve updates a map it gets exported again. Workshop maps don't work.
</details>

<details>
<summary><b>Which demos work?</b></summary>
<br>
CS2 demos from FACEIT, Valve matchmaking and Premier, and SourceTV demos from community servers.
</details>

## Built with

| | |
|---|---|
| [Tauri 2](https://tauri.app) | desktop shell, Rust backend |
| [React 19](https://react.dev) + [Vite](https://vite.dev) | UI |
| [demoparser2](https://github.com/LaihoE/demoparser) | reading CS2 demos |
| [source2-demo](https://crates.io/crates/source2-demo) | rewriting demos for skins (patched copy in `src-tauri/vendor`) |
| [HLAE](https://github.com/advancedfx/advancedfx) | recording, camera paths, sky and colors |
| [ffmpeg](https://ffmpeg.org) | putting the video together |
| [three.js](https://threejs.org) | 3D preview and the match map |
| [Source 2 Viewer](https://github.com/ValveResourceFormat/ValveResourceFormat) | exporting maps, weapons and icons from your CS2 |
| [ReShade](https://reshade.me) | Cinematic and Max quality |
| [LRCLIB](https://lrclib.net) | lyrics with timings |
| [CSGO-API](https://github.com/ByMykel/CSGO-API) | skin list and images |
| [FACEIT Data API](https://developers.faceit.com) | levels and the FACEIT tab |

## Roadmap

- [x] Installer and auto-updates
- [x] Setup wizard
- [x] One video from several demos
- [x] 3D preview
- [x] Whole match on the map
- [x] Achievements
- [ ] Hands and skins in the 3D preview
- [ ] Kill tags in the video (WALLBANG, 1v3 CLUTCH)
- [ ] Trim and export presets for TikTok and Discord

Found a bug or want something added? Open an [issue](https://github.com/BeanDx/clipforge/issues).

## License

[MIT](LICENSE) © BeanDx

<sub>Not affiliated with Valve or FACEIT. Counter-Strike is a trademark of Valve Corporation.</sub>
