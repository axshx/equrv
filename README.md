# equrv

A 10-band equaliser for PipeWire, with a terminal UI and CLI. A small daemon
puts the EQ in front of your default output, so everything you play gets
equalised and your volume keys keep working as before.

![equrv demo](contrib/demo.gif)

## Install

Arch (installs through pacman, so `sudo pacman -Rns equrv` removes it):

```sh
git clone https://github.com/axshx/equrv && cd equrv/packaging/arch
makepkg -si
```

It'll be on the AUR once registration reopens.

Nix:

```sh
nix profile install github:axshx/equrv
```

Prebuilt: download the x86_64 binary from the
[latest release](https://github.com/axshx/equrv/releases/latest), unpack it and put
`equrv` in `~/.local/bin`. Needs glibc 2.39 or newer.

Elsewhere, install it with Cargo. Needs Rust 1.88 or newer (use [rustup](https://rustup.rs)
if your distro's is older), `pkg-config`, a C compiler and the PipeWire headers.

```sh
cargo install --git https://github.com/axshx/equrv
```

It lands in `~/.cargo/bin`; run `cargo uninstall equrv` to remove it.

## Run

```sh
equrv --daemon   # the EQ, leave it running
equrv            # the controls
```

Keep your speakers or headphones as the default output; WirePlumber routes
their audio through EQurv and follows you when you switch outputs. Apps that
are set to a specific device skip the EQ. Needs WirePlumber 0.5 or newer.

Start on login with Hyprland (`hyprland.lua`):

```lua
hl.on("hyprland.start", function ()
  hl.exec_cmd("equrv --daemon")
end)
```

or, with the Arch package, `systemctl --user enable --now equrv.service`.

## Controls

| Key | Action |
| --- | --- |
| ← / → or h / l | Select band |
| ↑ / ↓ or k / j | Adjust 0.5 dB |
| K / J | Adjust 0.1 dB |
| [ / ] | Preamp |
| p / s | Presets / save preset |
| b | Bypass |
| 0 / r | Reset band / flat |
| Space | Hide details |
| ? | Help |
| q | Quit |

Preamp turns everything down before the EQ. If loud tracks crackle with a
preset, lower it a little.

The built-in presets are from [Hapibits' 10-band presets](https://hapibits.com/echo/learn/best-10-band-equalizer-presets)
([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), with names lowercased.

## CLI

```sh
equrv preset list | load NAME | save NAME
equrv band 3 set 2.5
equrv band 3 adjust -0.5
equrv preamp set -4
equrv bypass toggle
```

## Themes

`equrv --theme catppuccin`. Built in: `terminal` (default), `catppuccin`,
`gruvbox`, `nord`, `tokyo-night`, `dracula`. Or your own with
`--theme-file my-theme.json`:

```json
{ "accent": "#cba6f7", "muted": "#9399b2", "track": "#45475a" }
```

## Tests

```sh
cargo test
EQURV_INTEGRATION=1 cargo test --test pipewire_integration   # uses a private PipeWire server
```

Settings and presets are stored in `~/.local/state/equrv/state.json`.

## License

Copyright (c) 2026 axshx. [GPL-3.0](LICENSE).
