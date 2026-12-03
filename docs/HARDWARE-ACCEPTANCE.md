# Beta hardware acceptance

Hardware/DAW acceptance status: NOT RUN. Complete one copy of the results table on Windows and one on Linux. Record macOS plugin acceptance separately when that platform is tested. Automated archive checks, native plugin regressions and SDK validation do not establish device reliability or complete the listening and DAW checks below.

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
these artifacts after the shared [build helper](../scripts/build_vst3.py)
builds with `BUILD_TESTING=ON`, runs the native SDK host regressions through
CTest, and checks the module's loader and factory:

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
validator, or establish audio/MIDI behavior. The separate native CTest host
does process audio and MIDI/parameter queues through the actual module, as
documented in the [VST3 regression guide](../vst3/README.md#native-automation-regression-gate).
Neither check completes the DAW and hardware acceptance below.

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

## Automated evidence and remaining acceptance

Record automated results against the exact candidate and matching native OS.
The build helper runs
`ctest --test-dir <build> --build-config Release --output-on-failure --no-tests=error`
before copying the VST3 artifact. Both CI and release jobs use that helper;
a failing test or an empty test registration stops the build. A Linux pass
does not establish a Windows or macOS pass. The C++ callback heap probe is
Linux-only; the other native platforms run the functional tests.

| Check | What to record | Acceptance boundary |
|---|---|---|
| Native SDK host regressions | Candidate SHA, native OS/architecture, CTest log and result. | Exercises explicit automation points, event ordering, stepped values, bounded queues, malformed input and audio recovery in the actual module. It does not run a DAW scanner or use a physical interface. |
| Loader/factory smoke check | Build-helper log showing `scripts/verify_vst3.py` succeeded for the artifact. | Establishes loadability and factory metadata, without audio processing. |
| Steinberg SDK validator | SDK version, invocation, module path, complete log, warnings and skipped/unsupported branches. | Separate validation evidence; a passing total must be read together with warnings and unsupported cases, including 64-bit processing. It does not complete DAW automation or listening acceptance. |
| DAW and hardware checks | Named hosts/devices, versions, observations and reproduction steps in the results table. | Required for OI-09, the remaining DAW portion of OI-10, OI-11 and OI-14. These remain NOT RUN until actually performed. |

Local Linux native automation regressions and independent SDK validator runs
have passed for the patched module. Exact candidate evidence and remaining
platform checks are tracked in [OPEN-ITEMS.md](OPEN-ITEMS.md). Do not copy
those automated results into the physical-device or real-DAW result rows.

## Test procedure

1. Run `shelloop --help` and `shelloop --list-devices`. Record output and confirm your audio output and MIDI input are listed.
2. Run `shelloop --no-midi`. Play Z-M and Q-U chords; release all keys, change octaves using brackets, press !, then Esc. Confirm the terminal behaves normally afterward. Record whether the timed keyboard fallback was reported.
3. Run `shelloop --no-midi --pattern patterns/example-bassline.json --bpm 138`. Space starts/stops playback; Backspace restarts. Hold keyboard notes while pausing/restarting the pattern. Confirm the held live notes continue.
4. Run with `--audio-device "EXACT OUTPUT NAME" --midi-name "EXACT INPUT NAME" --pattern patterns/example-bassline.json`. Test MIDI chords, sustain pedal, note releases, and concurrent sequencer playback for at least 10 minutes. Record audible clicks/dropouts and perceived latency; do not report measured latency or xrun counts without measurement tools.
5. Unplug the selected MIDI device while notes are held, then reconnect. Confirm notes stop and input returns. Test the keyboard afterward. Record reconnect duration and terminal messages.
6. Quit and run with `--audio-device "shelloop-nonexistent-device"`. Confirm a readable error and nonzero exit (`$LASTEXITCODE` in PowerShell; `echo $?` on Linux). Repeat with an invalid pattern path. Confirm terminal state remains usable.
7. Run `shelloop --no-midi --record shelloop-hardware-test.wav`, play keyboard notes for at least 30 seconds, then quit normally. Confirm the file exists, opens as a 32-bit float mono WAV at the active device sample rate, contains the audible performance, and the shutdown summary reports zero dropped/rejected blocks under normal load. Repeat once with the example pattern playing.
8. On a suitable test host, disable or disconnect the active output and observe whether the runtime reports an error and exits cleanly. Also test startup without an available output. Mark unavailable scenarios NOT RUN.

## Plugin and DAW procedure

1. Record the candidate, plugin format, native architecture, DAW name/version and installed artifact. Scan and instantiate the plugin in two VST3 hosts and two CLAP hosts; the same DAWs may cover both formats if supported. Confirm the hosts loaded the candidate rather than a cached older installation.
2. Play notes and chords, use CC64 sustain, automate the exposed parameters and run the host-synced sequencer. Check attack/release changes around note events, pedal release, and transport stop/restart for stuck notes or audible timing errors. Listen to the plugin's modulation on the named interface. Complete the creative-effect listening rows with the standalone engine.
3. Save, close and reopen the DAW project. Confirm plain-value plugin state and automation are restored, and record any changed sound. The corrected VST3 stepped mapping uses eight intervals for Octave -4..+4, making normalized `0.5` select zero. Older VST3 automation that relied on the incorrect mapping may produce a different value after this correction; retain an original project copy when checking that compatibility case. See the [compatibility note](../vst3/README.md#adapter-contract-and-compatibility).
4. Record scan/load errors, host crashes, automation or state mismatches, clicks/dropouts and listening observations for each host. Leave any unavailable host, interface or scenario NOT RUN. These checks do not extend the plugin to sample-track parity or add time-stretch; OI-03 and OI-04 retain their documented exclusions.

## Results template

| Field | Observation |
|---|---|
| Candidate commit and Actions run URL | |
| Archive SHA-256 | |
| Native VST3 CTest and factory-check log/result | |
| Independent SDK validator version, invocation and log (including warnings/skips) | |
| OS/version and terminal | |
| Audio interface, driver, sample rate | |
| MIDI controller and connection | |
| VST3/CLAP host names, versions and native architectures | |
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
| VST3 scanning and instantiation in two named hosts | NOT RUN |
| CLAP scanning and instantiation in two named hosts | NOT RUN |
| DAW modulation automation, CC 1 cutoff movement, CC64 sustain and note/transport release | NOT RUN |
| DAW project/state reload, including VST3 stepped-automation compatibility | NOT RUN |

Use PASS, FAIL or NOT RUN with concrete observations. Attach errors and reproduction steps for failures. Any unexecuted gate remains open. If a fix changes runtime code, repeat affected checks against its candidate archive before tagging.
