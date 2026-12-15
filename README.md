# waysnap

Window snapping keybindings for **labwc** (Wayland), with a Super+F1 window
that lists them.

`waysnap install` adds a clearly delimited block of `SnapToEdge` keybindings
to `~/.config/labwc/rc.xml` and reloads labwc. `waysnap uninstall` takes it
out again. There is no daemon: once installed, labwc does all the work.

---

## Supported

| | |
|---|---|
| System | Raspberry Pi OS trixie (64-bit) |
| Hardware | Raspberry Pi 4, Raspberry Pi 5 (arm64) |
| Compositor | labwc ≥ 0.20.2 (the version Raspberry Pi OS ships) |

waysnap may work elsewhere (any labwc ≥ 0.20.2 session), but only the setup
above is tested.

---

## What labwc already does, and what waysnap adds

labwc 0.20.2 already has, **without waysnap**:

| Shortcut | Action |
|---|---|
| `Super + ← → ↑ ↓` | Half of the screen; two arrows in a row give a quarter (`←` then `↑` = top-left) |
| `Super + A` | Maximize / restore |
| `Alt + Tab`, `Alt + F4`, `Super + D`… | Window switching, close, show desktop… |

Raspberry Pi OS adds `Ctrl + Alt + ← / →` (left / right half) and
`Ctrl + Alt + ↑ / ↓` (maximize / restore).

**waysnap adds:**

- `Super + F`: maximize / restore.
- `Super + keypad 7 / 9 / 1 / 3`: a quarter in one keystroke.
- `Super + 1 / 2 / 3 / 4`: a full-height column, a quarter of the screen
  wide, from left to right.
- `Super + F1`: a window listing the shortcuts (see below).
- A safe way in and out: a diff before anything is written, an atomic write,
  a backup, and an uninstall that leaves no trace.
- The same keybindings with another modifier (`--modifier A` for Alt…).

waysnap also redefines `Super + arrows`, identically to labwc's defaults
(`combine="yes"`), so they keep working when the defaults are not loaded
(see below).

> **Upgrading from 0.1.0:** the 0.1.0 block redefined `Super + arrows`
> *without* `combine="yes"`, which disabled quarter snapping. Run
> `waysnap install` again to fix it.

---

## Shortcuts installed

| Shortcut | Action |
|---|---|
| `Super + ←` / `→` | Left / right half |
| `Super + ↑` / `↓` | Top / bottom half |
| Two arrows in a row | Quarter (`←` then `↑` = top-left) |
| `Super + F` | Maximize / restore |
| `Super + keypad 7` / `9` | Top-left / top-right quarter |
| `Super + keypad 1` / `3` | Bottom-left / bottom-right quarter |
| `Super + 1` / `2` / `3` / `4` | Column 1 to 4, left to right: full height, a quarter of the screen wide |
| `Super + F1` | Show / hide the shortcut window |

The shortcut window lists the shortcuts actually installed (it reads the
block in your `rc.xml`, so it shows your modifier). It follows your GTK theme,
speaks French or English according to `LANG`, and closes with `Esc`, a click
outside, or `Super + F1` again. `waysnap keys --text` prints the same list in
the terminal.

---

## Install

### Debian package (recommended)

Download `waysnap_0.3.0-1_arm64.deb` from the release page, then:

```sh
sudo apt install ./waysnap_0.3.0-1_arm64.deb
waysnap install --dry-run   # see exactly what would change
waysnap install             # write it and reload labwc
```

The package only installs `/usr/bin/waysnap` and its documentation. Each user
who wants the shortcuts then runs `waysnap install` in their own session.

### From source

```sh
sudo apt install libgtk-4-dev libgtk4-layer-shell-dev   # for the window
make release && make install          # to ~/.local/bin
make deb                              # or build the .deb (needs cargo-deb)
```

Without GTK, build the terminal-only variant:
`cargo build --release --no-default-features`.

---

## Commands

```sh
waysnap install [--modifier W] [--dry-run] [--no-reload]
waysnap uninstall [--restore] [--dry-run] [--no-reload]
waysnap keys [--text]
waysnap show-config [--modifier W]    # print the block, change nothing
waysnap reload                        # same as `labwc -r`
```

`--modifier` takes labwc modifiers: `W` (Super), `A` (Alt), `C` (Ctrl),
`S` (Shift), `M`, `H`, or a combination such as `C-A`.

---

## Uninstall

```sh
waysnap uninstall           # every user who ran `waysnap install`
sudo apt remove waysnap
```

`waysnap uninstall` removes only the waysnap block and reloads labwc; the
rest of your `rc.xml` is left as it is. If waysnap had created `rc.xml` and
you did not add anything to it, the file is deleted. The backup
`rc.xml.waysnap.bak` (your `rc.xml` from before the first `waysnap install`)
is kept; delete it once you no longer need it.

