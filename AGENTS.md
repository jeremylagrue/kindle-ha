# AGENTS.md — guide for AI coding agents

You are probably here because a human asked you to "turn my old Kindle into a Home Assistant panel", or to add an app
to one. This repository is a working reference, running daily on two Kindles. Read §5 (traps) before touching the
display or the device scripts: each item there cost hours.

## 1. Map

```
ui/                    crate kindle-ui, shared by every app
  src/screen.rs        device profile (size, rotation, scale k: PW2 = 1.0, Touch = 0.8), settings files, APP_DIR
  src/canvas.rs        8-bit gray canvas, shapes, icons, text (fontdue + embedded IBM Plex), images
  src/widgets.rs       the shared look: header, band, tiles, buttons, footer, line icons, Rect/inside
  src/display.rs       e-ink output through FBInk: changed area only, waveform choice, flashes, idle() pass, downscale
  src/input.rs         touchscreen (evdev, grabbed) and buttons (Home key, Kindle Touch power button)
  src/ha.rs            Home Assistant WebSocket client: auth, subscribe_entities, call_service, ping, reconnect
  src/i18n.rs          on-screen language (en, fr, lt) and {placeholder} filling
  fonts/               IBM Plex Sans (OFL)
apps/home/             wall panel, Paperwhite 2 landscape or portrait (`orientation`; also downscaled on a Kindle Touch)
  home.example.json    what the panel shows: rooms, scenes, lock… (config.rs documents every field)
apps/music/            music remote (Kindle Touch): Music Assistant albums here or on speakers, offline albums
  device/              before.sh / after.sh / mixer.sh, run around the app on the Kindle
apps/intercom/         hold to talk on the Kindle Touch, the message plays on a speaker
apps/launcher/         Kindle Touch home screen: one tile per app
apps/messages/         prototype (mockup only): audio messages between two Kindles
kindle/paperwhite/     device scripts of the Paperwhite (boot hook, sleep loop, app runner, library start/stop scripts)
kindle/touch/          device scripts of the Kindle Touch (launcher loop, start, stop, autostart)
tools/                 install-paperwhite.sh (USB), install-touch.sh (SSH), preview.sh, static/ (FBInk, squeezelite,
                       amixer/arecord, play-opus builds)
docs/                  eink-display.md (display lessons), kindle-touch.md (hardware notes), kindle-touch-setup.md
```

Each app has the same shape: `main.rs` (event loop), `texts.rs` (every on-screen text, per language), and modules
named after what they do (`draw.rs`, `audio.rs`, `offline.rs`, `config.rs`…).

## 2. Commands

```sh
./build.sh <app>              # cross-compile for the Kindle (Docker, emulated ARMv7, static musl) -> bin/<app>
tools/preview.sh <app>        # PNG of the app on your computer -> preview-<app>.png (home needs HA_HOST, HA_TOKEN)
# Checks, natively (CI runs the same):
docker run --rm -v "$PWD":/src -w /src rust:1-alpine sh -c 'apk add -q musl-dev && rustup component add clippy rustfmt \
  && cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace'
```

- The Kindle builds use the Rust of Alpine 3.20 (1.78): `rust-version = "1.78"` in `Cargo.toml` keeps clippy from
  suggesting newer APIs. Do not raise it without changing `build.sh`.
- Tests cover what runs without hardware: config parsing, suggestions, date maths, audio processing, HTTP ranges.

## 3. Conventions

- **Everything in English** in code, comments and docs. On-screen texts live only in each app's `texts.rs`, one table
  per language (`Lang::En`, `Lang::Fr`, `Lang::Lt`). The language comes from a `lang` file (app folder, else
  `/mnt/us/kindle-ha/lang`) or `LANG_UI`. Add a language in `ui/src/i18n.rs`, then in every `texts.rs`.
- **Nothing house-specific in code.** Entity IDs and labels of a home go in settings files on the device
  (`home.json`, `outputs`, `speakers`, `albums/list`…), never in `.rs` files. Examples in the repo are fictional.
- **Sizes**: design at Paperwhite 2 size (212 dpi) and pass every size through `screen.u()` / `uf()`, so a button
  stays about 1 cm on every device. `apps/home` is the exception: fixed 1024 × 758 layout (758 × 1024 in portrait), downscaled by `display`.
- **Settings**: `kindle_ui::screen::setting(ENV_VAR, dir, file)` reads an env var or a file; `app_dir(default)` gives
  the app folder (`APP_DIR`, set by the launchers).
- **Show the human a mockup before building for the device.** Every app has a `MOCKUP=/path.png` mode (or
  `tools/preview.sh`). Layout opinions are cheap in a PNG and slow on the wall.

