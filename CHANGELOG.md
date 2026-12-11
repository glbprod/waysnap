# Changelog

## 0.3.0 — unreleased

### Added
- **Vertical columns**: `Super + 1 / 2 / 3 / 4` puts the active window in
  column 1 to 4, left to right: full height, a quarter of the screen wide.
  They are labwc regions (`waysnap-col-1` … `waysnap-col-4`) declared inside
  the waysnap block, so `waysnap uninstall` removes them too; regions you
  defined yourself are kept. Listed by `waysnap keys`.

### Fixed
- The shortcut window no longer overflows small screens (e.g. the
  800×480 Raspberry Pi display): the list scrolls when it does not fit.

## 0.2.0 — 2026-12-11

First version offered as a ready-to-install package. Supported: Raspberry Pi
OS trixie, labwc ≥ 0.20.2, Raspberry Pi 4 and 5 (arm64).

### Fixed
- **Super+arrows no longer disable quarter snapping.** The 0.1.0 block
  redefined them without `combine="yes"`, overriding labwc's own defaults.
- **labwc's default keybindings (Alt+Tab, Alt+F4…) are kept.** When the
  waysnap block would be the only keybindings labwc reads, waysnap adds
  `<default />`. It does not add a second `<default />` when one is already
  read (e.g. `/etc/xdg/labwc/rc.xml` under `labwc -m`, the Raspberry Pi OS
  session), because that would override the system's own keybindings such
  as the volume keys.
- Without `-m`, a new `~/.config/labwc/rc.xml` starts from a copy of the
  system `rc.xml` instead of masking it.
- `rc.xml` is written atomically (temporary file, fsync, rename), keeps its
  permissions and, if it is a symlink, the link.
- A malformed `rc.xml`, or a waysnap block that is incomplete or present
  twice, is refused instead of patched.
- SIGHUP is only sent if `$LABWC_PID` really is a labwc process.

### Added
- `waysnap install --dry-run`: show the change as a diff, write nothing.
- `waysnap uninstall`: remove the waysnap block and reload labwc; a
  `rc.xml` that waysnap created is deleted. `--restore` puts
  `rc.xml.waysnap.bak` back. `--dry-run` as well.
- `waysnap keys` (Super+F1): a window listing the shortcuts actually
  installed, in French or English, following the GTK theme. Esc, a click
  outside or Super+F1 again closes it. `waysnap keys --text` prints the
  same list in the terminal. It renders with OpenGL (`GSK_RENDERER=ngl`,
  `GDK_DISABLE=vulkan`) to avoid GTK's Vulkan warning on the Pi, unless you
  set `GSK_RENDERER` yourself.
- `--no-reload` for `install` and `uninstall`; the modifier is validated.
- Debian package (`make deb`).

### Changed
- The `gui` cargo feature (on by default) pulls in GTK4 and
  gtk4-layer-shell. Build with `--no-default-features` for a CLI-only
  binary.
- Release builds run natively on arm64 in Debian trixie and publish a
  `.deb` instead of a bare cross-compiled binary.

## 0.1.0

First release: `install`, `show-config`, `reload`.
