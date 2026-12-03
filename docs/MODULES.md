# Module index

Purpose, entry points and invariants of the modules added for the sound-design expansion (specs 13–15) and subsequent runtime repairs. Older modules keep their header comments in `src/`. Core algorithms remain separate from the UI and platform adapters; plugin and build boundaries are documented below.

| Module | Responsibility | Public entry points | Depends on |
|---|---|---|---|
| `src/modulation/model.rs` | Serialisable, validated modulation data: LFOs, macros, ≤8 routes. A default config serialises to nothing. | `ModulationConfig`, `ModRoute`, `LfoConfig`, `ModSource`, `ModDest`, `SyncDivision` | `serde` |
| `src/modulation/compile.rs` | Control-thread compile into a `Copy` struct with coefficients precomputed. | `CompiledModulation::compile` | `model` |
| `src/modulation/runtime.rs` | Per-voice LFO phase, control-rate evaluation (every 16 samples), interpolated offsets. No allocation. | `ModRuntime`, `ModInputs`, `ModOffsets`, `lfo_value` | `compile` |
| `src/modulation/command.rs` | `mod ...` text commands, atomic apply, inspector range text. | `parse_mod_command`, `apply_mod_command`, `route_range_text` | `model` |
| `src/sample_shaping/slices.rs` | Slice model, validation, equal division, offline transient detection, fixed-size `SliceTable` for the audio thread. | `SliceSettings`, `SliceTable`, `equal_slices`, `detect_slices` | `sample::StereoFrame` |
| `src/sample_shaping/shaping.rs` | Shaping settings, compiled form and per-voice DSP (transient shaper → drive → filter). | `SampleShaping`, `CompiledShaping`, `VoiceShaping` | `filter`, `mixer`, `envelope` |
| `src/sample_shaping/command.rs` | `sample ...` / `slice ...` commands, atomic apply. | `parse_sample_command`, `apply_sample_command` | `shaping`, `slices` |
| `src/fx_creative.rs` | Filter, chorus/flanger and beat-repeat DSP states owned by `effects::Effect`. | crate-internal (`FilterFx`, `ChorusFx`, `BeatRepeatFx`) | `filter`, `mixer` |
| `src/effect_macros.rs` | Two macros per effect chain, validation and per-scene recall compilation. | `EffectMacro`, `validate_effect_macros`, `compile_scene_recalls` | `effects`, `scenes` |
| `src/music/scale.rs` | Scale kinds, pitch-class and note-name parsing, nearest-in-scale snapping. | `Scale`, `ScaleKind`, `parse_note`, `parse_pitch_class` | none |
| `src/music/chord.rs` | Chord qualities and voicings with inversions, MIDI range checked. | `chord_notes`, `ChordQuality` | `scale` (names only) |
| `src/music/arp.rs` | Arpeggio cycles (up, down, updown, random); `note_at` is a pure function of the index. | `Arpeggio`, `ArpMode` | `chord` |
| `src/music/euclid.rs` | Maximally even (Euclidean) rhythms with rotation. | `euclidean`, `MAX_EUCLID_STEPS` | none |
| `src/music/humanize.rs` | `Humanize` model (timing and velocity jitter) and keyed randomness (SplitMix64). | `Humanize`, `keyed_unit`, `splitmix64` | none |
| `src/music/ratio.rs` | Step ratio conditions `P:Q`. | `StepRatio`, `ratio_fires`, `parse_ratio` | none |
| `src/music/tap.rs` | Tap tempo from recent intervals, 20..400 BPM. | `TapTempo` | none |
| `src/music/edit.rs` | Pure pattern transforms (quantize, transpose, Euclid, chord, arp). Each returns a validated pattern for the editor to commit. | `quantize_notes`, `transpose_pattern`, `apply_euclid`, `apply_chord`, `apply_arp` | `scale`, `chord`, `arp`, `euclidean`, `pattern` |
| `src/music/command.rs` | Text syntax for the musical commands; parse only. | `parse_music_command`, `MusicCommand` | the modules above |
| `src/metronome.rs` | Click synthesis and count-in clock, sample accurate, allocation free. | `Metronome`, `CountIn` | none |
| `src/autosave.rs` | Autosave policy (interval, dirty check) and the sidecar path. Writing happens in the controller. | `AutosavePolicy`, `autosave_path` | none |
| `src/runtime/live/sample_memory.rs` | Control-thread accounting of resident decoded buffers across playback, queued messages, and deferred garbage. Shared allocations count once; dead weak references are reclaimed before crediting bytes. | private `ResidentSampleBudget` | `sample`, `Arc`/`Weak` |

## Integration seams