## 4. How it works

- **One event loop per app** (`recv_timeout`): HA state changes, touches, buttons. Redraw only when something changed.
- **Display** (`ui/src/display.rs`, story in `docs/eink-display.md`): each frame is compared with the previous one and
  only the changed rectangle is sent (`fbink -q -w -W <mode> -g file=…,x=…,y=…`). Waveform: DU for black and white,
  GL16 when most changed pixels are gray, A2 (`Waveform::Fast`) for touch feedback on pure black and white areas.
  - a page change: `show_page()` (two GC16 flashes) or `show_page_clean()` (INIT then a flash, biggest changes);
  - call `display::idle()` when nothing happens (every ~200 ms): it redoes the last fast area in GL16, otherwise
    anti-aliased text stays jagged;
  - every flash forces GC16 (`-f -W GC16`): `-f` alone left ghosts.
  - A frame bigger than the panel is downscaled (area average): that is how the Paperwhite panel runs on a Touch.
  - A calm dashboard (`apps/home`) sends everything in GL16 (`Waveform::Gray`): DU cannot draw the grays of tiles
    and downscaled text, and left stale text on the panel.
- **Clock**: the Kindle clock runs in UTC. HA provides the offset (`utc_offset_sensor` in `home.json`):
  ```yaml
  template:
    - sensor:
        - name: utc_offset
          state: "{{ now().utcoffset().total_seconds() | int }}"
  ```
- **Paperwhite** (`kindle/paperwhite/`): `/mnt/us/emergency.sh` (jailbreak boot hook) starts `hadash.sh` (sleep and
  wake events) and `app.sh` (pauses the Kindle UI, runs `home` with `APP_DIR=/mnt/us/hadash`). Power button: the app
  writes `/tmp/kindle-ha-sleep` and exits, `app.sh` gives the Kindle its real sleep, waking up restarts the app.
  3 s press: `/tmp/kindle-ha-pause`, the app stays off until reboot or until `app.sh` is started again (the library item
  `documents/hadash-start.sh`); `app.sh` removes the flag. `restart` in the app folder: restart the binary.
- **Kindle Touch** (`kindle/touch/`, setup in `docs/kindle-touch-setup.md`): at boot, `kindle-ha-autostart.conf`
  cancels the Kindle UI and runs `start.sh` (waits for Wi-Fi), which runs `launcher.sh`: it lightens the Kindle, runs
  the app named in `startup-app`, then the home screen (`launcher`), then the app tapped there, and so on. Home in an
  app: back to the home screen. Home on the home screen: the Kindle UI comes back (`/tmp/kindle-ha-exited`).
  Each app: `/mnt/us/kindle-ha/apps/<app>/<app>`, optional `before.sh` / `after.sh`, log `<app>.log`.

## 5. Traps we already fell into

- **E-ink** (Kindle Touch, photos of the panel): updates sent without waiting (`-w`) blend two screens; A2 posterizes
  everything in its rectangle (a cover became black and white); DU leaves ghosts of gray images, and so does one
  partial GL16; one GC16 flash after a big change still leaves a trace. The time depends on the waveform, not on the
  area: A2 ~180 ms, DU ~330 ms, GL16/GC16 ~700 ms, plus ~30 ms to start FBInk.
- **Static binary or nothing**: old kernels (3.0.35 on the PW2, 2.6.31 on the Touch) and old libc. Static musl.
  Alpine's Rust ignores `+crt-static` alone: add `-C relocation-model=static -C link-arg=-static`, and pass an explicit
  `--target` or RUSTFLAGS hits build scripts and qemu segfaults. No apostrophe inside the `sh -c '…'` of `build.sh`.
- **32-bit `struct input_event`**: read raw events by offset, as `input.rs` does.
- **Grab the touchscreen (EVIOCGRAB), never the power button device**, or powerd stops seeing it.
- **The Kindle UI draws over you** unless you `stop framework` and `stop lab126_gui`; restart both when you leave
  (restart `x` first on the Touch if you stopped it).
- **`preventScreenSaver 1`** is needed while an app runs, and disables the power button's sleep: handle the button.
- **Restarting the UI fires `outOfScreenSaver`**, which would relaunch the app: hence the pause flag files. The flag
  must not outlive the pause: `app.sh` clears it on every start, or the next sleep/wake never brings the app back.
  The start script runs inside the Kindle UI that `app.sh` stops, so it starts both detached (`setsid`).
  Bring the UI back as `app.sh` does: `start lab126_gui` first, then `start framework` (only the framework = blank screen).
  `stop`/`start` live in `/sbin`, not on the SSH PATH: `app.sh` and `hadash-stop.sh` add it themselves, otherwise an app
  started over SSH leaves a blank screen when it exits. `outOfScreenSaver` arrives up to a minute after the framework
  starts, so a pause flag removed too early lets `hadash.sh` relaunch the dashboard over the UI.
