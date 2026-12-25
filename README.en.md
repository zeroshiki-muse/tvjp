日本語版: [README.md](README.md)

# TVJP — Television Viewer for Japanese Programs

An app for watching 1seg broadcasts and internet TV / live streams in a single window.
It shows 1seg broadcasts received with RTL-SDR + gr-isdbt-jp (rx1seg) in real time,
together with web channels such as R Channel, TVer Live, ABEMA, YouTube Live,
NHK ONE (NHK G / NHK E), TBS FREE, Niconico Live, and Twitch.

For the detailed developer specification, see [SPEC.md](SPEC.md).

## Requirements

- Ubuntu 26.04 (the tested environment). The Linux version of Google Chrome is officially x86_64 only.
- Watching 1seg requires an RTL-SDR dongle, FFmpeg, and gr-isdbt-jp 1.1 or later.
  TVJP itself still starts without FFmpeg or rx1seg, and web channels can be
  watched (only 1seg becomes unavailable).
- Web channels require a browser (Google Chrome or chromium-browser)
  and chromedriver. If Google Chrome is not installed, there is a fallback
  to chromium-browser, but chromium-browser has no Widevine CDM,
  so DRM-protected streams such as TVer / ABEMA / NHK ONE
  cannot be played.

## Installation

### Install from the deb package (the GUI app; recommended)