* `synth.rs` — `SynthPatch.modulation` (optional field), `SynthVoice` applies offsets only when a route is active, so unmodulated rendering is bit-identical to the legacy path (`tests/modulation.rs`).
* `engine.rs` — `RealtimeSynth` keeps the shared free-running LFO phase, tempo, mod wheel (`EngineCommand::ModWheel`, MIDI CC 1) and the averaged Pan/EffectWet offsets that `multitrack.rs` applies to the track strip.
* `sample.rs` — `SampleSettings.{sample_shaping,slices}` are optional; `SampleVoice` copies its region at note-on and owns its DSP state; `RealtimeSampler::{set_shaping,set_slices}` are the live-edit entry points (one `AudioMessage::SampleConfig`).
* `effects.rs` — three new `EffectKind`s; v1 saturation/delay/reverb are untouched.
* `controller.rs` — `mod`, `sample`/`slice` and `fxmacro` commands; all validate first, send one bounded message, then commit the control snapshot.
* `controller.rs` — musical commands (`scale`, `chord`, `arp`, `euclid`, `humanize`, `ratio`, `tap`, `metronome`, `countin`, `autosave`, `pattern copy|paste|clear|transpose`) enter through `music_command`. Pattern transforms from `music::edit` are committed with `ProjectPatternEditors` (so undo, redo and quantised revisions apply) and queued through `queue_selected`. `tick` runs autosave.
* `pattern.rs` — `Pattern` gained three optional fields: `chords` (extra notes per step), `ratios` (per-step `P:Q` conditions) and `humanize`. All are omitted from JSON when unused. `PatternScheduler` gained a tempo origin (`retimed`, `step_position`, `beat_index_at`); the default origin is zero, so the original grid is unchanged. Chords and humanize are computed per step from global indices, never from the block, so output does not depend on block size.
* `editor.rs` — `remap_step_metadata` carries chords and ratios with their steps on rotate and length changes; `set_step`, `toggle_step` and `clear_pattern` drop chords and ratios on steps left empty.
* `sequencer.rs` — `retime` re-anchors the grid. It rebuilds only the lookahead cache and keeps pending note-offs, so no sounding note is stranded.
* `multitrack.rs` — `retime`, `set_metronome`, `start_count_in`. The engine mixes the click into the master before `protect_master`, only when non-zero. `frames_per_bar` is not changed by retime, so scene and chain bar timing is preserved.
* `clap-plugin/` — parameters 15–22 appended; ids 0–14 frozen by `original_parameter_ids_are_frozen`.
* `engine.rs` / `voice.rs` — additive generation-checked note handles (`start_note`, `release_voice`, `choke_voice`, `voice_is_alive`, `note_off_id`) support independent note sources and selective immediate stops. Existing key-based `EngineCommand` handling remains compatible.
* `clap-plugin/processor.rs` — a fixed table associates each host note's complete CLAP address with its voice generation through held, sustained, and release-tail states. Private FFI decoding retains addresses without changing public `HostEvent` variants. `HostSequencer` keeps voice IDs in its existing pending-off slots; public sequencer callbacks keep their existing commands.
* `runtime.rs` — finalized captures are resolved before preparation, checked against resident sample capacity, and recorded in the memory inventory only after controller queue admission. Rejected registration keeps the WAV as an asset-only result. The inventory never holds audio strongly; the finalizer's incoming decoded buffer remains a separately bounded transient.
* `controller.rs` / `editor_command.rs` — new capture tracks stage their primary and alternate pattern editors before audio handoff. An accepted handoff commits only those new records, preserving existing selection and undo histories.

## Native VST3 boundary

The VST3 adapter embeds the Rust CLAP static library. Its corrections and host
tests stay at that boundary; they do not move DSP or state handling into C++.
See the [VST3 build and compatibility guide](../vst3/README.md) for usage.

| Module | Responsibility | Entry points / contract | Depends on |
|---|---|---|---|
| `vst3/CMakeLists.txt`, `vst3/patches/apply.cmake`, `vst3/patches/clap-wrapper-v0.9.1-event-queues.patch` | Build the native module with the reviewed, bounded event adapter. Verify the exact upstream revision and apply the patch idempotently; unexpected or partial sources fail configuration. | `shelloop_vst3`; `ClapAsVst3::process` calls `ProcessAdapter::acceptsProcessData` before translation and processing. | Rust CLAP static library; clap-wrapper v0.9.1 (`eb8b1901defd9588fa4a5e66edb0d4c302760ff2`); its CLAP headers and VST3 SDK |
| `vst3/tests/automation_host.cpp`, `vst3/tests/CMakeLists.txt`, `vst3/tests/verify_lifecycle_control.cmake` | Exercise the actual loadable module through SDK host interfaces, independently of wrapper internals. Compare automation audio against split-block references and check bounds, malformed input, recovery and allocation ownership. | `shelloop_vst3_automation_host <module> [case-name]`; CTest `vst3_automation`, plus Linux `vst3_lifecycle` and strict late-release/retention controls | The same pinned SDK and the built `SHELLOOP.vst3` |
| `scripts/build_vst3.py`, `scripts/verify_vst3.py` | Build the Rust library and native module, require the native host tests, check the loader/factory, and only then copy the artifact. CI and release jobs share this path. | `python scripts/build_vst3.py <output-directory>` enables `BUILD_TESTING=ON`; CTest uses `--build-config Release --output-on-failure --no-tests=error`. | Cargo, CMake/CTest, native C++ toolchain, Python standard library |