- **WebSocket handshake**: `Sec-WebSocket-Key` must be the base64 of exactly 16 bytes, or HA answers 400.
- **Use HA's IP address**: the Kindle does not resolve mDNS (`homeassistant.local`).
- **Kindle Touch specifics** (`docs/kindle-touch.md`): BusyBox 1.17 (no `command -v`, `grep -E`, `head -c`, `date +%N`;
  `timeout -t`); no `scp` (send files with `ssh 'cat > file' < file`); a process started from an SSH session dies
  with it (use `setsid`); the device does not answer ping (firewall), test with SSH; never overwrite a running binary
  (send under another name, then `mv`).
- **Sound on the Touch**: squeezelite keeps the output even when paused; a paused (`SIGSTOP`) `aplay` ignores SIGTERM
  and keeps the output busy (squeezelite then logs "Resource busy"); the microphone's voice is on one channel only,
  not always the same; headphones need one write to the codec's diagnostic node after each stream start.
- **macOS** copies `._*` files onto the Kindle volume: `tools/install-paperwhite.sh` cleans them with `dot_clean`.
- **Paperwhite 1 Wi-Fi power saving ignores ARP requests**: SSH from a computer fails ("Host is down") until the
  Kindle has talked to it. On battery, retry several times or use USB; `/usr/sbin/iwconfig wlan0 power off` on the
  Kindle turns the power saving off, which uses more battery.
- **Charge-only micro-USB cables** exist. A Kindle dead for years: charge it a while, then hold power 40 s.

## 6. Bring-up for a new home

1. **Identify the Kindle and its firmware** (`system/version.txt` over USB). Kindles without a front light cannot be
   read in a dim hallway: say so before your human buys one.
2. **Jailbreak** (https://kindlemodding.org/). De-register from Amazon first, block OTA updates before Wi-Fi.
   Check where FBInk is (`/var/local/kmc/bin/fbink`, else set `FBINK` or build it: `tools/static/build-fbink.sh`).
3. **Home Assistant**: a non-admin user for the panel, local network only, and a long-lived token; the UTC offset
   sensor above.
4. **Describe the home** in a `home.json` (start from `apps/home/home.example.json`; every block is optional and
   `config.rs` documents each field). Preview it: `HA_HOST=… HA_TOKEN=… HOME_CONFIG_FILE=home.json tools/preview.sh home`.
5. **Build and install**: Paperwhite: `./build.sh home`, then over USB
   `HA_HOST=<ip>:8123 HA_TOKEN_FILE=<file> HOME_CONFIG_FILE=home.json tools/install-paperwhite.sh`, eject, reboot.
   Kindle Touch: see `docs/kindle-touch-setup.md`.
6. **Logs**: `/mnt/us/hadash/hadash.log` (Paperwhite), `/mnt/us/kindle-ha/apps/<app>/<app>.log` and
   `/mnt/us/kindle-ha/launcher.log` (Touch).

## 7. Design rules that worked

- E-ink has **16 gray levels**: use multiples of `0x11` (`ui/src/canvas.rs`). Very light grays disappear.
- **Touch targets of at least 80 px** at 212 dpi (≈ 9.6 mm).
- Calm by default: one suggestion at a time, by priority, nothing when nothing is needed.
- Feedback in the same moment as the tap (the tile turns black), then let HA's real state confirm it.
- **Never show a state you do not know.** Devices without feedback (IR, RF) get "command sent", not "open/closed".
- When HA is unreachable, say so and show how old the values are.
- People judge the number of visible steps and how clean each one is, not only latency (`docs/eink-display.md`).

## 8. Adding an app or a device

- **New app**: copy `apps/intercom` (small, complete), rename it, add it to the workspace `Cargo.toml`. Keep the
  shape: `texts.rs` for texts, `MOCKUP` mode, `display::idle()` in the loop, Home button = exit. On a Kindle Touch,
  install it with `tools/install-touch.sh <app>` and add a line to `/mnt/us/kindle-ha/tiles`.
- **New device**: add a `Model` in `ui/src/screen.rs` (portrait size, dpi) and a detection rule; check FBInk, touch
  axes (`swap`, `invert_x`, `invert_y` in the app's `touch` file; the first raw touches are logged) and the kernel.