Download `tvjp_0.7.2-1_amd64.deb` from the GitHub releases page
(https://github.com/zeroshiki-muse/tvjp/releases) and run:

```sh
sudo dpkg -i tvjp_0.7.2-1_amd64.deb
```

The deb installs: the binary (`/usr/bin/tvjp`; the old name `tv-viewer` is
a symlink), the 1seg playback component (`/usr/lib/tvjp/libtvjp_oneseg.so`),
the launcher, the icon, and the default settings (`/usr/share/tvjp/channels.toml`).
On first launch, the default settings are copied to `~/tvjp/channels.toml` and
used from then on (upgrades do not overwrite them).

Watching 1seg additionally requires the FFmpeg libraries and gr-isdbt-jp
(the deb's Suggests). The FFmpeg libraries can be installed with apt:

```sh
sudo apt install libavformat62 libavcodec62 libavdevice62 libswscale9 libswresample6 libavutil60
```

gr-isdbt-jp is not in the apt repositories, so install its deb from the
GitHub releases page. chromedriver is not bundled in the deb.
A version matching the installed Chrome is downloaded automatically.
For the detailed design, see [SPEC.md](SPEC.md).

After installation, you can launch the app from the app menu by choosing
"TVJP - Television Viewer for Japanese Programs".

### Install with pip (Python API)

You can install it from PyPI with pip.

```sh
pip install tvjp
```

It is a manylinux wheel (Python 3.9+, Linux x86_64, glibc 2.28+) that
bundles a prebuilt `libtvjp.so`, so no compilation is needed at install time.
It gives you the Python API (`import tvjp`) and the `tvjp` command.

```sh
python -m tvjp          # check version, channel list, and diagnostics
python -m tvjp --play abema-news   # check headless playback
```

The `tvjp` command is also available. If the Rust binary is installed it
runs that, and otherwise it runs a simple Python check.
The wheel and the deb can coexist (the deb installs to `/usr/bin/tvjp`,
pip installs to `~/.local/bin/tvjp`). Both `pip install --user` and
`make install` use `~/.local/bin/tvjp`, so whichever is installed later
wins that path. For how to build the wheel from source, see
`SPEC.md` ("pip wheel (項目4)").

### Build & install from source (`make install`)

To build from source and install:

```sh
cd ~/tvjp
make install   # installs to ~/.local/bin (no sudo needed)
```

`make install` installs:

- Binary: `~/.local/bin/tvjp`
- 1seg playback component: `~/.local/lib/tvjp/libtvjp_oneseg.so`
- Launcher: `~/.local/share/applications/tvjp.desktop`
- Icon: `~/.local/share/icons/hicolor/scalable/apps/tvjp.svg`
- Settings: `~/.local/bin/channels.toml` (only on first install; it is not
  overwritten on later installs, so settings saved in the GUI are not lost)

chromedriver for web channels is not installed by `make install`.
A version matching the installed Chrome is downloaded automatically from
Chrome for Testing on first use
(`~/.cache/selenium/chromedriver/linux64/<version>/chromedriver`).
If you manually place a matching one at `~/.local/bin/chromedriver`,
that one takes precedence.

Checksum verification of a downloaded chromedriver is off by default
(only the major-version check via `--version` after extraction runs).
Set `TVJP_VERIFY_CHROMEDRIVER=1` to enable it: the downloaded zip's
size and MD5 are then checked against the object metadata Google
Cloud Storage publishes for it, and the zip's SHA-256 is logged. On
mismatch the download is deleted and an error is returned. Note that
Chrome for Testing publishes no SHA-256, so the SHA-256 itself cannot
be checked against a published value (see SPEC.md).

After installation, you can launch the app from the app menu by choosing
"TVJP - Television Viewer for Japanese Programs". If `~/.local/bin` is not
in your PATH, log in again or check `~/.profile`.

To install system-wide (requires sudo):

```sh
sudo make install PREFIX=/usr/local
```

Uninstall:

```sh
make uninstall   # add the same PREFIX/DESTDIR if you specified one
```

Uninstalling leaves `channels.toml` (audio mode and other settings saved
in the GUI) in place. Delete it manually if you do not need it.

## How to launch

```sh
# Live viewing (starts automatically on ch27 NHK G)
tvjp

# Play a recorded TS file
tvjp --file <recorded-TS-file>
```

On the desktop, you can launch it from the app menu after installation.
It takes about 10–25 seconds from first launch or a channel switch until
video appears (the receiver needs time to start up and sync to the
broadcast signal). Audio comes out of the default audio output
(48kHz stereo).

## Usage

### Choosing a channel

Choose the channel you want from the channel list on the left of the window.
1seg has 9 channels: ch18 tvk / ch20 TOKYO MX / ch21 Fuji TV / ch22 TBS /
ch23 TV Tokyo / ch24 TV Asahi / ch25 Nippon TV / ch26 NHK E / ch27 NHK G.
Web channels include R Channel, TVer Live, ABEMA,
YouTube Live, NHK ONE, TBS FREE, Niconico Live, Twitch, and more.
The ■ / ▶ buttons in the status bar stop and resume playback (for both
1seg and web). ■ is shown while playing, ▶ while stopped. The |◀◀ / ▶▶|
buttons on either side switch channels. A loading indicator (⏳) is shown
until playback starts.

### Media keys

You can also control playback from keyboard media keys (⏹ ▶️ ⏭ ⏮),
the GNOME media controls, or `playerctl` (MPRIS, D-Bus name
`org.mpris.MediaPlayer2.tvjp`). ⏹ stops, ▶️ resumes, and ⏭ / ⏮ switch
to the next / previous channel within the same genre. This works for both
1seg and web. For details, see `SPEC.md` ("メディアキー (MPRIS)").

### Genres

The "ジャンル:" ("Genre:") radio buttons at the top of the window filter
the channel list to the selected genre. The default is "総合" (General).
There are 11 genres:
General (総合), News (ニュース), Sports (スポーツ), Information (情報),
Drama (ドラマ), Music (音楽), Anime (アニメ), Education (教養),
Hobbies (趣味), VTuber, and Age-restricted (年齢制限). Channels with no
genre (all 1seg channels, etc.) belong to "総合" (General). 1seg
(terrestrial digital TV) is shown only when "総合" (General) is selected.

### Watching 1seg

The reception status is shown before the channel name: a green ● means
locked (receiving), a yellow ○ means syncing.

### Watching web channels

Web channels open in a real Google Chrome (or chromium-browser) window.
Chrome is a separate window, but it is overlaid exactly on the tile area,
so it looks embedded in the tile. Operations (playback, login) are done
in the Chrome window, and video and audio come from the Chrome window.
Volume can also be changed from the status bar at the bottom of the window
(see "Volume").

Switching to a channel starts playback automatically, and the video fills
the window (the Chrome window itself remains a normal window).

Press F11 to make the whole app fullscreen. The ⛶ button in the status
bar does the same. The channel list and status bar are hidden and only
the video remains. Press F11 again to restore (for details, see
SPEC.md "全画面表示 (F11キー)").

On a Wayland desktop (GNOME, etc.), Chrome is embedded in the tile by
tvjp's Embedded Wayland Server (the `wayland` feature is enabled by
default since 0.6.0; `make install FEATURES=wayland` is no longer needed.
If built with `--no-default-features`, Chrome does not follow Wayland).

- NHK ONE may require account registration (login).
  Log in inside the Chrome window. The login information
  (cookies) is saved, so you can watch as-is from the next time.
- TVer / ABEMA do not require login. ABEMA may show a free-viewing
  questionnaire on first use.
- Features that require login (such as posting comments) can also be
  used by logging in inside the browser.
- chromium-browser cannot play DRM-protected streams (TVer / ABEMA / NHK ONE).
  Use Google Chrome to play them.

### Audio mode

For dual-audio (main/sub) programs, switch with "音声: 主音声 /
副音声 / ステレオ" ("Audio: Main / Sub / Stereo") at the top of the
window. The switch applies from the next audio without a restart, and
the selection is saved and used on the next launch.

### Volume

The right end of the status bar at the bottom of the window has volume
controls: a speaker button and a slider change the volume of the
currently playing source (1seg / web). Clicking the speaker button
toggles mute on/off. The volume value appears when you hover over
the slider. The settings are saved in `channels.toml` as `volume` /
`muted` and used on the next launch.

### Update channels button

Pressing the "チャンネル更新" ("Update channels") button at the top of
the window fetches the latest channel list from each site and rewrites
`channels.toml`. ABEMA's lineup changes frequently, so use this button
when channels increase or decrease. YouTube Live News is also expanded
per live news channel with this button.

### Python API

You can fetch the channel list, start/stop playback, update channels,
and fetch diagnostics from Python. You can also list genres, fetch a
channel by ID, read settings, set the audio mode, check the browser
version, pause/resume/mute, change the volume, click the video, and move
to the next/previous channel within the same genre while playing. It is
a pure-Python wrapper that calls the shared library `libtvjp.so` via
ctypes (`python/src/tvjp/__init__.py`). For usage, see `SPEC.md`
("共有ライブラリ libtvjp と Python API"). For installation, see
"Install with pip (Python API)" in the "Installation" section.

## Troubleshooting

- **Video takes 10–25 seconds to appear**: This is normal. The receiver
  needs time to start up and sync to the broadcast signal.
- **1seg shows "利用できません" ("unavailable")**: FFmpeg or rx1seg was
  not found. Without FFmpeg, only 1seg is unavailable and web channels
  can be watched. Without rx1seg, install gr-isdbt-jp or specify the
  rx1seg location with `ISDBT_RX1SEG`.
- **A web channel does not open**: chromedriver may not have been found.
  Check `chromedriver` and `selenium_chrome` with `tvjp --diagnostics`.
  chromedriver is not bundled. A version matching the installed Chrome
  is downloaded automatically on first use (a network connection is
  required). It is downloaded to each user's own cache, so it works for
  other users too. If downloading fails, manually place a matching
  version at `~/.local/bin/chromedriver`. Also check that the major
  versions of Google Chrome and chromedriver match. If `/tmp` is full,
  Chrome session creation also fails (if you see `failed to write prefs file`, free up `/tmp`).
- **The Chrome window hides under tvjp**: Clicking the parent window may
  hide Chrome underneath. Click the Chrome window or switch channels
  again to show it.
- **Chrome remains after quitting TVJP**: Chrome started by TVJP quits
  together with it. If any remains, quit it manually. Chrome you opened
  yourself is never quit by TVJP.
- **NHK ONE shows "アカウント登録のお願い" ("Please register an account")**:
  This is a program that requires a license. Log in from the Chrome
  window to play it.

For more on limitations and how it works, see [SPEC.md](SPEC.md).

## A request to website operators (on Chromium / Chrome on Linux)

TVJP is an app for watching legitimate websites with Chromium (CEF) and
real Google Chrome (via Selenium). Watching itself is just viewing the
legitimate streams as they are; it does not download, record, or remove
advertisements.

Even so, on Linux Chromium or Chrome, some sites display "cannot play in
this browser" or fail to start playback. TVJP therefore includes a
last-resort measure of changing the User-Agent per site, but this does not
solve DRM or codec problems. Above all, a situation where viewers must
misrepresent their environment to watch should not be what operators
want either.

We therefore ask that you support legitimate viewing from Chromium /
Chrome on Linux. If you do, this spoofing mechanism becomes unnecessary.

The full text, including our statement of the legal position on this
request (our understanding of Article 20, Paragraph 2, Item 3 of the
Copyright Act (Japan)), is in [SPEC.md](SPEC.md).

## License

- The Rust sources, settings files (`channels.toml`), and this README were
  generated by Muse (Reishiki, Meta's AI agent) and dedicated to the
  public domain under **CC0 1.0 Universal**.
  See `CC0-1.0.txt` for the full text.
- `scripts/rx1seg_live.py` is distributed under the **GNU General Public
  License v3 or later (GPL-3.0-or-later)**. See `GPL-3.0.txt` for the
  full text. Reception at runtime uses gr-isdbt-jp's `rx1seg` (also
  GPL-3.0-or-later, launched as a separate process).
- Dependency crates follow their own licenses. Chrome's Widevine CDM is
  proprietary and is only loaded from the local Chrome installation
  (not redistributed).

For details, see `NOTICE.md`. For the development history, see
`CHANGELOG.md`.
