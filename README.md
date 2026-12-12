# Sonora

Audio effects and a soundboard for PipeWire, in one app — a modern take on the
"EasyEffects + Soundux" workflow, with a Rust engine and a Svelte UI.

```
apps/desktop        Tauri v2 shell + Svelte 5 interface
crates/core         shared data model (presets, pads, status) — serde only
crates/engine       PipeWire filter-chain host, DSP, soundboard, persistence
```

## What already works

| Area | State |
| --- | --- |
| Virtual devices | `sonora.effects.input` (Audio/Sink) and `sonora.effects.output` (Audio/Source) are created by loading `libpipewire-module-filter-chain` into Sonora's own PipeWire context — the same mechanism EasyEffects uses. |
| Equalizer | 10 RBJ biquad bands (`bq_peaking`, `bq_lowshelf`, `bq_highshelf`, `bq_highpass`, `bq_lowpass`), live graph rebuild on change. |
| Pre-amp / output gain | `linear` builtin nodes inside the chain. |
| Extra effects | **Add effect** opens a searchable picker and inserts modules after the equalizer: extra **Gain** stages (`linear`) and **Convolver** reverb from any impulse-response WAV/FLAC. The kernel is energy-normalised on load so a hot IR cannot clip the chain. Modules the bundled `filter-chain` cannot run stay disabled and labelled. |
| Soundboard | Decoded with symphonia (wav/mp3/flac/ogg/m4a), mixed on a real-time thread with a lock-free command queue, played into the same sink so pads are processed too. |
| Microphone | Capture stream on a selectable source (pinned by node id), mixed with the pads before the chain. Live input meter shows the raw level before EQ. |
| Devices tab | Pick the input and output device, hear the processed signal on speakers (monitor), or generate a sine/pink/white test signal at any frequency. |
| Pad shortcuts | Click the key chip on a pad and press a combination (`Ctrl+Shift+1`, `F8`, `Num+`, …). Stored in the config and matched on `KeyboardEvent.code`. |
| Players / Recorders | Every client stream linked to Sonora is listed with its volume and mute, read and written through the node's `Props` parameter (`SPA_PROP_volume`, `SPA_PROP_mute`). Streams are matched to Sonora by watching `Link` globals, so apps playing straight to another sink are left alone. |
| Meters | Capture tap on the virtual **source** (post-EQ, so the meter shows what apps actually receive), plus the raw mic tap; atomic peaks read by the UI at ~11 Hz. |
| Persistence | `~/.config/sonora/config.json` (preset, pads, master, devices, monitor, shortcuts). |
| UI | EQ curve with draggable bands, signal-path view, soundboard grid, devices + test signals, routing + diagnostics. |
| Browser preview | `pnpm dev` alone mocks the whole engine, so the UI can be designed without audio. |

Measured during development, with a 1 kHz sine at amplitude `0.5` and a flat
preset:

| Path | Result |
| --- | --- |
| `sonora.effects.input` → `sonora.effects.output` | peak `0.5000` (unity) |
| microphone → chain → output | peak `0.4621` (pad bus runs at unity, then `tanh` soft clip) |
| test tone, gain 1.0 → speaker | peak `0.4000` |
| monitor (loopback), gain 1.0 → speaker | peak `0.4621` |
| monitor off | peak `0.0000` |
| extra Gain, `-6 dB` | peak `0.2316` (≈ `0.4621 × 0.501`) |
| Convolver with an IR, `0 dB` | peak `0.6870`, reverb tail of ~0.9 s for a 0.4 s clip |

## Not there yet

- **Limiter** is modelled, persisted and shown in the UI, but the `filter-chain`
  builds we target only ship biquads, `linear`, `mult`, `param_eq`, `delay` and
  `convolver` as builtins — no limiter, compressor or denoiser. It is the first
  candidate for the LV2 host slot, and the same is true for every greyed entry
  in the Add-effect picker.
- **System-wide hotkeys**. Pad shortcuts currently fire while the Sonora window
  has focus, which is the only reliable option without extra plumbing on
  Wayland. The `org.freedesktop.portal.GlobalShortcuts` portal *is* available on
  KDE here, so binding the same combos through `ashpd` is the next step.
- **Per-app routing** (pin a specific app to the sink automatically).
- Monitor devices are not offered as an input source: PipeWire exposes them as
  ports of the sink, not as nodes, so selecting one needs a different link path.
- Live parameter updates without rebuilding the graph: today every change
  reloads the module, which costs a short mute.

## Requirements

PipeWire 1.x with `wireplumber`, plus the Tauri build dependencies:

```sh
# Arch / CachyOS
sudo pacman -S --needed base-devel rust nodejs pnpm pipewire wireplumber \
  gtk3 webkit2gtk-4.1 libsoup3
```

