# Beta hardware acceptance

Status: NOT RUN. Complete one copy of the results table on Windows and one on Linux. Automated archive checks do not establish audio quality or hardware reliability.

## Obtain the candidate

Record the exact candidate commit and the build or Actions run used. A passing
CI run does not complete the hardware and DAW checks below.

### Untagged pull request or branch

Check out the candidate commit on the matching native OS and confirm it with
`git rev-parse HEAD`. Install the prerequisites in the [build instructions](../README.md#build),
including the [Windows toolchain setup](../README.md#option-b-build-the-current-version-from-source)
when applicable. Use the [release procedure](RELEASING.md) for verification gates.
Build the standalone runtime from the repository root:

```sh
cargo build --locked --release --features realtime-audio,midi,terminal-ui
```

Keep the checkout's `patterns` and `projects` directories available. Run the
tests below from the repository root, replacing `shelloop` with
`.\target\release\shelloop.exe` in Windows PowerShell or
`./target/release/shelloop` on Linux/macOS. For plugin acceptance, use the
[CLAP build and installation instructions](../clap-plugin/README.md#build) and
[VST3 build instructions](../vst3/README.md#build-from-source) at that same commit.

The PR's [CI workflow](../.github/workflows/ci.yml) builds standalone and CLAP
on native runners, but does not upload those binaries. Its VST3 jobs upload
these artifacts after building and checking the module's loader and factory:

| Native runner | VST3 artifact |
|---|---|
| Linux (`ubuntu-latest`) | `vst3-ubuntu-latest` |
| Windows (`windows-latest`) | `vst3-windows-latest` |
| macOS Apple silicon (`macos-15`) | `vst3-macos-15` |
| macOS Intel (`macos-15-intel`) | `vst3-macos-15-intel` |

For a VST3 host test, download the matching artifact from the candidate CI run
and extract `SHELLOOP.vst3`. It is a single file on Windows and a bundle
directory on Linux/macOS. Preserve the whole bundle and record the run URL.
The factory smoke check does not instantiate a DAW session, run a VST3
validator, or establish audio/MIDI behavior.

### Published tagged candidate

The [Release workflow](../.github/workflows/release.yml) runs for a version tag
or a manual dispatch naming an existing tag; it does not run for every PR.
When the reviewed candidate has a published prerelease, download its native
standalone archive and accompanying `.sha256` file from the repository's
Releases page. Follow [RELEASING.md](RELEASING.md) for package provenance and
verification. Compare the archive hash before extracting: on Windows, use
`Get-FileHash -Algorithm SHA256` with the actual archive filename; on Linux,
run `sha256sum -c` with its accompanying checksum filename.

Run the tests from the extracted package directory, keeping `patterns` and
`projects` beside the executable. Use `.\shelloop.exe` in Windows PowerShell
or `./shelloop` on Linux/macOS. If downloading a Release Actions artifact,
first extract its outer artifact wrapper to obtain the inner archives and
their checksum files.

## Test procedure

1. Run `shelloop --help` and `shelloop --list-devices`. Record output and confirm your audio output and MIDI input are listed.
2. Run `shelloop --no-midi`. Play Z-M and Q-U chords; release all keys, change octaves using brackets, press !, then Esc. Confirm the terminal behaves normally afterward. Record whether the timed keyboard fallback was reported.
3. Run `shelloop --no-midi --pattern patterns/example-bassline.json --bpm 138`. Space starts/stops playback; Backspace restarts. Hold keyboard notes while pausing/restarting the pattern. Confirm the held live notes continue.
4. Run with `--audio-device "EXACT OUTPUT NAME" --midi-name "EXACT INPUT NAME" --pattern patterns/example-bassline.json`. Test MIDI chords, sustain pedal, note releases, and concurrent sequencer playback for at least 10 minutes. Record audible clicks/dropouts and perceived latency; do not report measured latency or xrun counts without measurement tools.
5. Unplug the selected MIDI device while notes are held, then reconnect. Confirm notes stop and input returns. Test the keyboard afterward. Record reconnect duration and terminal messages.
6. Quit and run with `--audio-device "shelloop-nonexistent-device"`. Confirm a readable error and nonzero exit (`$LASTEXITCODE` in PowerShell; `echo $?` on Linux). Repeat with an invalid pattern path. Confirm terminal state remains usable.
7. Run `shelloop --no-midi --record shelloop-hardware-test.wav`, play keyboard notes for at least 30 seconds, then quit normally. Confirm the file exists, opens as a 32-bit float mono WAV at the active device sample rate, contains the audible performance, and the shutdown summary reports zero dropped/rejected blocks under normal load. Repeat once with the example pattern playing.
8. On a suitable test host, disable or disconnect the active output and observe whether the runtime reports an error and exits cleanly. Also test startup without an available output. Mark unavailable scenarios NOT RUN.

## Results template

| Field | Observation |
|---|---|
| Candidate commit and Actions run URL | |
| Archive SHA-256 | |
| OS/version and terminal | |
| Audio interface, driver, sample rate | |
| MIDI controller and connection | |
| Device listing/default/named output | NOT RUN |
| Keyboard release, octave, panic, quit | NOT RUN |
| Sequencer timing, pause, restart | NOT RUN |
| Concurrent keyboard/MIDI and pattern | NOT RUN |
| Sustain and MIDI unplug/reconnect | NOT RUN |
| Ten-minute playback, latency/dropouts | NOT RUN |
| Live WAV recording and clean finalization | NOT RUN |
| Missing pattern/invalid device errors | NOT RUN |
| Audio disconnect/no-output behavior | NOT RUN |
| Terminal restored after errors | NOT RUN |
| `example-sound-design.json`: LFO/macro/mod-wheel movement is audible and click-free (mod wheel on a controller) | NOT RUN |
| `example-sliced-break.json`: slices, filter, drive and transient shaper sound correct on the interface | NOT RUN |
| Filter, chorus/flanger and beat repeat at slow (60) and fast (180) BPM; beat repeat engages on the grid | NOT RUN |
| CLAP/VST3 in two DAWs: modulation parameters automate, state reloads, CC 1 moves the cutoff | NOT RUN |

Use PASS, FAIL or NOT RUN with concrete observations. Attach errors and reproduction steps for failures. Any unexecuted gate remains open. If a fix changes runtime code, repeat affected checks against its candidate archive before tagging.
