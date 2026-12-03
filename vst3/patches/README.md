# Pinned VST3 adapter corrections

`clap-wrapper-v0.9.1-event-queues.patch` applies to clap-wrapper v0.9.1,
commit `eb8b1901defd9588fa4a5e66edb0d4c302760ff2`. Keep the upstream version
pinned and check that this patch applies before building. The patch changes
only the VST3 adapter; plugin identifiers, parameter identifiers, plain
parameter ranges, state formats, and the CLAP implementation remain unchanged.

The upstream adapter forwards only the final point of each VST3 parameter
queue. The correction forwards every explicit ordinary-parameter and mapped
MIDI-controller point. At the same sample, parameters and mapped controllers
precede notes because VST3 provides those inputs in separate lists. Ordering
within an individual parameter queue or note list is preserved. This patch
does not add interpolation between the host's explicit points.

Mapped MIDI values are checked for finiteness and clamped to their MIDI range
before integer encoding: 0–127 for controllers/programs/pressure and 0–16383
for pitch bend. This prevents a normalized endpoint of 1.0 from wrapping to
zero while preserving the wrapper's existing lower-value mappings. Non-finite
MIDI input points are ignored. Synthetic MIDI parameter step counts remain
unchanged.

Ordinary stepped parameters declare `max - min` intervals, as VST3 requires,
instead of counting the values with `max - min + 1`. The existing linear
conversion and Rust rounding now agree with the declared plain ranges and
normalized defaults. For example, Octave has eight intervals from -4 to +4,
so its normalized midpoint of 0.5 correctly selects zero instead of +1.
Previously saved **VST3 normalized automation may sound different** where it
depended on the incorrect mapping; this is a correction to that mapping.
Saved plain-value plugin state, parameter IDs, and CLAP automation are
unchanged, and no persisted data is migrated.

The adapter releases its silent audio buffers and CLAP audio-port arrays when
destroyed. Ordinary and synthetic MIDI parameters transfer their initial SDK
reference into `ParameterContainer`; the factories no longer retain an extra,
unowned reference. These ownership corrections preserve parameter metadata,
processing behavior, and the plugin's public interfaces.

The adapter reserves storage for **65,536 translated events** outside the audio
callback. It checks the complete block before translation, plugin processing,
or note bookkeeping. Oversized or structurally invalid event collections
return `kResultFalse`, zero the supplied output buffers, and leave the CLAP
plugin's parameters, notes, and processing position untouched. It never
silently truncates an accepted collection. An accepted subsequent block
clears the rejection's output silence flags and can process normally. Queue
and note-list counts also have the same bound so empty or ignored collections
cannot cause an unbounded preflight loop. Host-provided lists and point data
must remain valid and stable during a process call, as their VST3 interfaces
require.

Build the wrapper library with
`CLAP_WRAPPER_DISABLE_NOTE_EXPRESSIONS=1` for SHELLOOP. Its CLAP implementation
does not consume note expressions or emit note-end events. The opt-in removes
unsupported expression translation and the unused active-note history that
would otherwise grow after 32 note onsets. It also prevents the wrapper's
default pressure support from advertising functionality absent in SHELLOOP.
Without this definition, the wrapper retains expression translation and
preallocates bounded note metadata; expressions may reserve a conservative
upper bound when multiple records share a note ID.

`ClapAsVst3::process` calls the additive `ProcessAdapter::acceptsProcessData`
preflight before the existing `ProcessAdapter::process` method. Keep those
calls together if updating the wrapper. The native automation host tests
exercise the actual built module, including point forwarding, same-sample
ordering, the capacity boundary, rejection atomicity, and recovery. On Linux,
the host also runs a separate lifecycle case covering repeated initialization,
activation, processing start/stop, deactivation, termination, and interface
release after a warm-up instance. It tracks allocated pointer identities and
requires every measured allocation to be released after module destruction.
The SDK retains dependency-map bucket storage until that destruction, so the
final assertion runs at process exit; no retained-allocation allowance is used.
Late-release and deliberately retained-allocation controls verify both outcomes.
The pointer table is bounded, and exhausting it fails the test. This probe
measures C++ `new`/`delete`, not Rust allocations or the entire process heap.
