# SHELLOOP VST3 plugin

`SHELLOOP.vst3` is the SHELLOOP polyphonic synthesizer and host-synced step
sequencer as a VST3 instrument (vendor Circuit Drift Labs). It is the
[CLAP plugin](../clap-plugin/README.md) wrapped with
[clap-wrapper](https://github.com/free-audio/clap-wrapper); the CLAP code is
linked inside, so the `.vst3` is a single self-contained file/bundle. The
parameters, note input, sequencer and saved state are the same as the CLAP
version.

## Install

**Linux:** copy the `SHELLOOP.vst3` folder into your VST3 folder and rescan:

```sh
mkdir -p ~/.vst3
cp -r SHELLOOP.vst3 ~/.vst3/
```

**Windows:** copy `SHELLOOP.vst3` to `C:\Program Files\Common Files\VST3\` (or
`%LOCALAPPDATA%\Programs\Common\VST3\`) and rescan plugins in your DAW.

**macOS:** copy the whole `SHELLOOP.vst3` bundle to
`~/Library/Audio/Plug-Ins/VST3/`. Choose the native arm64 or x86_64 download.

## Build from source

Needs Rust, Python 3, CMake 3.21+ with CTest, Git and a C++ toolchain, plus
network access (CMake downloads clap-wrapper, the CLAP headers and the VST3 SDK):

```sh
python scripts/build_vst3.py vst3-out
```

The result is `vst3-out/SHELLOOP.vst3`: a single file on Windows and a bundle
directory on Linux/macOS. Preserve the whole bundle when copying it.

The [build script](../scripts/build_vst3.py) builds the Rust static library,
configures [CMake](CMakeLists.txt) with `BUILD_TESTING=ON`, and builds both the
plugin and its native SDK host test executable. Before copying any output,
it runs the equivalent of:

```sh
ctest --test-dir vst3/build --build-config Release --output-on-failure --no-tests=error
```

A failing test or missing test registration stops the build script. After
CTest passes, it loads the module and checks its factory using
[`scripts/verify_vst3.py`](../scripts/verify_vst3.py), and copies the verified
file/bundle to the output directory. The native Linux, Windows and macOS
(Apple silicon and Intel) jobs in both [CI](../.github/workflows/ci.yml) and
the [release workflow](../.github/workflows/release.yml) use this same script,
so the native host test is required before their VST3 artifacts are packaged.

## Native automation regression gate

[`tests/automation_host.cpp`](tests/automation_host.cpp) loads the actual
`SHELLOOP.vst3` through the pinned SDK's hosting interfaces. It creates the
component and controller, activates audio processing, submits parameter and
note events, and checks the resulting audio. It does not call the wrapper's
private implementation directly. CTest registers it as `vst3_automation`.

| Behavior | Regression coverage |
|---|---|
| Explicit automation points | Accepted ordinary-parameter and mapped MIDI queues are checked for exactly one read of each explicit point. Attack, release and CC64 timelines must match the same audio timeline split into separate blocks. |
| Events at the same sample | Attack changes precede note-on; release and CC64 changes precede note-off. |
| MIDI endpoints | Maximum CC64 at normalized `1.0` holds the note like a known-good pedal value and releases it on pedal-up. |
| Ordinary stepped parameters | All 24 public positions across Oscillator, Octave, Filter mode, Sequencer and LFO 1 wave are checked, including endpoints, defaults and text round trips. Octave at normalized `0.5` must match the unautomated zero-octave audio reference. |
| Event capacity | Exactly 65,536 translated events are accepted. A 65,537-event block must return failure, clear both outputs, leave plugin state and processing position untouched, and allow the next valid block to recover. |
| Malformed queues | Negative queue/point counts and a null parameter queue must be rejected with silence and unchanged processing state; a later valid block must recover. The null-queue regression covers the former native crash. |
| Dense note input | A callback containing 64 note-ons and their note-offs must render and finish without hanging voices. |

On Linux, the harness also intercepts C++ `new` and `delete` in every tested
process callback, with a deliberate-allocation control that checks the probe
itself. This measures the C++ wrapper path. The Rust CLAP callback has its own
allocation/deallocation tests in [`clap-plugin/tests/host.rs`](../clap-plugin/tests/host.rs).
The C++ interception is Linux-only; Windows and macOS run the functional
checks without claiming that heap coverage. Callback allocation checks and
full lifecycle ownership checks have different scopes: SDK storage can
outlive an individual plugin instance and must be assessed at its matching
module/process teardown.

Linux CTest also registers `vst3_lifecycle` and two lifecycle-probe controls.
The lifecycle test creates and destroys four measured instances, tracking
C++ allocation identities until SDK/module destruction. Its final check runs
at process exit and requires zero retained tracked allocations; it applies
no cache allowance. The controls prove that an allocation released late
passes and a deliberately retained allocation produces the exact expected
failure status and diagnostic. Setup failures cannot satisfy that negative
control.

Local Linux automation regressions and separate Steinberg SDK validator runs
have passed for the patched module. See the
[candidate verification ledger](../docs/OPEN-ITEMS.md) for exact revisions,
results and remaining native-platform gates. The CTest host, factory smoke
check and SDK validator provide different evidence; none completes the real
DAW scan, automation/listening or device checks in
[hardware acceptance](../docs/HARDWARE-ACCEPTANCE.md).

## Adapter contract and compatibility

The build uses clap-wrapper v0.9.1 at
`eb8b1901defd9588fa4a5e66edb0d4c302760ff2`, with the repository's
[VST3 adapter patch](patches/README.md).
[`patches/apply.cmake`](patches/apply.cmake) verifies that exact upstream
revision and applies the patch idempotently. An unexpected revision or
partially patched source tree stops configuration instead of silently
building different adapter behavior.

The adapter forwards every explicit ordinary-parameter and mapped MIDI queue
point. Parameters and mapped controllers precede notes at the same sample;
ordering within an individual queue or note list is preserved. No
interpolation is added between explicit points. Finite mapped MIDI values
are clamped before integer encoding, so the normalized maximum cannot wrap
to zero; non-finite mapped MIDI points are ignored.

Storage for 65,536 translated events is reserved outside the audio callback.
The complete block is checked before processing or note bookkeeping. An
oversized or structurally invalid collection returns `kResultFalse`, writes
silence, and preserves the plugin's parameters, notes and processing
position. The next valid block clears the rejection's output silence flags.
Unsupported note expressions are disabled for SHELLOOP, including the unused
active-note history that previously grew with repeated notes.

Ordinary stepped parameters now declare `stepCount = max - min`, the number
of intervals between their public values. Octave therefore has eight
intervals from -4 to +4, and normalized `0.5` selects zero rather than +1.
**Previously saved VST3 normalized automation may sound different if it
relied on the old, incorrect mapping.** Check those automation lanes when
reopening existing DAW projects. Plugin and parameter IDs, plain-value
ranges, saved plain-value plugin state, and the Rust CLAP implementation are
unchanged by this adapter patch; it does not migrate persisted data.
