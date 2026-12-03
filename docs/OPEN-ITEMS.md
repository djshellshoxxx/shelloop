# Open items and requirement status (2026-12-02)

Traceability register for work that is not complete. Each row names the requirement source, its status and the evidence needed to close it. "Automated" means it can be checked by `cargo test` on Linux; "External" needs real hardware, a real DAW or CI on another OS.

| ID | Source | Item | Status | Closure evidence |
|---|---|---|---|---|
| OI-01 | Spec 14 | Quantised commit of slice maps | Done 2026-10-21 (bar boundary, see spec 14) | `tests/sample_shaping.rs::slice_maps_commit_*`, restart test |
| OI-02 | Spec 14 | `slice detect` command | Done 2026-10-21 | `tests/sample_shaping.rs::slice_detect_*`, `controller_slice_detect_*` |
| OI-03 | Spec 14 | CLAP/VST3 sample-track parity | Open, out of scope as specified | Requires a shared sample engine in the plugin |
| OI-04 | Spec 14 | Tempo-relative pitch / time-stretch | Out of scope as specified | Not planned |
| OI-05 | Spec 15 | Beat-repeat grid aligned to transport | Done 2026-10-22 | Absolute-frame context reaches track, send and master racks; `beat_repeat_uses_transport_grid_when_inserted_after_playback_started` covers late insertion, pause and seek. Legacy process APIs remain compatible. |
| OI-06 | Spec 03 | Preset directory management, saving live control snapshots | Done 2026-10-22 | `PresetStore` versioned atomic files; controller preset/load/save snapshot and queue-rejection tests |
| OI-07 | Spec 04 | Sample load mode | Resolved: fail-before-activation | Spec permits refusal or unavailable tracks. Every asset error is reported together; active bank/session remains intact. No silent partial playback. Regression in `wav_sample_playback`. |
| OI-08 | Spec 13 | Full 8-route TUI editor and conservative CLAP subset | Done / supported scope | All eight routes edit through TUI `mod` commands and appear with destination ranges in the inspector; ninth route rejected. CLAP keeps the stable subset explicitly allowed by spec13. Controller end-to-end regression. |
| OI-09 | Spec 15 | Creative effects: DAW smoke and listening tests | External | Real DAW hosts, USB interface |
| OI-10 | Spec 13, 15 | VST3 validator runs, DAW automation | External | `scripts/verify_vst3.py` on real hosts |
| OI-11 | HARDWARE-ACCEPTANCE.md | Audio device, MIDI, latency, dropout, unplug tests | External, NOT RUN | Physical hardware |
| OI-12 | Spec 16 | Euclidean rhythm command | Done 2026-10-21 | `tests/euclid.rs` |
| OI-13 | Spec 17 | Bitcrusher effect | Done 2026-10-21 | `tests/bitcrusher.rs` |
| OI-14 | Audit 2026-10-12 | Confirm DLL/plugin scanning in two VST3 and two CLAP hosts | External | Host runs |
| OI-16 | PR #11 | Musical commands: scale/chord/arp/humanize/ratio, pattern clipboard/transpose, tap tempo, metronome, count-in, autosave | Done 2026-11-04 (integrated onto the phase-preserving clock) | `tests/musical_commands.rs`, `tests/musical_format.rs`, `tests/musical_scheduler.rs`, `realtime_allocations` |
| OI-17 | Integration 2026-11-04 | One Euclid algorithm and one tempo path | Done | `music::euclid` delegates to spec 16 `euclidean_mask`; `euclid HITS [ROT]` is the spec 16 edit, the option form (`euclid H S rotate N note N`) is the resizing musical edit. `tap` uses the same `set_tempo` handoff as `tempo`; `MultiTrackEngine::retime` is an alias of `set_tempo`. |
| OI-15 | Audit 2026-10-21 | Dead public `Command::Tempo` (see audit F-02) | Done 2026-10-22 | Phase-preserving audio-thread tempo handoff, pending note-offs and quantized edits/scenes, fractional BPM, pause/restart, coherent telemetry, and zero-allocation regressions. |

## Notes
* Spec 16 and 17 are new; their specs were written before the code.
* Discrete effect parameters (`bitcrusher` bits/downsample, existing `delay` sync, and similar) are not lockable by existing design.

Tempo commands (`tempo BPM`, alias `bpm BPM`) preserve musical phase at the audio-thread handoff. Pause/resume retains that phase; restart begins at beat zero while keeping BPM. Pending musical edits and note-offs follow the new clock; an already armed resampling interval keeps its exact physical frame bounds. Beat-repeat grid changes fade the previous bounded held slice to dry before fresh capture. Black-box recording retains timestamped CLI `EditorCommand` attempts and emits the existing validated `TempoChange { bpm }` event only after the controller accepts the tempo handoff.

