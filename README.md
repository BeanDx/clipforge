<div align="center">

<img src="docs/banner.webp" alt="clipforge" width="100%">

**Drop in a CS2 demo, get ready-to-post highlight clips.**<br>
clipforge finds your best rounds, shows them in 3D, records them in-game through HLAE and adds the effects. No video editor.

[**Download for Windows**](https://github.com/BeanDx/clipforge/releases/latest) &nbsp;·&nbsp; **English** &nbsp;·&nbsp; [Русский](README.ru.md)

[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0c1016?style=for-the-badge&logo=windows&logoColor=2ee6c0)](#requirements)
[![Release](https://img.shields.io/github/v/release/BeanDx/clipforge?style=for-the-badge&color=8b7cff&labelColor=0c1016)](https://github.com/BeanDx/clipforge/releases/latest)
[![License](https://img.shields.io/badge/license-MIT-0c1016?style=for-the-badge&logoColor=2ee6c0)](LICENSE)
[![Stars](https://img.shields.io/github/stars/BeanDx/clipforge?style=for-the-badge&color=f5c518&labelColor=0c1016)](https://github.com/BeanDx/clipforge/stargazers)

</div>

<br>

<a href="docs/demo.mp4"><img src="docs/demo.webp" alt="clipforge in use: a FACEIT match, the player card, the whole match on the map, the 3D preview, render and the highlights gallery" width="100%"></a>

<p align="center"><sub>30 seconds of the real app, sped up in places. <a href="docs/demo.mp4">Watch with sound (MP4)</a></sub></p>

<br>

<table>
  <tr>
    <th width="25%">1. Open a demo</th>
    <th width="25%">2. Pick moments</th>
    <th width="25%">3. Check it in 3D</th>
    <th width="25%">4. Render</th>
  </tr>
  <tr>
    <td>Drop a <code>.dem</code> on the window or open a recent match from Home. It's parsed in a couple of seconds.</td>
    <td>Every round gets a score and tags. The best ones are already selected.</td>
    <td>Watch the moment through the player's eyes or from a free camera, before CS2 starts.</td>
    <td>CS2 plays the demo through HLAE, ffmpeg adds slow-mo, flashes, HUD and music.</td>
  </tr>
</table>

## Features

### Moments worth clipping

Each round of each player is scored the way highlight services do it, using everything in the demo.

- **Multi-kills** 2K to ACE, with a bonus for speed ("3K in 2.1 s")
- **Real 1vN clutches**: you were the last one alive, against how many, and whether the round was won
- **Style kills**: wallbangs, through smoke, no-scopes, jump shots, while blind, knife, zeus, 40+ m, collaterals
- **Context**: opening kills, eco and pistol rounds, the deciding round, ninja defuses
- Tiers from **Good** to **Legendary**, best first

<p align="center"><img src="docs/screenshots/moments-en.webp" alt="Moments picked from a match" width="100%"></p>

### 3D preview before recording

Press **3D** on a moment and watch it right in the app. The map, weapon models and killfeed icons are exported from **your own CS2 install**, nothing from Valve ships with clipforge.

- All ten players from the demo, with names, crouching, deaths, shots, tracers and recoil
- **Player POV** with the real angles, a CS2-style crosshair and the weapon in hand
- **With orbit** plays the exact `mirv_campath` that goes to HLAE. **Free camera** shows that path as a yellow line
- Killfeed with the game's icons, a kill-marked timeline, 0.25× / 0.5× / 1× speed
- Voice chat from FACEIT and community server demos plays along

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/preview3d-en.webp" alt="3D preview: player POV"></td>
    <td width="50%"><img src="docs/screenshots/preview3d-free-en.webp" alt="3D preview: free camera with the orbit path"></td>
  </tr>
  <tr>
    <td align="center"><sub>Player POV</sub></td>
    <td align="center"><sub>Free camera and the orbit path</sub></td>
  </tr>
</table>

### The whole match on the map

**Whole match on the map** draws every round of a player at once, on the 3D map, all moving together. You see where you went each round, where you got kills and where you died.

- A whole round plays in 10, 20 or 40 seconds
- Filter by side (T / CT) and by result (wins / losses), click a round to focus it
- Two looks: **Miniature** (the real map from your CS2) and **Hologram**

<p align="center"><img src="docs/screenshots/match-map-en.webp" alt="Whole match on the map: every round of a player on de_anubis" width="100%"></p>

### Effects that look like an edit

- **Slow motion** around kills with smooth ramps. Audio is slowed with Rubber Band, so gunshots stay crisp
- **Kill flash** (pink, white or gold) and **headshot zoom**
- **Zoom and shake on the beat** of your track
- **Atmosphere**: Night, Fog, Sunset, Neon, as a color grade plus real in-game fog and sky through HLAE
- **Damage numbers**, a full **match HUD** from demo data, or a clean killfeed-only frame
- **Graphics**: as in game, **Cinematic** (ReShade: soft shadows, bounce light, reflections, bloom, film color) or **Max quality** (records at 2× and scales down; needs AMD VSR or NVIDIA DSR turned on once)
- Long runs between kills of one moment are cut out
- Frame blending, any resolution and aspect, **stretched 4:3** (1440×1080 included), GPU encoding (NVENC, AMF, Quick Sync)

<p align="center"><img src="docs/screenshots/studio-effects-en.webp" alt="Effects step" width="100%"></p>

<details>
<summary><b>Music, camera, skins and edits</b></summary>
<br>

**Music and lyrics in the map**
- Add your own track. Synced lyrics come from LRCLIB, or paste your own and mark the lines with Space
- Lyrics float in 3D inside the map with a karaoke highlight
- The chorus lands on your last kill, together with the slow-mo

**Camera**
- **Victim POV replay**: after the clip, each kill is replayed through the eyes of the player you killed
- **Orbit camera** around the player after the final kill
- **Post-round reaction**: if the moment ended the round, the clip jumps to the next spawn, the camera circles the player and you hear the team in voice chat

**Skins**
- Weapon skins, knife model and finish, gloves. clipforge records from a modified copy of the demo, so your inventory and game files stay untouched

**Edits and several demos**
- **Clips** or **Edit** mode on the Demo tab. Edit presets: **Night Edit** (night intro with stars, moon and lyrics, then the best kills, each on a beat) and **Cinematic**
- **One video from several demos**: pick moments in one demo, open another and keep picking. It all records in a single CS2 run

</details>

### Match dossier, FACEIT and your profile

- Things the scoreboard doesn't show: crosshair codes (one click to copy), accuracy, counter-strafing, time to kill, opening duels, distance run, chat and server settings
- **FACEIT tab** for FACEIT demos: all ten players in one table with Overview / Entries / Clutches / Grenades views, ratings and a link to the match room. Click a player for the full breakdown. Needs your FACEIT API key
- **Player card** 1080×1920 for stories or Discord, copied to the clipboard in one click
- **Profile**: Steam and FACEIT stats, form over the last 30 matches, maps, and what clipforge recorded while you played. **Achievements**, **Steam friends** and a side-by-side **comparison** of any two players
- **Match players** (experimental, off by default): during an MM or Premier game, Home shows both teams with Premier rating, FACEIT level, win rate and K/D, parties, possible smurfs and win chances. It reads SteamIDs from CS2 memory, so turn it on at your own risk

<table>
  <tr>
    <td width="38%"><img src="docs/screenshots/card-en.webp" alt="Player card"></td>
    <td width="62%"><img src="docs/screenshots/demo-en.webp" alt="Match dossier"></td>
  </tr>
  <tr>
    <td align="center"><sub>Player card</sub></td>
    <td align="center"><sub>Match dossier</sub></td>
  </tr>
</table>

### Gallery, in-game hint and the rest

- A gallery of finished clips with previews, filters and a built-in player
- **Before / after** slider: raw demo vs the finished clip
- A hint on top of CS2 shows the record key and live progress. It never ends up in the video
- A notification when the highlight is ready
- **First-run wizard**: finds CS2 in every Steam library, checks HLAE, the output folder and free space, records a 5-second test
- **Auto-updates** with a "What's new" window
- Two looks: **Lumen** (sidebar, step-by-step clips, Back / Next) and the classic **Tactical**
- A chicken lives at the bottom of the window. Pet it, throw it, it wears headphones while you render and shows you the way through the clip steps. It can be turned off
- English and Russian interface, switched live

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/gallery-en.webp" alt="Highlights gallery"></td>
    <td width="50%"><img src="docs/screenshots/overlay-en.webp" alt="In-game hint and notification"></td>
  </tr>
  <tr>
    <td align="center"><sub>Highlights gallery</sub></td>
    <td align="center"><sub>In-game hint and "highlight ready" notification</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/steps-en.webp" alt="Lumen: the render step with the chicken"></td>
    <td width="50%"><img src="docs/screenshots/themes-en.webp" alt="Tactical and Lumen looks"></td>
  </tr>
  <tr>
    <td align="center"><sub>Render step in Lumen</sub></td>
    <td align="center"><sub>Tactical and Lumen</sub></td>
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

1. **demoparser2** reads the demo: kills, damage, positions, rounds, equipment.
2. Moments are scored and shown on a round timeline. For the 3D views, **Source 2 Viewer** exports the map, weapon models and killfeed icons from your CS2 once and caches them, **three.js** draws the scene.
3. If you changed skins, a copy of the demo is rewritten with **source2-demo**.
4. **CS2 launches through HLAE** with the demo. Recording starts when you press the hotkey (F10 by default).
5. HLAE records frames straight from the engine, then **ffmpeg** puts the clip together with all the effects.

## Requirements

**To use:**
- Windows 10 or 11
- [Counter-Strike 2](https://store.steampowered.com/app/730) installed through Steam
- [HLAE](https://www.advancedfx.org). Its ffmpeg is used for encoding, nothing else to install
- The rest is downloaded the first time it's needed: ReShade for the Cinematic look (~10 MB) and Source 2 Viewer CLI for the 3D views (~53 MB)

**To build from source, also:**
- [Node.js](https://nodejs.org) 18+
- [Rust](https://rustup.rs) stable and the Visual Studio C++ build tools
- WebView2 (already in Windows 10/11)

## Getting started

**Installer:** download `clipforge_x.y.z_x64-setup.exe` from [Releases](https://github.com/BeanDx/clipforge/releases) and run it. Everything is inside, including its own Node.js for demo parsing. It updates itself after that.

**From source:**

```bash
git clone https://github.com/BeanDx/clipforge.git
cd clipforge
npm install
npx tauri dev
```

Build an installer with `npx tauri build`, it ends up in `src-tauri/target/release/bundle/`.

**First run:**
1. The setup wizard finds CS2 and HLAE, checks the output folder and can record a 5-second test. It's in **Settings** if you want it again.
2. Drop a `.dem` on the **Demo** tab, or press **Open** on a match on **Home**.
3. Pick a player in the dossier, choose moments, go through the steps. Press **3D** on a moment to preview it.
4. Press **Start render**, wait for the demo to load in CS2 and press **F10**.
5. After F10 you can alt-tab and do something else. When it's done you get a notification and the clips are in **Highlights**.

## FAQ

<details>
<summary><b>Can I get VAC banned for this?</b></summary>
<br>
CS2 is started through HLAE with <code>-insecure</code>: VAC is off for that session and you can't join secured servers with it. clipforge only plays demos locally. It closes the game afterwards, start CS2 normally before playing matchmaking.
</details>

<details>
<summary><b>Does it lower my FPS if I keep it open while playing?</b></summary>
<br>
Barely. Same spot on the map, CS2's FPS counter, left with clipforge closed, right with it open:
<br><br>
<img src="docs/screenshots/fps-en.webp" alt="FPS without and with clipforge open" width="100%">
<br>
1005 vs 977 average FPS, about 3%, within normal run-to-run variance. While the game is in focus, clipforge pauses its animations and uses about 0% CPU and ~270 MB of RAM.
</details>

<details>
<summary><b>Do I need a FACEIT API key?</b></summary>
<br>
Only for FACEIT levels, Elo and the FACEIT tab in the dossier. Everything else works without it.
</details>

<details>
<summary><b>Are skin changes visible to anyone else?</b></summary>
<br>
No. clipforge writes a modified copy of the demo and records from it. Your inventory, the game and the original demo stay untouched.
</details>

<details>
<summary><b>Does the 3D preview ship any game files?</b></summary>
<br>
No. The map, weapon models and icons are exported from your installed CS2 with the open-source Source 2 Viewer and cached in <code>%LOCALAPPDATA%\clipforge</code>. After a map update they're exported again. Workshop maps aren't supported.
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
| [React 19](https://react.dev) + [Vite](https://vite.dev) | interface |
| [demoparser2](https://github.com/LaihoE/demoparser) | CS2 demo parsing |
| [source2-demo](https://crates.io/crates/source2-demo) | demo rewriting for skins (a patched copy lives in `src-tauri/vendor`) |
| [HLAE](https://github.com/advancedfx/advancedfx) | in-game recording, camera paths, sky and colors |
| [ffmpeg](https://ffmpeg.org) | post-processing and encoding |
| [three.js](https://threejs.org) | 3D preview and the match map |
| [Source 2 Viewer](https://github.com/ValveResourceFormat/ValveResourceFormat) | exports maps, weapons and icons from your CS2 |
| [ReShade](https://reshade.me) | the Cinematic and Max quality look |
| [LRCLIB](https://lrclib.net) | synced lyrics |
| [CSGO-API](https://github.com/ByMykel/CSGO-API) | skin catalog and images |
| [FACEIT Data API](https://developers.faceit.com) | levels and the FACEIT tab, optional |

## Roadmap

- [x] Prebuilt installer and auto-updates
- [x] First-run setup wizard
- [x] One video from several demos
- [x] 3D preview of a moment before recording
- [x] Whole match on the map
- [x] Achievements
- [ ] Hands and skins in the 3D preview
- [ ] Kill tags in the video (WALLBANG, 1v3 CLUTCH)
- [ ] Trimming and export presets for TikTok and Discord

Ideas and bug reports go to [Issues](https://github.com/BeanDx/clipforge/issues).

## License

[MIT](LICENSE) © BeanDx

<sub>clipforge is not affiliated with or endorsed by Valve Corporation or FACEIT. Counter-Strike is a trademark of Valve Corporation.</sub>
