<div align="center">

<img src="public/logo.svg" width="96" height="96" alt="">

# RL Match Pulse

**Your Rocket League match on your other screen: the score, every player's rank and your MMR, live.**

<!-- languages -->
**English** · [Español](docs/readme/README.es.md) · [Português](docs/readme/README.pt-BR.md) · [Français](docs/readme/README.fr.md) · [Deutsch](docs/readme/README.de.md)

[![Latest release](https://img.shields.io/github/v/release/crazyro6/rl-match-pulse?label=release&color=2f80ed)](https://github.com/crazyro6/rl-match-pulse/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/crazyro6/rl-match-pulse/total?color=2ea44f)](https://github.com/crazyro6/rl-match-pulse/releases)
[![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)](#install)
[![MIT licence](https://img.shields.io/badge/licence-MIT-lightgrey)](LICENSE)
[![Listed on Rustyard](https://rustyard.store/badge.svg)](https://rustyard.store/apps/rl-match-pulse/)

[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-2f80ed?style=for-the-badge)](https://github.com/crazyro6/rl-match-pulse/releases/latest/download/RL-Match-Pulse.msi)

[Website and demo](https://roypara.com/en/pulse/) · [Release notes](https://github.com/crazyro6/rl-match-pulse/releases) · [Report a bug](https://github.com/crazyro6/rl-match-pulse/issues/new/choose)

</div>

Free Windows app, in English and Spanish.

![A live 2v2 match](.github/capturas/partida.png)

## What it does

**Match**
- Score, clock and events (goals, saves, demolitions…) as they happen.
- Rank, division and MMR of every player in 1v1, 2v2 and 3v3, with their career totals.
- Your team's boost. You can't see the other team's: the game doesn't send it while you play.
- Session panel: MMR won or lost, record, streak and averages.

**Profile**
- Career totals and averages; rank, MMR, matches this season and streak in every mode; season
  rewards, your MMR over time and your latest matches.
- Any other player's too: look them up by name or click **Profile** on their card. Add the ones you
  check often to your favourites.
- The app detects which player you are from your matches. You can set a different one in
  **Settings → Profile**.

**History**
- All your matches, grouped into sessions, with charts of your MMR and time played by period and mode.
- A session ends after 2 hours without playing (you can change this) or when you click **New**.
- **Settings → General** exports and imports everything, including favourites, settings and overlays,
  so you can move to another PC.

**Overlay**
- Your data on top of the game: a small overlay and a full one, which show up on every goal and leave
  when play resumes. Each has its own shortcut (**Alt + P** and **Alt + O**, both can be changed).
- You can keep them on screen all the time. When you turn that on, the app tells you what it costs and
  asks you to confirm.
- They work in the game menus too, with your session and the players from your last match. You can turn
  this off.
- In **Settings → Overlay** you drag the elements into place over a screenshot of the game, and choose
  what each one shows and about whom, its size and its background opacity.
- It's off by default. The game has to be in borderless mode.
- While something is showing on top, the game runs a little less smoothly (figures below). While it's
  hidden, it doesn't.

**In the background**
- When you close the window, the app stays next to the clock and keeps recording your matches. To quit,
  right-click its icon and choose **Quit**.
- It tells you when there is a new version. If you click **Update**, it downloads it, installs it and
  reopens by itself.

| Profile | History |
|---|---|
| ![Profile tab](.github/capturas/perfil.png) | ![History tab](.github/capturas/historial.png) |

## Install

You need Windows 10 or 11.

1. Download the installer and open it. It isn't signed, so Windows will warn you: **More info → Run
   anyway**.
2. With Rocket League closed, edit `TAGame\Config\DefaultStatsAPI.ini` in the folder where the game is
   installed and change `PacketSendRate=0` to `PacketSendRate=30`. Leave the rest as it is.

3. Open the game and join a match. The app connects by itself.

The first time, the app asks for your language and guides you through these steps. To see them again:
**Settings → About → Getting started guide**.

To see it without the game: **Settings → About → Demo mode**.

### If something doesn't work

| What happens | What to do |
|---|---|
| It doesn't connect, or the dashboard is choppy | The game keeps its own copy of the settings in `Documents\My Games\Rocket League\TAGame\Config\TAStatsAPI.ini`. With the game closed, check that it also says `PacketSendRate=30` there, and that `Port` is the same as in **Settings → Game connection** (49123). |
| A player shows “No rank data” | Prime can't find them. On Switch this is normal. |
| The app thinks you are another player | Click **This is me** on your card. It remembers it. |
| Your MMR is grey and says “Pending” | It doesn't count your last match yet: the game takes about a minute to update it. Casual matches don't change it, and the notice goes away by itself after 10 minutes. |
| The game says a duplicate login was detected | You entered a Prime token from the account you play with. Use one from a secondary account, or remove it. |

## Ranks and privacy

The match is read from the **Stats API**, the data the game itself provides on your PC. It doesn't
include ranks: those come from [Prime](https://prime.rocketplanet.gg).

```
App → roypara.com/api/rank → own server → Prime
```

- You don't need an account or any setup.
- The app sends the name and ID of the players in the match, including you, and of anyone you look up.
  The server keeps no record of who is looked up. Its code is in [`server/`](server/README.md) (README
  in Spanish).
- If the server doesn't answer, the match ranks are requested from tracker.gg, which often blocks them.
- The app also asks GitHub whether there is a new version.
- Your history and favourites stay on your PC.

**With your own token (optional).** If you have approved access to
[Prime](https://prime.rocketplanet.gg/access), you can paste your token in **Settings → Ranks**, and the
app will ask Prime directly. It has to be from a **secondary Epic account**: Prime signs into the game
with it, and with your main account it would kick you out of the match.

## Performance

Measured in a real 7-minute 1v1 match, with version 0.4.2 for the visible window and 0.4.0 for the
tray, on a PC with an i5-14600KF. Rocket League was using 1.8 cores and 6.5 GB at the same time.

| | Average CPU | Peak | Memory |
|---|---|---|---|
| Window visible | 2.6% of one core | 6.2% | 90 MB |
| In the tray | 0.1% of one core | 1.3% | 4-6 MB |

With the overlay on and the window closed, during a match: about 10 MB and 0.5% of one core, measured
with a simulated 2v2 on a GitHub Actions Windows machine, with boost showing.

What the game notices, measured with PresentMon in a 2v2 with bots (1440p, 165 Hz, Radeon RX 9060 XT):

| Overlay | FPS | From frame to screen |
|---|---|---|
| Hidden | 232 | 1.4 ms |
| Showing | 219 | 8.5 ms |

This is the worst case and doesn't always happen: with a window on top, Windows sometimes composes the
image instead of passing it straight to the monitor. Windows decides, and it can change from one launch
of the game to the next with the same overlay. Using another kind of window (layered, DirectComposition,
opaque) doesn't prevent it, and neither does adding a transparent fullscreen one: over 8 launches, there
was a cost 19 out of 32 times without it and 15 out of 32 with it. The only sure way is to hide the
overlay while you play, which is why by default it only shows on goals.

CPU use is measured in CPU cycles, adding up the WebView2 processes. The normal Windows counter gives
random figures with bursts this short.

To keep it that way:
- In the tray there is no window: it is destroyed completely, and Rust keeps counting and saving. When
  the app starts with Windows, the window isn't even created: the settings it needs are in `prefs.json`.
- No continuous animations: they force a redraw at the monitor's refresh rate.
- Messages from the game are read right away, but passed to the window in batches (10, 4 or 1 times a
  second, depending on **Settings → Performance**).
- The overlay is made of native windows with a still image, which only changes when a value changes.
- No GPU, and below-normal priority: the game comes first.

## Development

Built with [Tauri](https://tauri.app): Rust and React. You need Node.js 24, Rust and the Visual Studio
*Build Tools* with C++.

| Command | |
|---|---|
| `npm install` | Dependencies |
| `npm run dev` | Opens the app with hot reload |
| `npm test` and `npm run lint` | JavaScript tests and ESLint |
| `cargo test --lib` (in `src-tauri/`) | The app's Rust tests; `core/`, `prime/` and `server/` have their own, with `cargo test` |
| `npm run app` | Installers, in `src-tauri/target/release/bundle/` |

To try a build without clashing with the installed app, give it another identity:
`npx tauri build --no-bundle --config '{"identifier":"com.rlmatchpulse.test"}'`

### How it's organised

- **`core/`**: the match (who you are, the mode, who wins), the session, the MMR, the history and its
  backup, whom to ask for ranks and when, what the overlay shows and where everything goes, and demo
  mode. In Rust, with no screen, network or clock of its own: the app uses it as is, and the website demo
  uses it compiled to WebAssembly.
- **`src-tauri/src/`**, what a browser can't do:
  - `live.rs` connects to the game and passes the data to `core/`, whether there is a window or not. It
    saves it to disk and, if there is a window, sends it what has changed.
  - `overlay.rs`: the overlay windows on top of the game and their shortcuts. `draw.rs` draws them with
    Direct2D.
  - `ranks.rs` decides where to ask for ranks: Prime, the server or tracker.gg.
  - `lib.rs`: window, tray, files and updates.
- **`src/`**, what you see:
  - `live.js` receives what changes in the match, the session and the history, and requests whatever is
    needed.
  - `welcome.js`: when the first-run guide shows and which step it's on.
  - `ranks.js` stores your Prime token and who you are; it gets the ranks from Rust.
  - `overlayModel.js`: what you can choose for the overlay. The editor in the settings shows what Rust
    draws, so it looks the same as in the game.
  - `backup.js`: which settings go into the backup, and applying them when you import it.
  - `profile.js` and `updates.js`: the Profile tab and new versions (installed by `update_install`, in
    `lib.rs`).
- **`prime/`**: talking to Prime, in Rust. Used by both the app and the server.
- **`server/`**: the rank server, also in Rust.
- **`design/logo/`**: the logo and `build.py`, which generates it (`cd design/logo && python build.py`).

The data is in `%APPDATA%\com.rlmatchpulse.desktop`: the history in `sessions.json`, the current session
and who you are in `session.json`, and in `prefs.json` a copy of the settings Rust uses, so it can start
without a window.

### Decisions you can't see in the code

- **Who you are.** The game doesn't say: it's worked out from whom the camera follows. **This is me**
  always wins.
- **Who wins.** The final score; if a whole team leaves, the one that stays. If the MMR changes
  afterwards, the MMR decides.
- **The mode** is known from the highest number of players there have been: 2, 4 or 6.
- **An MMR change of more than 50** doesn't come from one match: the total is adjusted without counting
  it towards any match.

### Publishing a version

1. Change the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.
2. With the change in `main`, create the tag with the release notes as its message and push it:
   `git tag -a vX.Y.Z -F novedades.md && git push origin vX.Y.Z`. GitHub builds the installers, tests
   the app and publishes the release, with `RL-Match-Pulse.msi` (the download) and
   `RL-Match-Pulse-setup.exe`, named exactly like that: the website and the app link to those names.
   To see it as a draft first, without a tag: **Actions → Instalador → Run workflow**.

   The setup is only there to update the apps that were installed with it. Antivirus engines wrongly flag
   it far more often than the MSI, even though the program inside is the same.

   The release also includes `latest.json`, which the app updates from. It is signed with the
   `TAURI_SIGNING_PRIVATE_KEY` secret, which pairs with `pubkey` in `tauri.conf.json`. **If that key is
   lost, installed apps will no longer accept updates** and have to be reinstalled by hand.
3. Rebuild the [download page](https://github.com/crazyro6/rl-pulse-landing-page), which reads the
   version when it is built.

The first version, a local website with Node, is in the history, in commit
[`f7c6749`](https://github.com/crazyro6/rl-match-pulse/tree/f7c674964c6ad2619b260286af34e793e2df0112).

## Contributing

Bug reports, ideas and pull requests are welcome, in English or Spanish. See
[CONTRIBUTING.md](CONTRIBUTING.md). Security problems: [SECURITY.md](SECURITY.md).

## Support the project

The app is free. If you like it, you can [buy me a coffee on Ko-fi](https://ko-fi.com/roypara).

## Licence

The code is [MIT](LICENSE): you can use it, change it and share it if you keep the copyright notice.

The licence doesn't cover the following, because they belong to others: the rank icons (`public/ranks/`)
and the game images (`public/hud.webp` and the screenshots), from Epic Games; and the Ko-fi button
(`public/kofi.png`).

## Legal notice

Unofficial app, not affiliated with Psyonix or Epic Games.

Portions of the materials used are trademarks and/or copyrighted works of Epic Games, Inc. All
rights reserved by Epic. This material is not official and is not endorsed by Epic.