The adapter forwards every explicit parameter and mapped MIDI point without
adding interpolation. At a shared sample, parameter/controller changes
precede notes; order within each queue or note list is preserved. Finite
mapped MIDI endpoints are clamped before integer conversion, and non-finite
mapped MIDI points are ignored. SHELLOOP disables unsupported note-expression
translation and its unused active-note history.

`ProcessAdapter` owns and releases its silent audio buffers and CLAP
audio-port arrays. Ordinary and synthetic MIDI parameter factories transfer
the initial SDK reference to `ParameterContainer` without retaining an
additional unowned reference. Instance cleanup and SDK/module teardown are
separate lifetime boundaries.

The native host covers attack/release/CC64 audio timelines, same-sample
ordering, maximum CC64, all 24 values of the five public stepped parameters,
Octave's normalized midpoint, the event-capacity boundary, malformed queues,
and 64-note callbacks. Native-platform execution and independent SDK
validator results belong in [OPEN-ITEMS.md](OPEN-ITEMS.md); a harness pass does
not complete the [DAW or hardware acceptance](HARDWARE-ACCEPTANCE.md) gates.

## Real-time invariants

* No allocation, lock, I/O or logging in Rust DSP/event `process`/`next_sample`/`handle` callbacks; `tests/realtime_allocations.rs` enforces the Rust allocation invariant with a counting global allocator.
* Every fixed capacity has a documented limit: 8 routes, 2 LFOs, 2 macros, 128 slices, 64 sample voices, 2 effect macros per chain, beat-repeat buffers sized for one beat at 20 BPM.
* Slice tables, shaping and modulation are `Copy` so nothing needs freeing on the audio thread.
* Chords, ratios and humanize live in fixed arrays inside `CompiledPattern` (`MAX_CHORD_EXTRA_NOTES` per step). Metronome and count-in keep scalar state only. `tests/realtime_allocations.rs` covers a count-in followed by playback with the metronome on.
* A tempo change never re-emits an event before the change point and never drops one after it (`tests/musical_scheduler.rs`).
* CLAP host-note metadata has 16 slots and sequencer pending-off metadata has 64 slots. Stolen generations cannot release a replacement voice. The FFI host tests measure allocations and deallocations during every process callback.
* The VST3 adapter reserves 65,536 translated-event slots outside the audio callback and bounds queue/list counts. Preflight rejects an oversized or structurally invalid block before translation, note bookkeeping or CLAP processing; rejection returns `kResultFalse`, clears outputs and leaves parameters, notes and processing position unchanged. Accepted input is never silently truncated, and a later valid block clears stale output silence flags.
* Linux native VST3 tests intercept C++ `new`/`delete` during every tested process callback and verify the probe with a deliberate allocation. Rust allocation coverage remains separate. The Windows/macOS functional harness does not claim C++ heap interception. Lifecycle ownership must be checked through the corresponding instance, SDK and module teardown; legitimate SDK storage can outlive a single instance.
* Sample budget accounting, weak-reference reclamation, path resolution, and capture finalization run outside the audio callback. Shutdown releases the audio stream before waiting for services; stalled capture cleanup has a bounded control-side wait.

## Migration notes

* Existing projects, patches, presets and CLAP states load unchanged; new JSON blocks are optional and omitted when default.
* The VST3 adapter patch preserves plugin/parameter IDs, public plain-value ranges, the saved plugin-state format and the Rust CLAP implementation. It corrects ordinary stepped metadata to `stepCount = max - min`: Octave -4..+4 has eight intervals, so normalized `0.5` now selects zero. Existing VST3 normalized automation may sound different where it depended on the former incorrect mapping. Saved plain-value state and CLAP automation retain their existing interpretation; no persisted data is migrated.
* Musical additions are additive: `Pattern` JSON gains optional `chords`, `ratios` and `humanize` keys, omitted when unused; `AudioMessage` gained `Tempo`, `Metronome` and `CountIn`; `HELP_TEXT` lists the new commands. Scale and tap state and the clipboard are session-only and are not saved.
* The master bus already applies `protect_master` (tanh soft clip); no separate limiter was added.
* `EngineCommand` gained `ModWheel`; `SynthParamId` and `SampleParamId` gained variants (existing names unchanged); `MultiTrackProject` gained the optional `effect_macros` field.
