# SHELLOOP

<!-- CDL branding -->
<p><a href="https://djshellshoxxx.github.io/circuitdriftlabs/"><img src="branding/cdl-mark.svg" width="40" height="40" alt="Circuit Drift Labs"></a></p>

**[Circuit Drift Labs](https://djshellshoxxx.github.io/circuitdriftlabs/)** · [All projects](https://djshellshoxxx.github.io/circuitdriftlabs/#projects) · [Branding guide](CDL-BRANDING.md)
<!-- /CDL branding -->

SHELLOOP is a terminal-only real-time music instrument: a live step sequencer plus a playable synthesizer designed for Windows, Linux and macOS.

All seventeen specifications (`docs/specs/01`–`17`) are implemented, plus the musical editing commands (scales, chords, arpeggiator, humanize, ratio trigs, tap tempo, metronome, count-in, autosave). The twelve v1 specs are: multitrack engine, live pattern editing, synth/filter/ADSR, WAV samples, scenes and chains, MIDI learn, effects, a full-screen terminal UI, per-step parameter locks, resampling, a retrospective performance black box and invariant-locked pattern variation. SHELLOOP also ships as a **CLAP instrument plugin** (`clap-plugin/`). Release builds are published on the GitHub Releases page as a Windows `.exe`, Linux and native macOS binaries, plus CLAP and VST3 plugins. macOS releases include separate Apple Silicon and Intel archives. The sound-design expansion adds a modulation matrix with macros (spec 13), sample shaping and slices (spec 14) and creative effects (spec 15), described below. Physical audio-hardware latency and MIDI-controller validation is tracked separately in `docs/HARDWARE-ACCEPTANCE.md`.

## Implemented

- Sample-frame transport and exact in-block event offsets
- Deterministic pattern scheduling with independent lengths, probability, swing, microtiming, ratchets, ratio conditions and humanize
- Live JSON pattern playback in the CPAL audio callback with preallocated scheduling buffers
- Bounded 1–16 track synth engine with stable track IDs, independent pattern lengths, mute/solo, smoothed gain/pan and stereo output
- Space play/pause and Backspace restart controls for loaded patterns
- Separate real-time synth paths for live keyboard/MIDI performance and sequenced playback
- Fixed-capacity polyphonic voice allocation with deterministic stealing, sustain and panic/all-voices-off
- Real-time oscillator synth rendering at the actual CPAL device sample rate
- CPAL audio-device enumeration, default/named-device selection and guarded output streams
- MIDI 1.0 note/CC/pitch-bend decoding and `midir` input enumeration/connection
- Live MIDI note, sustain and panic routing into the synth
- MIDI hot-plug polling/reconnect with panic on disconnect to avoid stuck notes
- Computer-keyboard performance mapping, octave controls, panic and quit
- Crossterm key-release reporting where supported, with a timed note-off fallback on older terminals
- Bounded control/MIDI/sequencer queues and no blocking terminal or filesystem work in the audio callback
- Project validation and atomic JSON persistence
- Background WAV writer and preallocated real-time recording bridge
- Experimental PC-speaker probe: Linux console speaker ioctl and Windows Beep compatibility mode
- Bounded recording queues and master-output protection
- Optional live ASCII waveform (oscilloscope or scrolling peak history), toggled with Tab
- WAV sample tracks (spec 04): one-shot, gate and loop playback, reverse, pitch, fades, bounded voices and memory budget
- Scenes and chains (spec 05): per-track pattern libraries, bar-quantized scene launch on one shared frame, looping bar-counted chains
- MIDI learn (spec 06): learn any mixer/synth/effect parameter or transport/scene action, pickup/scale/jump, toggle/momentary/trigger buttons, persisted per project
- Effects (spec 07): saturation, tempo-syncable delay and reverb as 4 inserts per track, 2 send buses and 4 master inserts, all preallocated
- Full-screen workstation (spec 08): `--tui` with transport, tracks, pattern grid, inspector, XY pad, command line, MIDI-learn and help modes
- Per-step parameter locks (spec 09): trigless locks, base/effective separation, restore at the next step, stop/panic restore
- Internal resampling (spec 10): sample-accurate master or track capture to a new sample track or replacing a track's sample
- Performance black box (spec 11): `--black-box-seconds` keeps the last 1–120 s; F8 saves a WAV plus JSON event sidecar
- Invariant-locked variation (spec 12): seeded, reproducible pattern variations that keep locked anchors, rhythm, contour, count or range
- Modulation matrix (spec 13): 2 LFOs (sine, triangle, saw, square, seeded sample-and-hold; Hz or tempo divisions), 2 macros, mod wheel, envelopes, velocity and key tracking routed through up to 8 routes per synth patch
- Sample shaping and slices (spec 14): per-track low-/high-pass filter, drive, ADSR amplitude envelope, zero-latency transient shaper, up to 128 slices selected by note, seeded random or step lock, offline transient detection
- Creative effects (spec 15): tempo-synced multimode filter, stereo chorus/flanger and quantized beat repeat, usable as inserts, sends or master effects, with two performance macros per effect chain and per-scene recall
- Euclidean rhythms (spec 16): `euclid <hits> [rotation]` rewrites the selected pattern as one undoable, pattern-quantised edit
- Bitcrusher (spec 17): bit-depth and sample-rate reduction as an effect kind
- Slice detection (spec 14): `slice detect`, with slice maps committed on the bar
- CLAP instrument plugin: polyphonic synth with 23 automatable parameters (including LFO/mod-wheel/macro modulation), host-synced sequencer and saved state
- Windows/Linux/macOS all-feature compile, test, strict Clippy and optimized-release CI gates
- Tag-triggered release workflow publishing the Windows `.exe`, Linux build and CLAP plugins with SHA-256 checksums

## Command line

```text
Usage: shelloop [OPTIONS]

Options:
  --audio-device <NAME>  Select an audio output device by exact name
  --midi-name <NAME>     Select a MIDI input port by exact name
  --midi-index <INDEX>   Select a MIDI input port by zero-based index
  --polyphony <VOICES>   Set synth polyphony from 1 to 256 (default: 16)
  --pattern <FILE>       Load a validated JSON pattern for live playback
  --project <FILE>       Load a validated multi-track project
  --record <FILE>        Record the mono master output to a 32-bit float WAV
  --pc-speaker-test      Play a short experimental PC-speaker probe tone and exit
  --pc-speaker-frequency <HZ>  Probe frequency, 37-32767 Hz (default: 440)
  --pc-speaker-duration <MS>   Probe duration, 1-5000 ms (default: 250)
  --bpm <TEMPO>          Set sequencer tempo from 20 to 400 (default: 120)
  --steps-per-beat <N>   Set sequencer grid density from 1 to 64 (default: 4)
  --list-devices         List available audio and MIDI devices
  --mouse-xy             Enable terminal mouse XY performance control
  --waveform             Show the ASCII waveform at startup (Tab toggles it)
  --waveform-style <S>   Waveform style: scope or history (default: scope)
  --no-midi              Disable MIDI input
  -h, --help             Print help
```

List devices before starting:

```bash
shelloop --list-devices
```

Start with the default audio device and first MIDI input:

```bash
shelloop
```

Select hardware explicitly:

```bash
shelloop --audio-device "Focusrite USB" --midi-name "Launchkey MIDI" --polyphony 24
```

Play the included example pattern at 138 BPM:

```bash
shelloop --pattern patterns/example-bassline.json --bpm 138 --steps-per-beat 4
```

Run the included three-track example project (more examples, including WAV drum tracks, are in `projects/`):

```bash
shelloop --project projects/example-multitrack.json --no-midi
```

The example intentionally uses 15-, 16- and 12-step patterns so the tracks phase against one another while sharing one sample-frame transport. Track gain/pan/mute/solo state is loaded from the project, and panning is rendered through the stereo output path.

### Live pattern editing

When a multi-track project is running, press `:` to enter the live edit command prompt. Step numbers entered by the user are one-based. Examples:

```text
track 2
step 5 toggle
step 5 note 38
step 5 velocity 0.82
step 5 gate 0.6
step 5 probability 0.7
step 5 ratchets 3
step 5 micro +120
length 15
swing 0.12
rotate right 1
euclid 5 2
undo
redo
```

Press Enter to queue the command or Esc to cancel command entry. Step-level edits default to the next step boundary. Pattern length and rotation changes default to the current pattern boundary. The control thread owns the editable draft and undo/redo history; the real-time thread receives only fixed-capacity compiled revisions. Rapid edits to one track coalesce through one pending revision slot, with the newest revision winning before activation.

Run without MIDI:

```bash
shelloop --no-midi
```

Enable mouse XY Performance Mode:

```bash
shelloop --mouse-xy
```

With a pattern or multi-track project loaded, hold the left mouse button and drag inside the terminal. X crossfades between the live synth (left) and sequencer/project mix (right); Y controls overall performance level. Without a sequencer source, X is ignored and Y controls the live synth level. Mouse capture is disabled again when Shelloop exits.

### Musical tools

These commands work on the selected track and pattern, from the same `:` prompt. Each pattern change is one undoable edit, queued through the normal quantised revision path (`undo` reverts it). Chords, ratios and humanize are stored in the pattern JSON only when used.

```text
scale C major               # session scale: scale ROOT KIND | scale off | scale list
scale snap on               # typed `step N note X` snaps to the scale (scale snap off to disable)
scale apply                 # snap every note of the selected pattern to the scale
chord C4 min7 1             # write a chord at the selected step; optional inversion 0..3
arp A3 min up 2 2           # arpeggio from the selected step: MODE up|down|updown|random, OCTAVES 1..4, RATE 1..16 steps
euclid 5 8 rotate 1 note 36 # Euclidean rhythm: HITS STEPS, replaces the pattern rhythm (length becomes STEPS)
humanize 8 0.06             # random timing (±ms, deterministic per step) and velocity (±); humanize off
ratio 5 1:2                 # step 5 sounds on every other loop (P:Q = play on P of every Q cycles); ratio 5 off
pattern copy | pattern paste | pattern clear | pattern transpose -5
tap                         # tap tempo: call repeatedly; two or more taps set the tempo (20..400 BPM)
metronome on 0.4            # click on each beat, accented on bar downbeats; metronome off
countin 1                   # play starts after one bar of clicks (countin 0 disables; pause during count-in cancels)
autosave every 30           # autosave NAME.autosave.json beside the project every 30 s when edited (autosave on|off)
help                        # every command, grouped
```

Notes:

* `swing` (existing) is the per-pattern groove; `humanize` adds random jitter on top. Jitter is keyed on the pattern seed and step index, so the result is identical however audio blocks are split.
* `ratio` is per step; it combines with the existing per-step `step N probability`, so both must pass.
* A chord is one step note plus extra notes that sound with it. Clearing or toggling a step removes its chord and ratio.
* `pattern rotate` and `length` carry chords and ratios with their steps. `shift` is covered by `rotate left|right N`.
* `tap` re-grids playback from the current playhead. Scene and chain bar lengths keep their old tempo until the next restart, and an edit queued by a quantised boundary right after a tap uses the absolute bar grid, so it can land up to one step away from the new grid.
* Autosave writes the current project to a sidecar file with the same atomic write as `save`; the project file itself changes only on an explicit `save`. Scale settings and the tap state are session-only and are not saved.
* The master bus already passes through a tanh soft clipper (`protect_master`), so no separate limiter is added.

Examples: `patterns/example-euclid-minor7.json` (5-of-8 Euclidean bass with minor-7 voicings, humanize and a 1:2 ratio) and `patterns/example-pentatonic-arp.json` (an A minor pentatonic arpeggio).

### ASCII waveform

Press **Tab** at any time (outside the `:` edit prompt) to show or hide a live
ASCII waveform of the master output. It is pinned to the bottom third of the
terminal and redraws about 30 times a second; status and edit messages keep
scrolling in the rows above it. Press **Shift+Tab** to switch style:

- `scope` — a triggered oscilloscope of the last ~40 ms. Periodic sounds hold
  still, so you can see the oscillator shape, filter sweeps and chords beating.
- `history` — a scrolling peak overview, newest on the right, that pulses with
  the beat like a DAW clip.

```text
-- wave: scope   peak   -2.1 dBFS -- Tab hide, Shift+Tab style -----------------
    ##                  ###                 ###                  ##
#######             ##### #              #### #              #######
#........##........##........##......####......####......####......####......###
          ##### #              #### #              #### #              #######
              ##                  ###                  ##                  ##
```

Start with it visible, or pick the style up front:

```bash
shelloop --waveform
shelloop --waveform --waveform-style history
```

The display is off by default and costs the audio thread one atomic load per
sample while hidden. When visible, the audio callback only stores samples into
a fixed 16384-sample lock-free ring; all drawing happens on the terminal thread.
Quiet signals are drawn at their true size and loud ones are scaled to fit, so
silence stays flat. The terminal must be at least 20 columns by 12 rows; if it
is resized below that, the waveform hides itself and says why. Resizing clears
the screen and redraws the panel.

Record the protected mono master output while performing:

```bash
shelloop --record take.wav
```

Record a pattern performance:

```bash
shelloop --no-midi --pattern patterns/example-bassline.json --bpm 138 --record bassline-take.wav
```

Recording uses the actual selected output device sample rate, writes 32-bit float WAV data on a background writer thread, and reports dropped/rejected blocks when the session ends.


### Experimental PC-speaker probe

To test whether Shelloop can invoke the platform PC-speaker path:

```bash
shelloop --pc-speaker-test
```

Choose a different frequency or duration:

```bash
shelloop --pc-speaker-test --pc-speaker-frequency 880 --pc-speaker-duration 300
```

On Linux, Shelloop attempts the kernel console PC-speaker tone ioctl through `/dev/console` or `/dev/tty0`. The machine must actually have a PC speaker/buzzer and the process must have permission to access the console device.

On Windows, this uses the Win32 `Beep` compatibility API. Modern Windows normally routes that sound through the default audio device rather than directly driving a motherboard speaker, so Shelloop reports it as compatibility output instead of claiming physical BIOS-speaker access.

`--list-devices` also reports the platform PC-speaker backend under **Special outputs**.

## Windows: complete setup and testing guide

Shelloop targets 64-bit Windows. There are two ways to run it: download the prebuilt release, or build from source.

### Option A: use the prebuilt Windows release

Open the repository's **Releases** section and download either the single executable or the full bundle (VERSION is the release tag, for example `v1.1.0-rc.1`):

```text
shelloop-VERSION-windows-x86_64.exe          standalone executable
shelloop-VERSION-windows-x86_64.zip          executable + example projects + shelloop.clap
shelloop-clap-VERSION-windows-x86_64.zip     CLAP plugin only
```

Extract the ZIP to a normal writable folder, for example:

```text
C:\Tools\shelloop\
```

The extracted directory will contain at least:

```text
shelloop.exe
shelloop.clap
README.md
LICENSE
patterns\
projects\
```

Open PowerShell in that directory. In File Explorer you can click the address bar, type `powershell`, and press Enter.

Confirm that the executable starts:

```powershell
.\shelloop.exe --help
```

List the audio and MIDI devices visible to Shelloop:

```powershell
.\shelloop.exe --list-devices
```

Then start with the Windows default audio output and the first available MIDI input:

```powershell
.\shelloop.exe
```

If no MIDI keyboard is connected, start with MIDI disabled:

```powershell
.\shelloop.exe --no-midi
```

To open the full-screen workstation with the bundled example:

```powershell
.\shelloop.exe --project projects\example-performance.json --tui
```

### Option B: build the current version from source

Shelloop is written in Rust and uses the normal Windows MSVC Rust toolchain.

#### 1. Install Git

Install Git for Windows if `git` is not already available. Confirm it from PowerShell:

```powershell
git --version
```

#### 2. Install the Microsoft C++ build tools

Install **Visual Studio 2022 Build Tools** or Visual Studio 2022 with the **Desktop development with C++** workload enabled. The Rust MSVC target needs the Microsoft linker and Windows SDK supplied by this workload.

After installation, a normal PowerShell window should be sufficient once Rust is installed.

#### 3. Install Rust

Install Rust using `rustup` and use the stable MSVC toolchain. After installation, close and reopen PowerShell, then verify:

```powershell
rustc --version
cargo --version
rustup show
```

The active host/toolchain should be the 64-bit MSVC target, normally:

```text
x86_64-pc-windows-msvc
```

If required, set it explicitly:

```powershell
rustup default stable-x86_64-pc-windows-msvc
```

#### 4. Clone Shelloop

Choose a working folder and clone the repository:

```powershell
cd $HOME\Documents
git clone https://github.com/djshellshoxxx/shelloop.git
cd shelloop
```

The current playable development work is on:

```text
main
```

Switch to it:

```powershell
git fetch origin
git switch main
```

Confirm the branch:

```powershell
git branch --show-current
```

It should print:

```text
main
```

#### 5. Run the automated tests

Start with the core test suite:

```powershell
cargo test --all-targets
```

Then test the actual Windows runtime feature set:

```powershell
cargo test --all-targets --features realtime-audio,midi,terminal-ui
```

Run strict Clippy checks as well:

```powershell
cargo clippy --all-targets --features realtime-audio,midi,terminal-ui -- -D warnings
```

These are the same main Rust checks used by the Windows CI job.

#### 6. Build the optimized executable

Build the release version with audio, MIDI and terminal UI enabled:

```powershell
cargo build --release --features realtime-audio,midi,terminal-ui
```

The executable will be created at:

```text
target\release\shelloop.exe
```

Test it:

```powershell
.\target\release\shelloop.exe --help
```

### Windows audio setup

Shelloop uses CPAL to access the Windows audio system. For the first test, set the Windows output device you want to use as the normal Windows default output, then run:

```powershell
.\target\release\shelloop.exe --no-midi
```

To see the exact device names Shelloop can select:

```powershell
.\target\release\shelloop.exe --list-devices
```

Use the audio device name exactly as Shelloop prints it:

```powershell
.\target\release\shelloop.exe --audio-device "YOUR EXACT DEVICE NAME" --no-midi
```

For example, if the device list contains `Speakers (Focusrite USB Audio)`, run:

```powershell
.\target\release\shelloop.exe --audio-device "Speakers (Focusrite USB Audio)" --no-midi
```

If a USB interface is not listed, confirm that Windows can play ordinary system audio through it first, then close and reopen Shelloop after reconnecting the interface.

### Windows MIDI setup

Connect the MIDI keyboard/controller before starting Shelloop, then list devices:

```powershell
.\target\release\shelloop.exe --list-devices
```

Select a MIDI port by exact name:

```powershell
.\target\release\shelloop.exe --midi-name "YOUR MIDI PORT NAME"
```

Or select it by the zero-based index shown in the device listing:

```powershell
.\target\release\shelloop.exe --midi-index 0
```

A useful first hardware test is:

```powershell
.\target\release\shelloop.exe --audio-device "YOUR AUDIO DEVICE" --midi-name "YOUR MIDI PORT" --polyphony 24
```

Play several notes at once, use the sustain pedal, release notes in different orders, and disconnect/reconnect the MIDI controller. Shelloop's MIDI reconnect path sends panic/all-notes-off when a connection disappears so stale notes should not remain sounding.

### Test without a MIDI controller

The computer keyboard can play the synth directly. Start Shelloop without MIDI:

```powershell
.\target\release\shelloop.exe --no-midi
```

The keyboard layout is:

```text
Lower row: Z S X D C V G B H N J M
Upper row: Q 2 W 3 E R 5 T 6 Y 7 U
```

Use:

```text
[     octave down
]     octave up
!     panic / all notes off
~     quit
Esc   quit
```

Windows supplies key press, repeat and release events directly, so computer-keyboard note releases should behave more naturally than terminals that only report key presses.

### Test the sequencer

An example pattern is included in the repository. Run it at 120 BPM:

```powershell
.\target\release\shelloop.exe --no-midi --pattern .\patterns\example-bassline.json --bpm 120 --steps-per-beat 4
```

Or at a faster tempo:

```powershell
.\target\release\shelloop.exe --no-midi --pattern .\patterns\example-bassline.json --bpm 138 --steps-per-beat 4
```

While a pattern is loaded:

```text
Space       play / pause
Backspace   restart pattern from frame zero
!           panic / all notes off
Esc or ~    quit
```

You can still play the live synth over the sequencer because live performance and sequenced playback use separate synth paths.

### Recommended first Windows QA session

For the first real-machine test, use this order:

1. Run `--help` and confirm the executable starts.
2. Run `--list-devices` and confirm the intended audio device is shown.
3. Run `--no-midi` and test computer-keyboard notes.
4. Test octave up/down and panic.
5. Load `patterns\example-bassline.json` and test play, pause and restart.
6. Connect a MIDI controller and confirm note-on/note-off behavior.
7. Test chords up to the selected polyphony value.
8. Test sustain-pedal press/release.
9. Disconnect and reconnect the MIDI controller while Shelloop is running.
10. Let it run continuously and listen for crackles, dropouts, stuck notes, timing jumps or pitch changes.
11. Repeat using the desired USB audio interface instead of the Windows default device.

For beta validation, note the audio interface model, MIDI controller model, Windows version, sample rate shown/used by the device, and any audible glitch or unexpected console message.

### Useful Windows commands

List devices:

```powershell
.\target\release\shelloop.exe --list-devices
```

Default audio, no MIDI:

```powershell
.\target\release\shelloop.exe --no-midi
```

Specific audio output:

```powershell
.\target\release\shelloop.exe --audio-device "DEVICE NAME" --no-midi
```

Specific audio and MIDI devices:

```powershell
.\target\release\shelloop.exe --audio-device "DEVICE NAME" --midi-name "MIDI PORT" --polyphony 24
```

Pattern playback:

```powershell
.\target\release\shelloop.exe --pattern .\patterns\example-bassline.json --bpm 138 --steps-per-beat 4 --no-midi
```

Run tests:

```powershell
cargo test --all-targets --features realtime-audio,midi,terminal-ui
```

Build release executable:

```powershell
cargo build --release --features realtime-audio,midi,terminal-ui
```

### Windows troubleshooting

**`cargo` or `rustc` is not recognized**

Close and reopen PowerShell after installing Rust. If it still fails, verify that `%USERPROFILE%\.cargo\bin` is on the user PATH.

**Linker errors such as `link.exe not found`**

Install or modify Visual Studio 2022 Build Tools and enable **Desktop development with C++**, including the Windows SDK. Then reopen PowerShell and build again.

**No audio device appears**

Verify that Windows recognizes the device and can play normal system audio through it. Disconnect/reconnect USB audio hardware, then restart Shelloop and run `--list-devices` again.

**The wrong audio device is used**

Run `--list-devices`, copy the exact printed name, and pass it to `--audio-device` in quotes.

**No MIDI port appears**

Connect and power on the controller before running `--list-devices`. Close DAWs or utilities that may have exclusive access to the MIDI device and try again.

**A MIDI port disconnects during use**

Leave Shelloop running and reconnect it. The runtime polls for MIDI device changes and attempts to reconnect the selected target. It also sends panic when the connection is lost to reduce the chance of stuck notes.

**Notes are too loud, distorted or clipped**

Reduce the Windows/interface output volume while testing. Shelloop applies master-output protection, but hardware gain staging still matters.

**Crackles or dropouts**

Close high-CPU applications, avoid Bluetooth audio for latency testing, use a wired/USB interface where possible, and test again. Record the device model and circumstances because physical latency/xrun tuning remains part of the beta QA gate.

**PowerShell blocks execution**

Shelloop is an `.exe`, not a PowerShell script, so PowerShell execution-policy changes should normally not be required. Run it with an explicit relative path such as `.\shelloop.exe` or `.\target\release\shelloop.exe`.

**Windows SmartScreen warns about the beta executable**

The release may not yet have an established code-signing reputation. Verify that the file came from this repository's Releases page and compare its SHA-256 hash with the published `.sha256` file before running it.

To calculate the downloaded ZIP hash yourself:

```powershell
Get-FileHash .\shelloop-VERSION-windows-x86_64.zip -Algorithm SHA256
```

Compare that value with:

```text
shelloop-VERSION-windows-x86_64.zip.sha256
```

### Current Windows limitations

Automated Windows CI proves that the all-feature code compiles, tests, passes strict Clippy and produces an optimized executable, but CI cannot prove real speaker output, real MIDI-controller behavior, end-to-end latency, xrun/dropout behavior or sound quality on physical hardware.

`--record <FILE>` records the protected mono master mix. Resampling and the black box capture stereo.

## macOS: install and build

Shelloop runs natively on Apple silicon and Intel Macs (macOS 11 or later). Real-time audio uses CoreAudio and MIDI uses CoreMIDI, so no extra audio packages are needed; installing the Xcode Command Line Tools is enough for building.

Physical audio-interface and MIDI-controller behavior on macOS is not yet validated on hardware. CI builds and tests the standalone app, CLAP and VST3 on Apple silicon and Intel runners.

### Option A: use the prebuilt macOS release

Download from the Releases page (VERSION is the release tag):

```text
shelloop-VERSION-macos-arm64.tar.gz         standalone binary + example projects + shelloop.clap (Apple silicon)
shelloop-VERSION-macos-x86_64.tar.gz        the same bundle for Intel Macs
shelloop-clap-VERSION-macos-arm64.tar.gz    CLAP plugin only (use macos-x86_64 on Intel)
shelloop-vst3-VERSION-macos-arm64.tar.gz    VST3 plugin only (use macos-x86_64 on Intel)
```

Check the download against its checksum file, then unpack it:

```sh
shasum -a 256 -c shelloop-VERSION-macos-arm64.tar.gz.sha256
tar -xzf shelloop-VERSION-macos-arm64.tar.gz
./shelloop-VERSION-macos-arm64/shelloop --list-devices
```

**Gatekeeper blocks the beta build.** The binaries and plugin bundles are ad-hoc signed (`codesign -s -`) but not notarized, so macOS quarantines files downloaded from the internet. Remove the quarantine attribute once after unpacking (adjust the paths to where you put the files):

```sh
xattr -dr com.apple.quarantine ./shelloop-VERSION-macos-arm64
```

The ad-hoc signature only proves the bundle is intact; it does not identify a publisher. Only run builds you downloaded from this repository's Releases page.

Install the plugins into the per-user folders and rescan in your host:

```sh
mkdir -p ~/Library/Audio/Plug-Ins/CLAP ~/Library/Audio/Plug-Ins/VST3
cp -R shelloop-clap-VERSION-macos-arm64/shelloop.clap ~/Library/Audio/Plug-Ins/CLAP/
cp -R shelloop-vst3-VERSION-macos-arm64/SHELLOOP.vst3 ~/Library/Audio/Plug-Ins/VST3/
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/CLAP/shelloop.clap ~/Library/Audio/Plug-Ins/VST3/SHELLOOP.vst3
```

### Option B: build the current version from source

```sh
xcode-select --install                  # once, if the Command Line Tools are missing
# Install Rust from https://rustup.rs (stable toolchain)
git clone https://github.com/djshellshoxxx/shelloop.git
cd shelloop
cargo test --workspace --all-targets --features realtime-audio,midi,terminal-ui
cargo build --release --features realtime-audio,midi,terminal-ui
./target/release/shelloop --list-devices
./target/release/shelloop --no-midi --pattern ./patterns/example-bassline.json --bpm 138
```

To build the CLAP plugin as a macOS bundle (see `clap-plugin/README.md`):

```sh
cargo build --release -p shelloop-clap
mkdir -p shelloop.clap/Contents/MacOS
cp target/release/libshelloop_clap.dylib shelloop.clap/Contents/MacOS/shelloop
# Write shelloop.clap/Contents/Info.plist (CFBundleExecutable = shelloop,
# CFBundlePackageType = BNDL); see clap-plugin/README.md for the file.
codesign --force --sign - shelloop.clap
```

To build the VST3 plugin, install CMake (`brew install cmake`) and run:

```sh
python3 scripts/build_vst3.py vst3-out
```

The result is `vst3-out/SHELLOOP.vst3`. Apply the same `xattr -dr com.apple.quarantine` step to any plugin you copy from a download.

## Pattern JSON

Patterns are validated before the audio stream starts. Each step is either `null` or an object with note, velocity, gate, probability, ratchets and signed microtiming in sample frames. Example:

```json
{
  "name": "Example",
  "seed": 42,
  "swing": 0.08,
  "channel": 1,
  "steps": [
    {"note": 36, "velocity": 0.9, "gate": 0.7, "probability": 1.0, "ratchets": 1, "microtiming_frames": 0},
    null
  ]
}
```

The included `patterns/example-bassline.json` demonstrates probability, ratchets, swing and microtiming.

Three optional keys carry the musical tools. Each is omitted when unused, so existing files load and save unchanged:

* `chords`: `[{"step": 0, "notes": [51, 55, 58]}]`, extra notes that sound with a step's note. The step must have a note; at most five extra notes.
* `ratios`: `[{"step": 7, "play": 1, "of": 2}]`, sound on loop cycles where `loop % of == play - 1`.
* `humanize`: `{"timing_frames": 120, "velocity": 0.08}`, deterministic per-step jitter (timing up to 9600 frames, velocity up to 0.5).

## Live keyboard controls

The playable synth uses a two-row piano layout:

```text
Lower: Z S X D C V G B H N J M
Upper: Q 2 W 3 E R 5 T 6 Y 7 U
```

`[` and `]` shift octave, `!` sends panic/all-notes-off, `Tab` shows/hides the ASCII waveform, `Shift+Tab` switches its style, and `~` or `Esc` quits. With a pattern loaded, Space toggles sequencer play/pause and Backspace restarts from frame zero. `--mouse-xy` enables left-button drag performance control, using X as live/sequencer crossfade and Y as overall level. Windows provides key press/repeat/release events directly. On Unix-like terminals, Shelloop requests the crossterm/kitty keyboard enhancement protocol so notes can be released correctly. If the terminal does not support it, Shelloop falls back to bounded timed note releases and reports that limitation at startup.

## Build

Install a current stable Rust toolchain. Linux builds with real-time audio require ALSA development headers. macOS needs only the Xcode Command Line Tools (see [macOS: install and build](#macos-install-and-build)).

Core-only build and tests:

```bash
cargo build
cargo test --all-targets
```

Full runtime build:

```bash
cargo build --release --features realtime-audio,midi,terminal-ui
```

Full runtime tests:

```bash
cargo test --all-targets --features realtime-audio,midi,terminal-ui
```

On Debian/Ubuntu:

```bash
sudo apt-get install libasound2-dev
```

## Real-time design

The CPAL callback owns separate `RealtimeSynth` instances for live performance and pattern playback. UI and MIDI threads communicate through fixed-capacity channels. The renderer is constructed only after CPAL reports the selected device's actual sample rate, preventing pitch/timing errors caused by assuming 44.1 or 48 kHz.

Pattern files are read and validated before audio starts. The callback uses a preallocated `LiveSequencer` event cache and pending note-off storage, so pattern scheduling does not perform filesystem work or intentionally grow queues while rendering. Sequencer transport commands use their own bounded channel, allowing a pattern panic/restart without cutting off live keyboard or MIDI voices.

MIDI input is also bounded. Malformed messages and queue overflows are counted instead of panicking. The terminal loop periodically re-enumerates MIDI devices; if the selected target disappears it requests panic before dropping the connection and reconnects when the target returns.

The WAV recording layer uses a background writer thread and a separate preallocated real-time bridge. Full buffers are passed to the writer with nonblocking bounded-channel operations, then cleared and recycled back into the pool instead of allocating a new audio block for every callback buffer.

## v1 workstation guide

Load a project and open the full-screen interface:

```text
shelloop --project projects/example-performance.json --tui
shelloop --project projects/example-performance.json --tui --black-box-seconds 60
```

`example-performance.json` has a locked bass with saturation and delay inserts, three sample tracks, a delay send, a reverb send, master saturation, three scenes (Intro, Groove, Drop) and a looping chain called Main.

Full-screen keys (press `?` inside the UI for the complete list):

| Mode | Keys |
|---|---|
| Everywhere | `Ctrl+Q` quit, `?`/F1 help, `:` command line, F2–F7 launch scenes 1–6, F8 save black box, F9/F10 mute/solo the selected track |
| Perform | `Z`–`M` and `Q`–`U` notes, `[` `]` octave, Space play/pause, Backspace restart, `<` `>` previous/next scene, Up/Down choose track, Tab to the grid |
| Pattern edit | Left/Right move the cursor, Space/Enter toggle a step, `n`/`N` note, `v`/`V` velocity, `g`/`G` gate, `p`/`P` probability, `r`/`R` ratchets, `t`/`T` microtiming, Tab to the inspector |
| Inspector | Up/Down choose a parameter, Left/Right adjust (Shift = coarse), `l` MIDI-learn the parameter |

The line interface (without `--tui`) accepts the same commands after `:`. Type `help` for the full list. The most useful ones:

```text
scene launch drop            # on the next bar (add now|beat|step to change)
chain start main | chain stop | chain pause | chain resume
step 5 toggle                # one-based steps; also selects step 5 for locks
lock filter.cutoff 4800      # parameter lock on the selected step
lock fx.0.drive 18           # lock an insert effect parameter by name
lock sample.pitch -12        # sample tracks: pitch, gain or reverse
unlock filter.cutoff | locks
fx list | fx track 0 mix 0.4 | fx send_b 0 decay 0.8 | fx master 0 bypass on
gain 0.8 | pan -0.2 | send a 0.3 | mute | solo | master 0.9
learn filter.cutoff          # move a knob, then: learn confirm
learn scene.next | learn transport.play | mappings | unlearn 3
variation lock rhythm on | variation preview --seed 821 --amount 0.3 | variation accept
resample arm master bars 4   # starts on the next bar
resample destination new-track | resample normalize on
blackbox save | blackbox status
save                         # writes the project, including mappings and locks
```

Resampled audio is written to `<project folder>/captures/Resample-NNNN.wav` (change it with `--capture-directory`). Black-box takes go to `./shelloop-takes` (change it with `--black-box-directory`).

## Sound design: modulation, macros, sample shaping and creative effects

Two example projects show the new features:

```text
shelloop --project projects/example-sound-design.json --tui
shelloop --project projects/example-sliced-break.json --tui
```

### Modulation matrix and macros (spec 13)

A synth patch may carry an optional `modulation` object (omitted = no modulation, so every existing project sounds exactly as before). It holds two LFOs, two macro values and up to eight routes:

```json
"modulation": {
  "lfos": [{"wave": "sine", "rate_hz": 0.35}, {"wave": "triangle", "sync": "1/4", "retrigger": true}],
  "macros": [0.25, 0.0],
  "routes": [
    {"source": "lfo1", "dest": "filter_cutoff", "amount": 0.35, "smoothing_ms": 20},
    {"source": "mod_wheel", "dest": "filter_cutoff", "amount": 0.6}
  ]
}
```

| Item | Values |
|---|---|
| Sources | `lfo1`, `lfo2`, `amp_env`, `filter_env`, `velocity`, `key_track`, `mod_wheel` (MIDI CC 1), `macro1`, `macro2` |
| Destinations | `tuning` (amount 1.0 = 12 semitones, total clamped to ±24), `pulse_width`, `filter_cutoff` (1.0 = 4 octaves, clamped to ±8), `filter_resonance`, `amplitude` (gain × (1 + sum), clamped 0–2), `pan`, `effect_wet` (adds to the track's send levels) |
| LFO waves | `sine`, `triangle`, `saw`, `square`, `sample_hold` (deterministic per `seed`) |
| LFO rate | `rate_hz` 0.01–50, or `sync` `1/1 1/2 1/4 1/8 1/16 1/32 1/4t 1/8t 1/16t 1/4d 1/8d` (follows the project tempo) |
| LFO phase | `retrigger: true` restarts at every note, `false` free-runs so all notes share one phase |

Order of evaluation: base patch value → active step lock → summed modulation → final clamp. Modulation is evaluated every 16 samples and linearly interpolated; per-route `smoothing_ms` adds a one-pole smoother.

Live editing (selected synth track):

```text
mod add lfo1 filter_cutoff 0.5 25     # source dest amount [smoothing_ms]
mod set 2 velocity amplitude 0.3
mod off 1 | mod on 1 | mod remove 1 | mod clear | mod list
synth macro1 0.7                       # also macro2, lfo1_rate, lfo2_rate
synth lfo1_wave triangle               # sine|triangle|saw|square|sample_hold (or 0-4)
synth lfo1_sync 1/8                    # or off
```

`macro1`, `macro2`, `lfo*_rate`, `lfo*_wave` and `lfo*_sync` are normal synth parameters, so they can be MIDI-learned (`learn macro1`) and parameter-locked per step (`lock macro1 0.9`). The inspector lists each route with its destination range.

### Sample shaping and slices (spec 14)

Sample settings accept two optional blocks. Omit them and playback is unchanged.

```json
"sample": {
  "path": "samples/break.wav", "mode": "one_shot",
  "slices": {"regions": [{"start": 0.0, "end": 0.125}, {"start": 0.125, "end": 0.25}],
             "select": "note", "base_note": 36},
  "sample_shaping": {"filter_mode": "low_pass", "filter_cutoff": 9000, "drive_db": 3,
                     "envelope": {"attack_secs": 0.002, "decay_secs": 0.08, "sustain": 0.6, "release_secs": 0.03},
                     "transient_attack": 0.35, "transient_sustain": -0.2}
}
```

* **Slices** (≤128, normalised positions, no overlaps). `select`: `none` (whole sample; step locks can still pick a slice), `note` (note `base_note + n` plays slice *n*; other notes are silent) or `random` (seeded, reproducible; resets on panic/restart). Slices honour `reverse`, `root_note`, `gate`/`loop` mode and the sample's play region.
* **Shaping**: `filter_mode` `off|low_pass|high_pass` with `filter_cutoff` (20–20000 Hz) and `filter_resonance` (≤0.95); `drive_db` 0–24 (0 = off); optional ADSR `envelope` (in `one_shot` mode note-off is still ignored); `transient_attack` / `transient_sustain` −1…1 (zero latency, 0 = off). Stages with neutral settings are skipped entirely.
* **Step locks**: `lock sample.slice 3` (one-based slice, 0 = none) and `lock sample.filter_cutoff 800` (also switches the filter on for that step).

Commands (selected sample track; every edit is validated as a unit, applies to new notes and can be undone):

```text
slice auto 8 | slice add 0.0 0.25 | slice delete 3 | slice clear | slice list
slice detect 16 0.5   (offline transient detection of the track's WAV; defaults 16 and 0.5)
slice assign note 36 | slice assign random 99 | slice assign none
sample filter lowpass 900 0.3 | sample filter off
sample drive 6 | sample envelope 0.01 0.1 0.6 0.3 | sample envelope off
sample transient 0.5 -0.25 | sample undo
```

Slice maps (from `slice` commands, `slice detect` and undo) take effect on the next bar of the project grid; a stopped track or a restart applies them at once. Offline detection is also available to tooling as `shelloop::detect_slices`.

### Creative effects (spec 15)

Use these `kind`s in a track `inserts` list, a send bus or `master`. Parameters are addressed by name (`fx track 0 cutoff 800`) and by index for locks and MIDI learn.

| Kind | Parameters |
|---|---|
| `filter` | `mode` 0 LP / 1 BP / 2 HP, `cutoff`, `resonance` (≤0.95), `env_amount` (envelope follower, −1…1), `sync` (0 off, 1–6 tempo divisions for a cutoff sweep), `depth`, `mix` |
| `chorus` | `mode` 0 chorus / 1 flanger, `rate_hz`, `sync`, `depth`, `feedback` (−0.9…0.9), `width` (stereo LFO phase), `mix` |
| `beat_repeat` | `division` (0 ¼, 1 ⅛, 2 1/16, 3 1/32, 4 ⅛ triplet), `repeats` (0 = hold), `reverse`, `gate` (seeded probability of muting a repeat), `mix`, `active`, `seed` |
| `bitcrusher` | `bits` 1–16 (signed quantiser depth, 16 nearly transparent), `downsample` 1–32 (sample-and-hold frames), `mix`. No buffers, no latency (spec 17) |

Performance macros: every effect chain (a track's inserts, a send bus, the master chain) has two macro knobs that drive one effect parameter each across its whole range, using the parameter's own response curve. Assign and move them live, and store per-scene positions in the project file; they are recalled through the normal smoothed parameter path when the scene launches.

```text
fxmacro assign track 1 0 cutoff      # chain, macro 1|2, slot, parameter
fxmacro track 1 0.75                 # move macro 1 of the selected track's chain (0..1)
fxmacro list | fxmacro remove track 1
```

```json
"effect_macros": [{"location": {"track": 2}, "index": 1, "slot": 0, "param": "cutoff", "value": 0.8,
                   "scene_values": [{"scene": 1, "value": 0.8}, {"scene": 2, "value": 0.45}]}]
```

Assignments and scene values edited live are saved with the project and take effect for scene recall the next time it is loaded; knob moves are always live.

Beat repeat captures continuously, arms when `active` becomes 1, and starts only at the next slice boundary once a full slice has been captured, so it never plays stale or uninitialised audio. A reset (stop, panic, project switch) clears every buffer. Its grid starts at the effect's last reset; host/transport alignment is a documented follow-up.

## CLAP and VST3 plugins

`clap-plugin/` builds SHELLOOP's synthesizer and step sequencer as a CLAP instrument. Eight appended parameters (ids 15–22) expose LFO 1 (rate, wave) and its depth to cutoff, pitch, pulse width and amplitude, the mod wheel (CC 1) to cutoff, and a brightness macro; the original ids 0–14 are unchanged and older saved states load with the new parameters at their neutral defaults. Release downloads include `shelloop.clap`; copy it to `~/.clap/` on Linux or `C:\Program Files\Common Files\CLAP\` on Windows and rescan plugins in your DAW. See `clap-plugin/README.md` for its parameters and build instructions.

On macOS, copy `shelloop.clap` to `~/Library/Audio/Plug-Ins/CLAP/` and rescan; the release bundles are ad-hoc signed, so remove the quarantine attribute with `xattr -dr com.apple.quarantine` first. The same instrument is also released as a **VST3** (`SHELLOOP.vst3`, Windows, Linux and macOS): copy it to `C:\Program Files\Common Files\VST3\` on Windows, `~/.vst3/` on Linux or `~/Library/Audio/Plug-Ins/VST3/` on macOS. See `vst3/README.md`.

## Release pipeline

Pushing a `v*` tag (or running the Release workflow manually with a tag) tests the workspace on Windows, Linux and macOS (Apple silicon and Intel), builds the standalone application, the CLAP plugin and the VST3 plugin, verifies the packaged archives, and publishes a GitHub release with SHA-256 checksum files. Pre-release tags (containing `-`) are marked as pre-releases.

## Status

Automated CI validates deterministic logic, runtime feature builds and optimized binaries on Windows and Linux. Physical playback, MIDI hardware, latency and sound-quality validation cannot be claimed from CI; it is tracked in `docs/HARDWARE-ACCEPTANCE.md`.

### Independent synth patches

Schema-v2 projects can embed a `synth_patch` on each synth track. Omit the field
(or use `null`) to keep the original saw sound. Patches store oscillator, tuning,
pulse width, amplitude ADSR, filter mode/cutoff/resonance/key tracking, filter
ADSR/amount and output gain. Time values are seconds; filter envelope amount is
in octaves. Oscillators are `sine`, `triangle`, `saw` and `pulse`; filter modes are
`bypass`, `low_pass`, `high_pass` and `band_pass`.

Try the three independent bass/pulse/triangle patches:

```sh
cargo run --release --features realtime-audio,midi,terminal-ui -- --project projects/example-synth-patches.json
```

Patch fields are complete objects: missing, misspelled or unknown patch fields
are rejected. Invalid ranges are rejected before saving/loading. Startup also
checks cutoff against the selected output sample rate: a 20 kHz cutoff requires
a rate above 44.44 kHz. Patch parsing and voice construction happen before the
audio callback.

### Edit synth parameters during playback

Start with `--project`, press `:`, and enter a command. Use `track 2` to select a
track, then `synth <parameter> <value>` to change its sound:

```text
track 1
synth filter_mode low_pass
synth filter_cutoff 900
synth filter_resonance 0.6
synth amp_release 0.4
synth oscillator pulse
synth pulse_width 0.3
synth octave -1
```

Parameter names are `oscillator`, `octave`, `semitone`, `fine_cents`,
`pulse_width`, `amp_attack`, `amp_decay`, `amp_sustain`, `amp_release`,
`filter_mode`, `filter_cutoff`, `filter_resonance`, `filter_keytrack`,
`filter_attack`, `filter_decay`, `filter_sustain`, `filter_release`,
`filter_env_amount` and `output_gain`. Oscillator and filter mode use the names
listed above; other values are numeric. Octave and semitone require integers.
Cutoff is Hz, envelope times are seconds, and fine tuning is cents.

Tuning, pulse width, cutoff, resonance, key tracking, filter envelope amount and
output gain ramp over 5 ms. Oscillator/filter mode changes are immediate. Held
notes retain their oscillator phase and envelope state. Timed ADSR stages already
in progress finish their existing ramp; new timings apply to subsequent stages,
and sustain-level changes apply immediately. New notes use the current patch.

Live commands affect session memory. Store reusable patches in the project JSON.
Invalid values and a full/disconnected patch queue leave the control patch intact.
The queue holds at most 16 prepared patches and the renderer applies at most two
per sample. Patch application rejects missing tracks and mismatched sample rates.

### WAV sample tracks

Projects can mix synth tracks with sample tracks that play WAV files from the
same patterns. Try the included drum kit over a synth bass:

```sh
shelloop --project projects/example-samples.json --no-midi --waveform
```

A sample track uses `"kind": "sample"` and a `sample` object. Only `path` and
`mode` are required; the path is relative to the project file's folder:

```json
{
  "id": 2, "name": "Kick", "kind": "sample",
  "gain": 0.9, "pan": 0.0, "muted": false, "soloed": false,
  "pattern": { "name": "Four On Floor", "seed": 11, "swing": 0.0, "channel": 9, "steps": [ ... ] },
  "sample": { "path": "samples/kick.wav", "mode": "one_shot" }
}
```

| Field | Default | Meaning |
|---|---|---|
| `path` | required | WAV file, relative to the project folder unless absolute |
| `mode` | required | `one_shot` (plays to the end, ignores note-off), `gate` (stops on note-off), `loop` (loops while held) |
| `start`, `end` | `0.0`, `1.0` | Play region as a fraction of the file length |
| `loop_start`, `loop_end` | `0.0`, `1.0` | Loop region for `loop` mode; must sit inside `start`..`end` |
| `gain` | `1.0` | 0.0-2.0, multiplied by step velocity |
| `pan` | `0.0` | -1.0 (left) to 1.0 (right) balance, on top of the track pan |
| `pitch_semitones`, `fine_cents` | `0` | Transpose, -48..48 semitones and -100..100 cents |
| `root_note` | none | If set, pattern notes play chromatically relative to this MIDI note; if not, every note plays at the sample's own pitch (what drums want) |
| `reverse` | `false` | Play backwards |
| `attack_secs`, `release_secs` | `0.0`, `0.01` | Fade-in, and fade-out after note-off in gate/loop mode (0-1 s) |
| `voices` | `16` | Simultaneous hits, 1-64. When full, the oldest released voice is reused first, then the oldest voice |

Supported files: mono or stereo WAV, 8/16/24/32-bit integer PCM or 32-bit
float, 1-384 kHz. Mono is played on both channels. Files are decoded once,
before audio starts, and resampled to the device rate with linear
interpolation. Unknown fields are rejected, so typos are caught.

If any sample is missing, unreadable or unsupported, Shelloop lists every
problem file and exits before opening the audio device. Decoded audio is
limited to 512 MiB per project; the budget is checked against the WAV header
before decoding, so an oversized file is refused without filling memory.
`synth ...` live edit commands apply to synth tracks only.

## Native macOS releases

Download the `macos-arm64` archive for Apple Silicon or `macos-x86_64` for Intel.
The CLAP download contains a `shelloop.clap` bundle; copy the whole bundle to
`~/Library/Audio/Plug-Ins/CLAP/`. Copy the whole `SHELLOOP.vst3` bundle to
`~/Library/Audio/Plug-Ins/VST3/`. Rescan plugins in your host.

macOS bundles are ad-hoc signed, not notarized. Gatekeeper may require explicit
approval in System Settings. The optional PC-speaker probe is unsupported on
macOS; CoreAudio output and CoreMIDI use the normal audio/MIDI backends.

See [release procedure](docs/RELEASING.md) and [open acceptance items](docs/OPEN-ITEMS.md).

### Named synth presets

Use `preset save WarmPad`, `preset list`, `preset load WarmPad` and
`preset delete WarmPad` in the project command prompt/TUI. `preset directory`
shows the `presets/` directory beside the current project. Presets capture the
selected synth's current patch and modulation routes; `save` also persists them
in the project. Names accept letters, digits, underscores and hyphens (64 max).
Saving refuses to overwrite an existing name; invalid files and full audio
queues leave the current patch unchanged. File I/O stays on the control thread.

## Wiki

Wiki source pages are in [docs/wiki/](docs/wiki/Home.md): developer guide, architecture summary and codebase map. The specs in `docs/specs/` and `AGENTS.md` are the authority.