Rust 1.85+ (edition 2024). `libpipewire-0.3` headers come with the `pipewire`
package.

## Run

```sh
cd apps/desktop
pnpm install
pnpm tauri dev        # full app with real audio
pnpm dev              # browser-only UI preview, engine mocked
```

Release build:

```sh
cd apps/desktop
pnpm tauri build      # deb + AppImage in src-tauri/target/release/bundle
```

## Using it

1. Start Sonora; the two virtual devices appear immediately.
2. Point the app you want processed at **Sonora Mic** (`sonora.effects.input`),
   or set it as the default sink:
   ```sh
   pactl set-default-sink sonora.effects.input
   ```
3. Select **Sonora Output** (`sonora.effects.output`) as the microphone in
   Discord, OBS, Zoom, etc.
4. Open **Devices** to pick the microphone Sonora should capture. The input
   meter jumps when you speak; use **Test** to send a tone to a speaker and
   **Monitor** to hear the processed signal on your headphones.
5. Soundboard pads play into the same sink, so they get EQ'd as well. Click the
   small key chip on a pad, press a combination, and it is saved. Bindings fire
   while the Sonora window has focus.
6. Open **Streams** to see which apps are routed through Sonora and to set each
   app's own volume or mute. The list follows the PipeWire graph live, so it
   empties when playback stops.
7. On **Effects**, press **Add effect** to insert a trim stage or a convolution
   reverb after the equalizer. A convolver asks for an impulse response; pick any
   WAV/FLAC. Use the row's level slider to set how much of it you want, and the
   switch to bypass it without losing the settings.

Check the graph from a terminal at any time:

```sh
pw-cli ls Node | grep -A2 sonora
pw-top
```

## Engine notes

- Two threads, two PipeWire contexts:
  - **streams** — soundboard output + meter capture, one main loop.
  - **chain** — owns the context that hosts the `filter-chain` module, since
    modules can only be (un)loaded on the thread owning their context.
- The audio callback only pops from a `crossbeam_queue::ArrayQueue`, mixes
  pre-decoded `Arc<[f32]>` voices with linear-interpolated rate conversion, and
  soft-clips with `tanh`. No allocation, no locks, no syscalls on the hot path.
- Every stream renders exactly `chunk().size()` bytes per cycle. `data()` maps
  the whole buffer, and filling all of it made PipeWire drop the surplus —
  audible as stuttering pads and a dirty microphone. Capture taps read the same
  bound, so stale buffer contents never leak into the mix.
- The preset → graph mapping lives in `crates/engine/src/filterchain.rs` and is
  covered by unit tests; the UI draws the same RBJ response locally in
  `src/lib/dsp.ts` so the curve matches the audible result.

Probe the real graph without starting the UI:

```sh
# load the filter-chain for 10 s and inspect it from another terminal
cargo run -p sonora-engine --example chain_probe

# start the whole engine headless: import a file, play it, watch the meters
cargo run -p sonora-engine --example engine_probe -- some-sound.wav
```

Both examples take env overrides so a single change can be measured with `pw-cat`
(`PREAMP=-6`, `BAND=5:12`, `HOLD=1`, `PRINT_METERS=1`); `XDG_CONFIG_HOME=/tmp/sonora`
keeps the probe away from your real `~/.config/sonora/config.json`.
`streams_probe` is the Players/Recorders check: start it, play a file into
`sonora.effects.input` with `pw-cat`, and it prints each stream with its volume;
`SET_VOLUME=0.4` / `SET_MUTE=1` change the first stream and the engine meter
shows the effect.

`pad_probe` plays one imported clip into the chain and prints the meter, which
is how the stutter fix and the extra modules were measured:
`EXTRA=gain GAIN_DB=-6` or `EXTRA=convolver IR=/path/to/impulse.wav` while
recording `sonora.effects.output` with `pw-cat`.

`engine_probe` additionally accepts `SONORA_MIC=<source-node>`,
`MONITOR_MODE=off|loopback|tone`, `MONITOR_DEVICE=<sink-node>`,
`MONITOR_GAIN=0..2`, `TONE_SHAPE=sine|pink|white` and `TONE_HZ=<hz>`, which is
how the speaker/test paths were measured without the UI.

## Roadmap

1. LV2 plugin slot (`type = lv2` nodes are already supported by the installed
   `spa` plugin) — limiter, compressor, convolution reverb.
2. Output to speakers instead of the virtual mic, with a monitor toggle.
3. System-wide pad shortcuts through `GlobalShortcuts` (KDE portal) and a tray icon.
4. Multiple presets/profiles, switching by output device.
5. Spectrum analyser and LUFS metering.

## License

GPL-3.0-or-later. This is a clean-room implementation: no code from
EasyEffects or Soundux was used.
