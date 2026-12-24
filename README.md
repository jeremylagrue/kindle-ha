# kindle-ha — native, snappy Home Assistant apps for old Kindles

<p align="center"><img src="docs/images/paperwhite.jpg" alt="Kindle Paperwhite 2 on a shelf, showing the Home Assistant panel: room temperatures, outdoor weather, light scenes, fireplace, front door, coffee, skylights, away mode" width="720"></p>
<p align="center"><sub>The living-room panel on a Paperwhite 2 (French texts here; English is built in too).</sub></p>

An old **Kindle Paperwhite 2** (2013, ~40 $ used, jailbroken with [WinterBreak](https://kindlemodding.org/jailbreaking/WinterBreak2/)) becomes a wall-mounted touch panel for
[Home Assistant](https://www.home-assistant.io/), and an older **Kindle Touch** becomes a music remote and an
intercom. These are not screenshots refreshed every minute, and not web pages in the Kindle's browser: they are
**native apps** in Rust, one static binary each, that:

- **draw their own interface** on the e-ink screen, sending only what changed, with the right waveform;
- **stay connected to Home Assistant over a WebSocket** (`subscribe_entities`), so a lamp switched anywhere in the
  house shows up on the Kindle about a second later;
- **read the touchscreen directly** (Linux evdev) and call HA services, with immediate visual feedback.

The result feels responsive, not like a slideshow: taps answer at once, state changes arrive live, and there is no
render server, no browser and no polling.

> This repository is a **reference implementation**, written to be read and adapted by AI coding agents (and their
> humans). Start with [`AGENTS.md`](AGENTS.md): how it works, how to adapt it to another home, and the traps we
> already fell into. On-screen texts exist in English, French and Lithuanian.

## What is inside

| Part | Device | What it does |
| --- | --- | --- |
| [`ui/`](ui) | all | the toolkit: canvas, widgets, e-ink display, touch, HA client, languages |
| [`apps/home`](apps/home) | Paperwhite 2 (also Kindle Touch, downscaled) | wall panel: rooms, scenes, suggestions, lock, away mode… described by a `home.json` |
| [`apps/music`](apps/music) | Kindle Touch | music remote: Music Assistant albums on the Kindle (squeezelite) or on speakers, plus offline albums |
| [`apps/intercom`](apps/intercom) | Kindle Touch | hold to talk, the message plays on a speaker of the house |
| [`apps/launcher`](apps/launcher) | Kindle Touch | home screen, one tile per app |

## Screens

Rendered on a computer with `tools/preview.sh` (fake data, real code). On the Kindle Touch: the home screen, the
intercom (pick a speaker, hold to talk, the message plays on it) and the music remote.

<p>
<img src="docs/images/launcher.png" alt="Launcher: Music, Intercom, Home tiles" width="49%">
<img src="docs/images/music.png" alt="Music remote: album, output choice, playback and volume" width="40%">
</p>
<img src="docs/images/intercom.png" alt="Intercom: idle, listening, sending, played on the speaker" width="100%">

## The wall panel (`apps/home`)

Landscape (1024 × 758) by default, or portrait (758 × 1024) with `"orientation": "portrait"` in `home.json`; IBM Plex Sans, 16 gray levels. Everything below is optional, switched on by `home.json`:

- header: time, date, next garbage collection;
- one **suggestion band** at a time, by priority (door left open, CO₂, electricity peak, light a fire…), empty when
  there is nothing to say;
- **room tiles** (temperature, set point, humidity or air quality, heating indicator); tap one to change its set point;
- **action tiles**: light scenes, fireplace (hourly forecast sub-screen), front door (unlock 15 min),
  coffee machine, skylights (sub-screen), "we're leaving" (away mode);
- full-screen alert when the patio door stays open in winter;
- "HA disconnected · values from 10:42" when the connection drops, with automatic reconnection.

Design rules that made it pleasant to live with: calm by default (nothing shown when all is fine), one suggestion
at a time, 80 px touch targets, and **never display a state you do not really know** (the IR skylights report nothing,
so the screen only shows the command just sent).

## Why it is fast

| Typical Kindle dashboard | This app |
| --- | --- |
| A server renders a screenshot, the Kindle downloads it every 1–5 min | The Kindle draws locally, right away |
| Polling (REST) or no live data | One persistent WebSocket; HA pushes only what changed |
| Touch through the browser, or none | Touchscreen grabbed exclusively via evdev, handled in the same process |
| Full e-ink flash on every update | Only the changed rectangle, with the right waveform; a full flash on page changes |

## Requirements

- A Kindle you can jailbreak. The reference is a **Paperwhite 2** (model DP75SDI, firmware 5.12.x, frontlight,
  758 × 1024). Other Kindles with FBInk support should work with layout changes; check the
  [Kindle Modding wiki](https://kindlemodding.org/) for your model and firmware.
- Home Assistant reachable on the local network, with a **dedicated non-admin user** and a long-lived token.
- A computer with Docker to cross-compile (ARMv7, static musl).

## Quick start (for the impatient; agents: read AGENTS.md)

```sh
# 1. Jailbreak the Kindle (e.g. WinterBreak), see https://kindlemodding.org/
# 2. In HA: a non-admin user "kindle", a long-lived token, and the UTC offset sensor described in AGENTS.md
# 3. Describe your home, starting from apps/home/home.example.json, and preview it:
HA_HOST=192.168.1.10:8123 HA_TOKEN=xxxx HOME_CONFIG_FILE=home.json tools/preview.sh home
# 4. Build and install on a Paperwhite plugged in over USB:
./build.sh home
HA_HOST=192.168.1.10:8123 HA_TOKEN_FILE=~/kindle_token HOME_CONFIG_FILE=home.json tools/install-paperwhite.sh
# 5. Eject, reboot the Kindle: the app starts ~45 s after boot.
```

To start or stop the panel from the Kindle, open "Home dashboard - start" or "Home dashboard - stop" in the library (if
your jailbreak supports scriptlets). After a stop, the panel stays off, even after a reboot, until you start it again.

Kindle Touch (launcher, music, intercom): [docs/kindle-touch-setup.md](docs/kindle-touch-setup.md).

## Status

The apps run daily on a Paperwhite 2 (since October 2026) and a Kindle Touch (since December 2026). The install
scripts are cleaned-up versions of the ones in use and have **not yet been tested on a fresh Kindle**. Please report
what breaks.

Notes: [docs/eink-display.md](docs/eink-display.md) (what we learned about e-ink waveforms and ghosts) and
[docs/kindle-touch.md](docs/kindle-touch.md) (Kindle Touch benchmarks, audio, microphone, buttons, sensors).

## Built with

There is no UI framework: the apps draw every rectangle and letter themselves on an 8-bit canvas (`ui/src/canvas.rs`).

| Part | What it does | Licence |
| --- | --- | --- |
| [WinterBreak](https://kindlemodding.org/jailbreaking/WinterBreak2/) by [KindleModding](https://kindlemodding.org/) | Jailbreak; also installs FBInk on the Kindle | see their site |
| [FBInk](https://github.com/NiLuJe/FBInk) by NiLuJe | Pushes each frame to the e-ink screen (called as a separate program, not bundled here) | GPL-3.0 |
| [squeezelite](https://github.com/ralph-irving/squeezelite), [ALSA](https://www.alsa-project.org/), [Opus](https://opus-codec.org/) | Music and sound on the Kindle Touch (built by `tools/static/`, not bundled) | GPL-3.0 / LGPL-2.1 / BSD |
| [serde](https://serde.rs/) | `home.json` | MIT / Apache-2.0 |
| [fontdue](https://github.com/mooman219/fontdue) | Font rasterizing | MIT / Apache-2.0 / Zlib |
| [serde_json](https://github.com/serde-rs/json) | Home Assistant messages | MIT / Apache-2.0 |
| [IBM Plex Sans](https://github.com/IBM/plex) | Typeface, embedded in the binary | SIL OFL 1.1 (`ui/fonts/OFL.txt`) |

## Licence

This repository's code: MIT (see `LICENSE`). Third-party parts keep their own licences, listed above.

Built one? Show it in the Discussions: knowing it works on other Kindles helps the next person.

## Author

Made by Jérémy Lagrue, software developer in Québec. For help adapting it, or for a project of your own,
get in touch through [jeremylagrue.com](https://www.jeremylagrue.com/).