`waysnap uninstall --restore` instead puts that backup back and deletes it.
**It undoes every change made to `rc.xml` since the first install**, not only
waysnap's: check with `waysnap uninstall --restore --dry-run` first.

---

## How waysnap edits rc.xml

- The block sits between `<!-- waysnap: ... -->` and `<!-- end waysnap -->`.
  Everything outside it is yours and is never changed. Installing again
  replaces the block: running `waysnap install` twice gives the same file.
- The file is written atomically (temporary file, then rename) with its
  permissions kept; a symlinked `rc.xml` stays a symlink.
- A malformed `rc.xml`, or a waysnap block that is incomplete or present
  twice, is refused: nothing is written.
- **labwc's default keybindings.** labwc only loads its defaults (Alt+Tab,
  Alt+F4…) when it reads no keybindings at all, or when a file contains
  `<keyboard><default /></keyboard>`. waysnap adds `<default />` to its block
  only when nothing else would keep them. Raspberry Pi OS starts labwc with
  `-m`, so `/etc/xdg/labwc/rc.xml`, which already has `<default />`, is
  read too. waysnap then adds nothing, because a second `<default />` would
  override the system's own keybindings, such as the volume keys.
- Without `-m`, your `rc.xml` hides the system one entirely. If you have no
  `rc.xml` yet, waysnap starts from a copy of the system one so none of its
  settings are lost.

---

## Known limitations

- `sudo apt remove waysnap` cannot edit users' `rc.xml`: run
  `waysnap uninstall` first, or the shortcuts stay (and `Super + F1` does
  nothing).
- waysnap finds out whether labwc runs with `-m` through `$LABWC_PID`. Run
  `waysnap install` from inside your labwc session. Run from elsewhere, it
  assumes no `-m` and says so.
- `Super + F1` runs `waysnap keys` through `$PATH`: the binary must be in
  `/usr/bin` (package) or in a directory on labwc's `PATH`.
- The shortcut window needs a session D-Bus to stay single-instance, and the
  layer-shell protocol to sit above other windows. Elsewhere it opens as an
  ordinary window that closes when it loses focus.
- `rc.xml` is edited as text, not parsed as XML. Unusual layouts (closing
  root tag on the same line as other content, `<keybind>` inside CDATA…)
  are handled conservatively, but not exhaustively.
- The columns are labwc *regions* (`waysnap-col-1` … `waysnap-col-4`). Their
  size is a share of the output's usable area, i.e. without panels: a quarter
  of the width, the full height under the panel. When the width is not a
  multiple of 4, labwc rounds to the pixel.
- Declaring regions also turns on a labwc feature: while moving a window
  with the mouse, holding Ctrl, Alt, Shift or Super shows the regions and
  drops the window into one. Your own `<regions>`, if any, are kept.
- Columns are fixed at four. Other layouts (thirds, 2/3 + 1/3) and
  arranging several windows at once are not supported yet.

---

## Project layout

```
waysnap/
├── Cargo.toml        — clap; GTK4 + gtk4-layer-shell behind the `gui` feature; cargo-deb metadata
├── Makefile          — build / install / deb targets
├── CHANGELOG.md
├── RELEASING.md      — how to publish a version
├── rc.xml.demo       — annotated example rc.xml
├── src/
│   ├── main.rs       — CLI (install / uninstall / keys / show-config / reload)
│   ├── rcxml.rs      — rc.xml text transformations (block, columns, <default />, plans)
│   ├── labwc.rs      — paths, -m detection, SIGHUP
│   ├── fsops.rs      — atomic write, backup
│   ├── diff.rs       — unified diff for --dry-run
│   ├── keys.rs       — installed shortcut list, French / English
│   └── gui.rs        — shortcut window (feature `gui`)
└── tests/            — end-to-end tests in a temporary XDG_CONFIG_HOME
```

---

## License

MIT, see [LICENSE](LICENSE).

---

## About

Version 0.1.0 was entirely written by **Claude Sonnet 4.6** via
**[OpenCode](https://opencode.ai)**, an AI-powered coding agent for the
terminal. From architecture decisions to edge-case handling and unit tests,
every line of Rust was generated through a conversational session — no manual
coding involved.

Version 0.2.0 (safe install, uninstall, shortcut window, Debian package)
was written with **Claude Opus 5.5** via **[Claude Code](https://claude.com/claude-code)**,
in the same way.

**Lead developer:** glbprod — architecture, requirements & prompt engineering
**Code generation:** Claude Sonnet 4.6 via OpenCode (0.1.0), Claude Opus 5.5 via Claude Code (0.2.0, 0.3.0)