## Engineering execution — 2026-12-02

Base: `main` at `0faf6232ef5c5e557fe8903102f0c4bfde50006c`.
Candidate: [`fix/release-runtime-20261202`, PR #16](https://github.com/djshellshoxxx/shelloop/pull/16).
Changes below remain candidate work until the final PR checks and integration are verified. The version remains `1.1.0-rc.1`; no release or hardware acceptance is implied.

### Repaired and verified locally

| Area | Result | Regression evidence |
|---|---|---|
| Windows VST3 linking | Add the missing Windows address-wait import library to the final link. | Real CMake target configuration checks `synchronization`; six Python build-helper tests pass. Native Windows link still requires the candidate CI run. |
| Musical editing | Reject extreme signed transpose inputs without overflow or partial edits; replace stale chord/ratio metadata when writing an arpeggio; preserve earlier steps and locks. | Four failures reproduced, then all 41 music tests passed. The iterator repair also resolves the Rust 1.100 strict-Clippy failure on the base commit. |
| Capture paths | Resolve finalized captures before preparation, persist paths against the actual project directory, support bare project filenames, and preserve literal Unix backslashes during registration and Save As. | Five runtime registration/playback/save/reload tests and the Save As regression pass. |
| Capture registration | Validate the definition and IDs before queuing audio; stage new primary/library editors without changing old selections or undo histories; handle track-ID wraparound. | Invalid, duplicate, mismatched, queue-full, retry, library, undo, and ID-allocation cases pass in `tests/capture_registration.rs` (eight tests on Unix, seven on Windows). |
| Capture shutdown | Bound the control-side wait when callbacks stop, release queued producer ownership, finish deferred cancellation cleanup, and preserve already completed/finalizing WAVs. | Three hangs reproduced before repair; four shutdown integration tests pass in approximately two seconds, plus eight existing resampling tests and a deterministic in-flight-finalizer unit test. |
| Plugin automation order | Apply preceding parameter changes before note, sustain, transport, and sequencer-release events without changing later-event ordering. | Five failures reproduced, then the original eleven plus five new host tests pass; the process-callback allocation/deallocation probe remains clean. |
| Standalone sequencer restart | Reset the tempo origin when restarting, retaining the current BPM and returning to the downbeat. | The new regression failed at frame zero before repair. All four tempo tests pass, including exact comparison with a fresh grid after both tempo APIs at 60, 180, and 233.1 BPM. |
| Dependency patches | Update locked `rustix` 1.1.5 → 1.1.6, `tokio` 1.53.2 → 1.53.3, and `pin-project-lite` 0.2.17 → 0.2.19. | RustSec re-audit no longer reports RUSTSEC-2026-0486, RUSTSEC-2026-0386, or the yanked package; final native build gates remain required. |
| CLAP note ownership | Match the complete note address, choke selected voices immediately through sustain/release tails, validate input ports/wildcards, and isolate host and sequencer voices using generation-checked handles. | Eight failures reproduced before repair. All 29 FFI host tests, nine voice-lifecycle tests, and six realtime-engine tests pass, including zero-velocity native notes and callback allocation/deallocation checks. Independent review approved the bounded implementation. |
| Live capture sample-memory budget | Enforce the project limit against actual resident shared buffers, including queued additions/replacements and deferred garbage. Retain asset-only WAVs on rejection and reclaim capacity only after buffers are released. | Seven failures reproduced before repair. All 16 runtime capture/accounting tests pass with small budgets, including shared buffers, missing source files, active playback, queue-full retry, and cleanup. Independent review approved both handoffs and the control-side inventory. |
| Plugin processing-stop order | Adopt a preceding parameter flush before releasing sequencer notes, and apply pending patches at the public direct-release boundary. | The FFI regression failed before repair while its reverse-order control passed. The final suite passes all 31 host tests and 21 plugin unit tests, including the direct-release characterization and allocation/deallocation checks. A fresh independent reviewer approved the four-line production repair. |
| Hardware acceptance setup | Replace obsolete archive names and nonexistent PR Release-workflow instructions with exact-commit native builds and the actual CI VST3 artifact names. | Checked against current CI, release, packaging, and factory-check scripts. All hardware/DAW results remain NOT RUN. |

### Active implementation and gates

| Item | Owner / status | Required closure evidence |
|---|---|---|
| Final integrated verification | Coordinator | Full default/all-feature workspace tests, formatting, strict Clippy, optimized builds, Python helpers, native Linux/Windows/macOS feature and VST3 jobs on the final candidate, followed by a normal merge after all CI and review gates pass. Earlier green baseline is not final-candidate evidence. |
| GitHub Pages | External administration blocker | [Failed run](https://github.com/djshellshoxxx/shelloop/actions/runs/46855957672): site lookup returned 404; creation returned 403 (`Resource not accessible by integration`). An owner/admin must enable GitHub Actions Pages at repository Settings → Pages, then rerun deployment. The available connector cannot administer Pages; browser fallback was unavailable. |

### Consolidation and preserved work

PRs [#8](https://github.com/djshellshoxxx/shelloop/pull/8) and [#11](https://github.com/djshellshoxxx/shelloop/pull/11) were closed with evidence that their useful work is integrated or superseded. All source branches remain preserved. PR #8's continuation tree matches merged commit `0c319da`; PR #11's only later patch is superseded by the macOS export repair `155d97f` and platform test `a106f21`. Other non-ancestor branch tips were checked for tree-equivalent integrations; no unique implementation was discarded.

Independent review approved the Windows import fix, musical edits, automation ordering, transactional registration, sequencer restart, plugin ownership, and sample-memory accounting. Core path/shutdown changes were also inspected and centrally tested. The starting all-feature suite passed 579 tests across 51 suites; later regression tests intentionally exposed additional defects before repairs.

### Integrated local gates

The code through `9b1d990` (plus acceptance-guide correction `c44f117`) has passed:

| Command / check | Actual result |
|---|---|
| `cargo test --locked --workspace --all-targets --all-features` | 640 passed across 53 suites; zero failed or ignored. |
| `cargo test --locked --workspace --all-targets` | 614 passed across 53 suites; zero failed or ignored. |
| `cargo fmt --all -- --check` | Passed. |
| `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings` | Passed. Cargo still reports the pre-existing unused manifest dependencies `anyhow`, `rand`, and `thiserror`; no Rust Clippy errors. |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Passed, with the same manifest warnings. |
| `cargo build --locked --release --workspace --all-features` | Passed on Linux; optimized standalone `--help` also passed. |
| Linux candidate archive using the release layout, checked with `scripts/verify_release.py` | Passed checksum, packaged resources, and executable checks. No tagged release was published. |
| `python3 -m unittest discover -s scripts/tests -v` | Six passed. |
| Independent source reviews | Approved the substantive repairs; these are agent reviews, not submitted GitHub approvals. |

At this checkpoint, the local Linux VST3 C++ compile was killed under shared-host memory pressure and the execution host became unavailable. The source workspace recovered, but temporary optimized/CMake artifacts were lost. No local VST3 factory success is claimed. Exact-candidate native CI and any further local retry must be checked on PR #16 before integration. VST3 build-helper verification loads the module and checks factory metadata; it does not run a Steinberg validator, instantiate a DAW session, or prove audio behavior.

### Dependency audit scope

`cargo-audit` 0.23.0 checked 194 locked dependencies against RustSec database commit `95ffa3a6ea9f8b8b614bc6c85eff2937f9cc758b` (1,596 advisories). After the three patch updates, its vulnerability list is empty and no yanked packages remain, but three informational warnings remain: `paste` 1.0.15 is unmaintained (RUSTSEC-2024-0436), and transitive `lru` 0.12.5 has RUSTSEC-2026-0002 and RUSTSEC-2026-0253. These warnings have not been suppressed.

Independent source inspection found no call to `LruCache::pop` or mutable LRU iteration in Ratatui 0.29's layout cache, and its `(Rect, Layout)` keys have no custom potentially panicking `Drop`. Shelloop's TUI also uses its own layout calculations. Thus the two reported trigger paths are not reached by the inspected application paths; this is not a general safety claim about the dependency. There is no compatible Ratatui 0.29 patch release. A separately scoped terminal-library upgrade can remove the remaining maintenance warnings without coupling a UI migration to these runtime repairs.

### Next execution handoff

Continue PR #16, preserving the existing source branches and the public API, plugin parameter IDs, state formats, and realtime allocation rules. Reconcile this ledger against the final candidate SHA and current CI before starting new work. Complete the remaining integrated verification gates and merge only after required checks/reviews pass. If Pages administration or real DAW/hardware tests remain unavailable, record them as external gates and continue with reproducible software defects. OI-03 and OI-04 remain explicitly excluded; OI-09/10/11/14 remain unperformed external acceptance. Do not create a stable release tag based only on automated Linux tests.
