// Native VST3 automation regressions against the actual loadable module.
//
// Usage: shelloop_vst3_automation_host /path/to/SHELLOOP.vst3 [case-name]
// This uses the pinned SDK's host helpers, never clap-wrapper internals.
// A multi-point block must produce the same audio as the same timeline split
// into blocks with one point each. Duplicate plateau endpoints followed by an
// adjacent-sample change describe jumps rather than unspecified linear ramps.
#include <cstdint>

#include "pluginterfaces/vst/ivstaudioprocessor.h"
#include "pluginterfaces/vst/ivstcomponent.h"
#include "pluginterfaces/vst/ivsteditcontroller.h"
#include "pluginterfaces/vst/ivstevents.h"
#include "pluginterfaces/vst/ivstmidicontrollers.h"
#include "public.sdk/source/vst/hosting/eventlist.h"
#include "public.sdk/source/vst/hosting/hostclasses.h"
#include "public.sdk/source/vst/hosting/module.h"
#include "public.sdk/source/vst/hosting/parameterchanges.h"
#include "public.sdk/source/vst/hosting/plugprovider.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdlib>
#include <iostream>
#include <iterator>
#include <limits>
#include <new>
#include <stdexcept>
#include <string>
#include <vector>

#if defined(__linux__)
#include <cstdio>
#include <cstring>

// The Linux test executable exports these replacement operators so calls from
// the loaded module are interposed too. This measures C++ new/delete only;
// the Rust callback's allocator is checked independently by the CLAP tests.
namespace cpp_heap_probe {
struct Counts { std::size_t allocations = 0; std::size_t deallocations = 0; };
thread_local bool active = false;
thread_local Counts counts;

// Instance-owned objects and module-owned SDK caches have different lifetimes.
// Capture pointer identities during instance cycles, then observe their frees
// until the module's static destruction. All retained storage is global POD:
// it outlives both main-thread TLS and the verification callback registered in
// main. Atomic builtins also permit a captured pointer to be freed on a worker.
constexpr std::size_t kLifecycleCapacity = 16384;
constexpr std::uintptr_t kDeletedPointer = 1;
std::uintptr_t lifecyclePointers[kLifecycleCapacity]{};
std::size_t lifecycleAllocations = 0;
std::size_t lifecycleDeallocations = 0;
std::size_t lifecycleCapacityFailures = 0;
std::size_t lifecycleTrackingErrors = 0;
bool lifecycleObserving = false;
bool lifecycleExiting = false;
bool lifecycleComplete = false;
const char* lifecycleName = nullptr;
thread_local bool lifecycleCapturing = false;
void* lifecycleControlMemory = nullptr;

std::size_t lifecycleSlot(std::uintptr_t pointer) noexcept {
    return ((pointer >> 4) ^ (pointer >> 17)) & (kLifecycleCapacity - 1);
}

void rememberLifecycle(void* memory) noexcept {
    const auto pointer = reinterpret_cast<std::uintptr_t>(memory);
    __atomic_fetch_add(&lifecycleAllocations, std::size_t{1}, __ATOMIC_RELAXED);
    if (pointer <= kDeletedPointer) {
        __atomic_fetch_add(&lifecycleTrackingErrors, std::size_t{1}, __ATOMIC_RELAXED);
        return;
    }
    const auto start = lifecycleSlot(pointer);
    for (std::size_t offset = 0; offset < kLifecycleCapacity; ++offset) {
        auto& slot = lifecyclePointers[(start + offset) & (kLifecycleCapacity - 1)];
        auto previous = __atomic_load_n(&slot, __ATOMIC_RELAXED);
        if (previous == pointer) {
            __atomic_fetch_add(&lifecycleTrackingErrors, std::size_t{1}, __ATOMIC_RELAXED);
            return;
        }
        if ((previous == 0 || previous == kDeletedPointer) &&
            __atomic_compare_exchange_n(&slot, &previous, pointer, false,
                                        __ATOMIC_RELAXED, __ATOMIC_RELAXED))
            return;
    }
    __atomic_fetch_add(&lifecycleCapacityFailures, std::size_t{1}, __ATOMIC_RELAXED);
}

void forgetLifecycle(void* memory) noexcept {
    const auto pointer = reinterpret_cast<std::uintptr_t>(memory);
    const auto start = lifecycleSlot(pointer);
    for (std::size_t offset = 0; offset < kLifecycleCapacity; ++offset) {
        auto& slot = lifecyclePointers[(start + offset) & (kLifecycleCapacity - 1)];
        auto previous = __atomic_load_n(&slot, __ATOMIC_RELAXED);
        if (previous == 0) return; // A warm-up or otherwise unmeasured allocation.
        if (previous == pointer) {
            if (__atomic_compare_exchange_n(&slot, &previous, kDeletedPointer, false,
                                            __ATOMIC_RELAXED, __ATOMIC_RELAXED))
                __atomic_fetch_add(&lifecycleDeallocations, std::size_t{1}, __ATOMIC_RELAXED);
            return;
        }
    }
}

void verifyLifecycleAtExit() noexcept {
    __atomic_store_n(&lifecycleObserving, false, __ATOMIC_RELEASE);
    // A setup exception keeps its existing exit status and cannot print PASS.
    if (!lifecycleComplete) return;
    const auto allocations = __atomic_load_n(&lifecycleAllocations, __ATOMIC_RELAXED);
    const auto deallocations = __atomic_load_n(&lifecycleDeallocations, __ATOMIC_RELAXED);
    const auto capacityFailures = __atomic_load_n(&lifecycleCapacityFailures, __ATOMIC_RELAXED);
    const auto trackingErrors = __atomic_load_n(&lifecycleTrackingErrors, __ATOMIC_RELAXED);
    std::size_t live = 0;
    for (const auto& slot : lifecyclePointers)
        if (__atomic_load_n(&slot, __ATOMIC_RELAXED) > kDeletedPointer) ++live;
    if (capacityFailures != 0 || trackingErrors != 0 || allocations == 0 ||
        deallocations > allocations || allocations - deallocations != live) {
        std::fprintf(stderr,
                     "ERROR %s: tracking_capacity_failures=%zu tracking_errors=%zu "
                     "tracked=%zu released=%zu live=%zu\n",
                     lifecycleName, capacityFailures, trackingErrors,
                     allocations, deallocations, live);
        std::fflush(nullptr);
        std::_Exit(4);
    }
    if (live != 0) {
        std::fprintf(stderr, "FAIL %s: tracked=%zu released=%zu live=%zu\n",
                     lifecycleName, allocations, deallocations, live);
        std::fflush(nullptr);
        std::_Exit(3);
    }
    std::fprintf(stdout, "PASS %s: tracked=%zu released=%zu live=0\n",
                 lifecycleName, allocations, deallocations);
    std::fflush(stdout);
}

bool registerLifecycleVerification(const char* name) noexcept {
    // This must precede Module::create: the module's later-registered static
    // destructors must release SDK caches before the final zero-live check.
    if (std::atexit(verifyLifecycleAtExit) != 0) return false;
    lifecycleName = name;
    __atomic_store_n(&lifecycleObserving, true, __ATOMIC_RELEASE);
    return true;
}

void prepareForLifecycleExit() noexcept {
    // Static module destruction can happen after main-thread TLS destruction.
    // Continue identity-based frees without consulting any TLS at that point.
    __atomic_store_n(&lifecycleExiting, true, __ATOMIC_RELEASE);
}

class LifecycleCapture {
public:
    LifecycleCapture() {
        if (lifecycleCapturing)
            __atomic_fetch_add(&lifecycleTrackingErrors, std::size_t{1}, __ATOMIC_RELAXED);
        lifecycleCapturing = true;
    }
    ~LifecycleCapture() { lifecycleCapturing = false; }
    LifecycleCapture(const LifecycleCapture&) = delete;
    LifecycleCapture& operator=(const LifecycleCapture&) = delete;
};

void releaseLifecycleControl() noexcept {
    ::operator delete(lifecycleControlMemory);
    lifecycleControlMemory = nullptr;
}

void* allocate(std::size_t size, std::size_t alignment = 0) {
    const bool exiting = __atomic_load_n(&lifecycleExiting, __ATOMIC_ACQUIRE);
    if (!exiting && active) ++counts.allocations;
    void* memory = nullptr;
    if (alignment == 0) memory = std::malloc(std::max<std::size_t>(size, 1));
    else if (posix_memalign(&memory, alignment, std::max<std::size_t>(size, 1)) != 0)
        memory = nullptr;
    if (!memory) throw std::bad_alloc();
    if (!exiting && lifecycleCapturing) rememberLifecycle(memory);
    return memory;
}

void free(void* memory) noexcept {
    if (!__atomic_load_n(&lifecycleExiting, __ATOMIC_ACQUIRE) && active && memory)
        ++counts.deallocations;
    if (memory && __atomic_load_n(&lifecycleObserving, __ATOMIC_ACQUIRE))
        forgetLifecycle(memory);
    std::free(memory);
}

class Scope {
public:
    Scope() { counts = {}; active = true; }
    ~Scope() { active = false; }
    Counts finish() noexcept { active = false; return counts; }
};
} // namespace cpp_heap_probe

void* operator new(std::size_t size) { return cpp_heap_probe::allocate(size); }
void* operator new[](std::size_t size) { return cpp_heap_probe::allocate(size); }
void operator delete(void* memory) noexcept { cpp_heap_probe::free(memory); }
void operator delete[](void* memory) noexcept { cpp_heap_probe::free(memory); }
void operator delete(void* memory, std::size_t) noexcept { cpp_heap_probe::free(memory); }
void operator delete[](void* memory, std::size_t) noexcept { cpp_heap_probe::free(memory); }
void* operator new(std::size_t size, std::align_val_t alignment) {
    return cpp_heap_probe::allocate(size, static_cast<std::size_t>(alignment));
}
void* operator new[](std::size_t size, std::align_val_t alignment) {
    return cpp_heap_probe::allocate(size, static_cast<std::size_t>(alignment));
}
void operator delete(void* memory, std::align_val_t) noexcept { cpp_heap_probe::free(memory); }
void operator delete[](void* memory, std::align_val_t) noexcept { cpp_heap_probe::free(memory); }
void operator delete(void* memory, std::size_t, std::align_val_t) noexcept { cpp_heap_probe::free(memory); }
void operator delete[](void* memory, std::size_t, std::align_val_t) noexcept { cpp_heap_probe::free(memory); }
void* operator new(std::size_t size, const std::nothrow_t&) noexcept {
    try { return cpp_heap_probe::allocate(size); } catch (...) { return nullptr; }
}
void* operator new[](std::size_t size, const std::nothrow_t&) noexcept {
    try { return cpp_heap_probe::allocate(size); } catch (...) { return nullptr; }
}
void operator delete(void* memory, const std::nothrow_t&) noexcept { cpp_heap_probe::free(memory); }
void operator delete[](void* memory, const std::nothrow_t&) noexcept { cpp_heap_probe::free(memory); }
void* operator new(std::size_t size, std::align_val_t alignment, const std::nothrow_t&) noexcept {
    try { return cpp_heap_probe::allocate(size, static_cast<std::size_t>(alignment)); }
    catch (...) { return nullptr; }
}
void* operator new[](std::size_t size, std::align_val_t alignment, const std::nothrow_t&) noexcept {
    try { return cpp_heap_probe::allocate(size, static_cast<std::size_t>(alignment)); }
    catch (...) { return nullptr; }
}
void operator delete(void* memory, std::align_val_t, const std::nothrow_t&) noexcept {
    cpp_heap_probe::free(memory);
}
void operator delete[](void* memory, std::align_val_t, const std::nothrow_t&) noexcept {
    cpp_heap_probe::free(memory);
}
#endif

namespace {
namespace Vst = Steinberg::Vst;
using Steinberg::int32;
using Factory = VST3::Hosting::PluginFactory;
using ClassInfo = VST3::Hosting::ClassInfo;
using Audio = std::array<std::vector<float>, 2>;

constexpr double kSampleRate = 48000.0;
constexpr int32 kBlock = 512;
constexpr std::size_t kEventCapacity = 65536;
// Stable public SHELLOOP parameter IDs. Both envelope ranges are 0..10 seconds.
constexpr Vst::ParamID kAmpAttack = 4;
constexpr Vst::ParamID kAmpRelease = 7;

void require(bool condition, const std::string& message) {
    if (!condition) throw std::runtime_error(message);
}

struct Point {
    Vst::ParamID id;
    int32 offset;
    Vst::ParamValue normalized;
};

class CheckedQueue final : public Vst::ParameterValueQueue {
public:
    explicit CheckedQueue(Vst::ParamID id) : Vst::ParameterValueQueue(id) {}

    void prepare() { reads_.assign(getPointCount(), 0); }

    Steinberg::tresult PLUGIN_API getPoint(int32 index, int32& offset,
                                         Vst::ParamValue& value) override {
        const auto result = Vst::ParameterValueQueue::getPoint(index, offset, value);
        if (result == Steinberg::kResultOk && index >= 0 &&
            static_cast<std::size_t>(index) < reads_.size())
            ++reads_[index];
        return result;
    }

    bool readExactlyOnce() const {
        return std::all_of(reads_.begin(), reads_.end(), [](unsigned reads) { return reads == 1; });
    }

private:
    std::vector<unsigned> reads_;
};

// The SDK's normal queues plus preallocated read counters: reading every point
// is necessary, and the independent audio comparisons prove it was also applied.
class CheckedChanges final : public Vst::ParameterChanges {
public:
    void append(const Point& point) {
        auto found = std::find_if(queues.begin(), queues.end(), [&](const auto& queue) {
            return queue->getParameterId() == point.id;
        });
        if (found == queues.end()) {
            queues.push_back(Steinberg::owned(new CheckedQueue(point.id)));
            found = queues.end() - 1;
            usedQueueCount = static_cast<int32>(queues.size());
        }
        int32 index = 0;
        require((*found)->addPoint(point.offset, point.normalized, index) == Steinberg::kResultOk,
                "parameter point creation failed");
    }

    void prepare() {
        for (const auto& queue : queues) static_cast<CheckedQueue*>(queue.get())->prepare();
    }

    bool readExactlyOnce() const {
        return std::all_of(queues.begin(), queues.end(), [](const auto& queue) {
            return static_cast<CheckedQueue*>(queue.get())->readExactlyOnce();
        });
    }
};

enum class Malformed { NegativeQueueCount, NullQueue, NegativePointCount };

class NegativePointQueue final : public Vst::ParameterValueQueue {
public:
    NegativePointQueue() : Vst::ParameterValueQueue(kAmpRelease) {}
    int32 PLUGIN_API getPointCount() override { return -1; }
};

class MalformedChanges final : public Vst::ParameterChanges {
public:
    explicit MalformedChanges(Malformed kind) : kind_(kind) {}
    int32 PLUGIN_API getParameterCount() override {
        return kind_ == Malformed::NegativeQueueCount ? -1 : 1;
    }
    Vst::IParamValueQueue* PLUGIN_API getParameterData(int32) override {
        return kind_ == Malformed::NullQueue ? nullptr : &queue_;
    }

private:
    Malformed kind_;
    NegativePointQueue queue_;
};

Vst::Event note(bool on, int32 offset, Steinberg::int16 key = 60, int32 id = 10) {
    Vst::Event event{};
    event.busIndex = 0;
    event.sampleOffset = offset;
    if (on) {
        event.type = Vst::Event::kNoteOnEvent;
        event.noteOn.channel = 0;
        event.noteOn.pitch = key;
        event.noteOn.velocity = 1.0f;
        event.noteOn.noteId = id;
    } else {
        event.type = Vst::Event::kNoteOffEvent;
        event.noteOff.channel = 0;
        event.noteOff.pitch = key;
        event.noteOff.velocity = 0.0f;
        event.noteOff.noteId = id;
    }
    return event;
}

class Instance {
public:
    Instance(const Factory& factory, const ClassInfo& info) : provider_(factory, info) {
        try {
            require(provider_.initialize(), "plugin initialization failed");
            component_ = Steinberg::owned(provider_.getComponent());
            controller_ = Steinberg::owned(provider_.getController());
            require(component_ && controller_, "component or controller unavailable");
            processor_ = component_.get();
            require(processor_ != nullptr, "IAudioProcessor unavailable");
            require(component_->getBusCount(Vst::kAudio, Vst::kInput) == 0,
                    "expected no audio input buses");
            require(component_->getBusCount(Vst::kAudio, Vst::kOutput) == 1,
                    "expected one audio output bus");
            Vst::BusInfo output{};
            require(component_->getBusInfo(Vst::kAudio, Vst::kOutput, 0, output) ==
                        Steinberg::kResultOk && output.channelCount == 2,
                    "expected a stereo output");
            require(hasParameter(kAmpAttack) && hasParameter(kAmpRelease),
                    "stable envelope parameter IDs unavailable");

            Vst::SpeakerArrangement stereo = Vst::SpeakerArr::kStereo;
            require(processor_->setBusArrangements(nullptr, 0, &stereo, 1) ==
                        Steinberg::kResultOk,
                    "stereo bus arrangement failed");
            require(component_->activateBus(Vst::kAudio, Vst::kOutput, 0, true) ==
                        Steinberg::kResultOk,
                    "audio bus activation failed");
            require(component_->activateBus(Vst::kEvent, Vst::kInput, 0, true) ==
                        Steinberg::kResultOk,
                    "note bus activation failed");
            Vst::ProcessSetup setup{Vst::kRealtime, Vst::kSample32, kBlock, kSampleRate};
            require(processor_->setupProcessing(setup) == Steinberg::kResultOk,
                    "processing setup failed");
            require(component_->setActive(true) == Steinberg::kResultOk, "activation failed");
            active_ = true;
            require(processor_->setProcessing(true) == Steinberg::kResultOk,
                    "start processing failed");
            processing_ = true;
        } catch (...) {
            stop();
            throw;
        }
    }

    ~Instance() { stop(); }
    Instance(const Instance&) = delete;
    Instance& operator=(const Instance&) = delete;

    Vst::ParamID midiParameter(Steinberg::int16 channel, Steinberg::int16 controller) const {
        Steinberg::FUnknownPtr<Vst::IMidiMapping> mapping(controller_);
        require(mapping != nullptr, "IMidiMapping unavailable");
        Vst::ParamID id = Vst::kNoParamId;
        require(mapping->getMidiControllerAssignment(0, channel, controller, id) ==
                    Steinberg::kResultOk,
                "MIDI controller assignment unavailable");
        return id;
    }

    Vst::ParamID sustainParameter() const { return midiParameter(0, Vst::kCtrlSustainOnOff); }
    bool readExactlyOnce() const { return readExactlyOnce_; }
    Steinberg::uint64 outputSilenceFlags() const { return outputSilenceFlags_; }

    Vst::ParameterInfo parameterInfo(Vst::ParamID id) const {
        for (int32 index = 0; index < controller_->getParameterCount(); ++index) {
            Vst::ParameterInfo info{};
            if (controller_->getParameterInfo(index, info) == Steinberg::kResultOk && info.id == id)
                return info;
        }
        throw std::runtime_error("public parameter ID unavailable: " + std::to_string(id));
    }

    std::string parameterText(Vst::ParamID id, double normalized) const {
        Vst::String128 text{};
        require(controller_->getParamStringByValue(id, normalized, text) == Steinberg::kResultOk,
                "parameter value could not be formatted");
        std::string result;
        for (const auto character : text) {
            if (character == 0) return result;
            require(character < 128, "expected an ASCII parameter label");
            result.push_back(static_cast<char>(character));
        }
        throw std::runtime_error("parameter text was not terminated");
    }

    double parseParameter(Vst::ParamID id, const char* value) const {
        Vst::String128 text{};
        const std::string input(value);
        require(input.size() < std::size(text), "test parameter label is too long");
        std::copy(input.begin(), input.end(), text);
        double normalized = std::numeric_limits<double>::quiet_NaN();
        require(controller_->getParamValueByString(id, text, normalized) == Steinberg::kResultOk,
                "parameter text could not be parsed");
        require(std::isfinite(normalized), "parameter parser returned a non-finite value");
        return normalized;
    }

    double currentParameter(Vst::ParamID id) const { return controller_->getParamNormalized(id); }

    Audio process(int32 frames, const std::vector<Point>& points = {},
                  const std::vector<Vst::Event>& notes = {}) {
        return render(frames, points, notes, false);
    }

    Audio reject(int32 frames, const std::vector<Point>& points) {
        return render(frames, points, {}, true);
    }

    Audio reject(int32 frames, Vst::IParameterChanges& malformed) {
        return render(frames, {}, {}, true, &malformed);
    }

private:
    Audio render(int32 frames, const std::vector<Point>& points,
                 const std::vector<Vst::Event>& notes, bool reject,
                 Vst::IParameterChanges* malformed = nullptr) {
        require(frames > 0 && frames <= kBlock, "invalid test block size");
        // Host-owned buffers and SDK queues are prepared before calling process.
        CheckedChanges changes;
        for (const auto& point : points) {
            require(point.offset >= 0 && point.offset < frames, "invalid parameter offset");
            require(std::isfinite(point.normalized) && point.normalized >= 0.0 &&
                        point.normalized <= 1.0,
                    "invalid normalized parameter");
            changes.append(point);
        }
        changes.prepare();
        Vst::EventList events(static_cast<int32>(notes.size()));
        for (auto event : notes) {
            require(event.sampleOffset >= 0 && event.sampleOffset < frames,
                    "invalid note offset");
            require(events.addEvent(event) == Steinberg::kResultOk, "note queue creation failed");
        }

        Audio audio{std::vector<float>(frames, std::numeric_limits<float>::quiet_NaN()),
                    std::vector<float>(frames, std::numeric_limits<float>::quiet_NaN())};
        std::array<float*, 2> channels{audio[0].data(), audio[1].data()};
        Vst::AudioBusBuffers output{};
        output.numChannels = 2;
        // A host can reuse this descriptor after a rejected block. Carry its
        // flags forward so recovery must clear the earlier all-silent marker.
        output.silenceFlags = outputSilenceFlags_;
        output.channelBuffers32 = channels.data();
        Vst::ProcessContext context{};
        context.sampleRate = kSampleRate;
        context.projectTimeSamples = framePosition_;
        context.tempo = 120.0;
        context.timeSigNumerator = 4;
        context.timeSigDenominator = 4;
        context.state = Vst::ProcessContext::kTempoValid | Vst::ProcessContext::kTimeSigValid;
        Vst::ProcessData data{};
        data.processMode = Vst::kRealtime;
        data.symbolicSampleSize = Vst::kSample32;
        data.numSamples = frames;
        data.numOutputs = 1;
        data.outputs = &output;
        data.inputEvents = &events;
        data.inputParameterChanges = malformed ? malformed : &changes;
        data.processContext = &context;
#if defined(__linux__)
        cpp_heap_probe::Scope heap;
#endif
        const auto result = processor_->process(data);
#if defined(__linux__)
        const auto counts = heap.finish();
        require(counts.allocations == 0 && counts.deallocations == 0,
                "C++ process heap operations: new=" + std::to_string(counts.allocations) +
                    " delete=" + std::to_string(counts.deallocations));
#endif
        outputSilenceFlags_ = output.silenceFlags;
        require(result == (reject ? Steinberg::kResultFalse : Steinberg::kResultOk),
                reject ? "oversized event block was not explicitly rejected"
                       : "audio processing failed");
        if (!reject) readExactlyOnce_ = readExactlyOnce_ && changes.readExactlyOnce();
        framePosition_ += frames;
        for (const auto& channel : audio) {
            require(std::all_of(channel.begin(), channel.end(), [](float sample) {
                        return std::isfinite(sample);
                    }),
                    "plugin left an output sample unwritten or non-finite");
        }
        return audio;
    }

    bool hasParameter(Vst::ParamID id) const {
        for (int32 index = 0; index < controller_->getParameterCount(); ++index) {
            Vst::ParameterInfo info{};
            if (controller_->getParameterInfo(index, info) == Steinberg::kResultOk && info.id == id)
                return true;
        }
        return false;
    }

    void stop() noexcept {
        if (processing_) processor_->setProcessing(false);
        if (active_) component_->setActive(false);
        processing_ = false;
        active_ = false;
    }

    // Provider terminates the plugin after the acquired interface references die.
    Vst::PlugProvider provider_;
    Steinberg::IPtr<Vst::IComponent> component_;
    Steinberg::IPtr<Vst::IEditController> controller_;
    Steinberg::FUnknownPtr<Vst::IAudioProcessor> processor_;
    bool active_ = false;
    bool processing_ = false;
    bool readExactlyOnce_ = true;
    Steinberg::uint64 outputSilenceFlags_ = 0;
    Steinberg::int64 framePosition_ = 0;
};

void append(Audio& output, const Audio& block) {
    for (std::size_t channel = 0; channel < output.size(); ++channel)
        output[channel].insert(output[channel].end(), block[channel].begin(), block[channel].end());
}

float peak(const Audio& audio, std::size_t begin, std::size_t end) {
    float result = 0.0f;
    for (const auto& channel : audio) {
        require(begin <= end && end <= channel.size(), "invalid comparison range");
        for (auto index = begin; index < end; ++index)
            result = std::max(result, std::abs(channel[index]));
    }
    return result;
}

void compare(const Audio& actual, const Audio& expected,
             const Instance& tested, const Instance& reference) {
    float difference = 0.0f;
    for (std::size_t channel = 0; channel < actual.size(); ++channel) {
        require(actual[channel].size() == expected[channel].size(), "audio lengths differ");
        for (std::size_t index = 0; index < actual[channel].size(); ++index)
            difference = std::max(difference, std::abs(actual[channel][index] - expected[channel][index]));
    }
    require(difference <= 1e-6f, "audio differs from reference; maximum error=" +
                                    std::to_string(difference));
    require(tested.readExactlyOnce() && reference.readExactlyOnce(),
            "an accepted automation point was skipped or read more than once");
}

void multipleAttackPoints(const Factory& factory, const ClassInfo& info) {
    Instance whole(factory, info), split(factory, info);
    const auto actual = whole.process(kBlock,
        {{kAmpAttack, 0, 0.1}, {kAmpAttack, 127, 0.1}, {kAmpAttack, 128, 0.0},
         {kAmpAttack, 255, 0.0}, {kAmpAttack, 256, 0.05}, {kAmpAttack, 511, 0.05}},
        {note(true, 1, 60, 10), note(true, 129, 64, 11), note(true, 257, 67, 12)});
    Audio expected;
    append(expected, split.process(128, {{kAmpAttack, 0, 0.1}}, {note(true, 1, 60, 10)}));
    append(expected, split.process(128, {{kAmpAttack, 0, 0.0}}, {note(true, 1, 64, 11)}));
    append(expected, split.process(256, {{kAmpAttack, 0, 0.05}}, {note(true, 1, 67, 12)}));
    require(peak(expected, 129, kBlock) > 0.01f, "reference attack produced no audible note");
    compare(actual, expected, whole, split);
}

void multipleReleasePoints(const Factory& factory, const ClassInfo& info) {
    Instance whole(factory, info), split(factory, info);
    require(peak(whole.process(kBlock, {}, {note(true, 0)}), 0, kBlock) > 0.01f,
            "whole-block note baseline is silent");
    require(peak(split.process(kBlock, {}, {note(true, 0)}), 0, kBlock) > 0.01f,
            "split-block note baseline is silent");
    const auto actual = whole.process(kBlock,
        {{kAmpRelease, 0, 0.0}, {kAmpRelease, 127, 0.0}, {kAmpRelease, 128, 0.1},
         {kAmpRelease, 383, 0.1}, {kAmpRelease, 384, 0.0}, {kAmpRelease, 511, 0.0}},
        {note(false, 64), note(true, 160, 64, 11), note(false, 256, 64, 11),
         note(true, 416, 67, 12), note(false, 480, 67, 12)});
    Audio expected;
    append(expected, split.process(128, {{kAmpRelease, 0, 0.0}}, {note(false, 64)}));
    append(expected, split.process(256, {{kAmpRelease, 0, 0.1}},
        {note(true, 32, 64, 11), note(false, 128, 64, 11)}));
    append(expected, split.process(128, {{kAmpRelease, 0, 0.0}},
        {note(true, 32, 67, 12), note(false, 96, 67, 12)}));
    require(peak(expected, 0, 64) > 0.01f, "reference release baseline is silent");
    require(peak(expected, 64, 128) == 0.0f, "reference zero release is not immediate");
    require(peak(expected, 256, 384) > 0.01f, "reference long release lost its tail");
    compare(actual, expected, whole, split);
}

void primeImmediateRelease(Instance& instance) {
    instance.process(32, {{kAmpRelease, 0, 0.0}});
    require(peak(instance.process(kBlock, {}, {note(true, 0)}), 0, kBlock) > 0.01f,
            "sustain note baseline is silent");
}

void multipleSustainPoints(const Factory& factory, const ClassInfo& info) {
    Instance whole(factory, info), split(factory, info);
    primeImmediateRelease(whole);
    primeImmediateRelease(split);
    const auto wholeCC = whole.sustainParameter();
    const auto splitCC = split.sustainParameter();
    // 0.75 maps above the pedal threshold and below the MIDI maximum.
    const auto actual = whole.process(kBlock,
        {{wholeCC, 0, 0.75}, {wholeCC, 255, 0.75}, {wholeCC, 256, 0.0}, {wholeCC, 511, 0.0}},
        {note(false, 64)});
    Audio expected;
    append(expected, split.process(256, {{splitCC, 0, 0.75}}, {note(false, 64)}));
    append(expected, split.process(256, {{splitCC, 0, 0.0}}));
    require(peak(expected, 64, 256) > 0.01f, "reference pedal did not hold the released key");
    require(peak(expected, 256, kBlock) == 0.0f, "reference pedal-up did not stop the note");
    compare(actual, expected, whole, split);
}

void sameFrameAttack(const Factory& factory, const ClassInfo& info) {
    Instance automated(factory, info), reference(factory, info);
    const auto actual = automated.process(kBlock,
        {{kAmpAttack, 127, 0.0005}, {kAmpAttack, 128, 0.1}}, {note(true, 128)});
    const auto expected = reference.process(kBlock, {{kAmpAttack, 0, 0.1}}, {note(true, 128)});
    require(peak(expected, 0, 128) == 0.0f, "reference note started before its offset");
    require(peak(expected, 128, kBlock) > 0.0001f, "reference slow attack is silent");
    compare(actual, expected, automated, reference);
}

void sameFrameRelease(const Factory& factory, const ClassInfo& info) {
    Instance automated(factory, info), reference(factory, info);
    automated.process(kBlock, {}, {note(true, 0)});
    reference.process(kBlock, {}, {note(true, 0)});
    const auto actual = automated.process(kBlock,
        {{kAmpRelease, 127, 0.025}, {kAmpRelease, 128, 0.0}}, {note(false, 128)});
    const auto expected = reference.process(kBlock, {{kAmpRelease, 0, 0.0}}, {note(false, 128)});
    require(peak(expected, 0, 128) > 0.01f, "reference held note is silent");
    require(peak(expected, 128, kBlock) == 0.0f, "reference zero release is not immediate");
    compare(actual, expected, automated, reference);
}

void sameFrameSustain(const Factory& factory, const ClassInfo& info) {
    Instance automated(factory, info), reference(factory, info);
    primeImmediateRelease(automated);
    primeImmediateRelease(reference);
    const auto actual = automated.process(kBlock,
        {{automated.sustainParameter(), 128, 0.75}}, {note(false, 128)});
    const auto expected = reference.process(kBlock,
        {{reference.sustainParameter(), 0, 0.75}}, {note(false, 128)});
    require(peak(expected, 128, kBlock) > 0.01f, "reference same-frame pedal did not sustain");
    compare(actual, expected, automated, reference);
    require(peak(automated.process(kBlock, {{automated.sustainParameter(), 0, 0.0}}),
                 0, kBlock) == 0.0f,
            "same-frame pedal left a hanging note");
}

void compareSustainValues(const Factory& factory, const ClassInfo& info,
                          double actualValue, double referenceValue) {
    Instance automated(factory, info), reference(factory, info);
    primeImmediateRelease(automated);
    primeImmediateRelease(reference);
    const auto actual = automated.process(kBlock,
        {{automated.sustainParameter(), 0, actualValue}}, {note(false, 128)});
    const auto expected = reference.process(kBlock,
        {{reference.sustainParameter(), 0, referenceValue}}, {note(false, 128)});
    require(peak(expected, 128, kBlock) > 0.01f, "known-good sustain reference is silent");
    compare(actual, expected, automated, reference);
    require(peak(automated.process(kBlock, {{automated.sustainParameter(), 0, 0.0}}),
                 0, kBlock) == 0.0f,
            "endpoint pedal-up left a hanging note");
}

void nearMaximumSustainControl(const Factory& factory, const ClassInfo& info) {
    compareSustainValues(factory, info, 127.0 / 128.0, 0.75);
}

void maximumSustain(const Factory& factory, const ClassInfo& info) {
    compareSustainValues(factory, info, 1.0, 127.0 / 128.0);
}

void steppedParameterPositions(const Factory& factory, const ClassInfo& info) {
    Instance instance(factory, info);
    struct Discrete {
        Vst::ParamID id;
        int minimum;
        int maximum;
        int defaultValue;
        std::array<const char*, 9> labels;
    };
    // Public CLAP parameter IDs, ranges and labels from clap-plugin/src/params.rs.
    // These describe every supported ordinary stepped value, including endpoints.
    const Discrete parameters[]{
        {0, 0, 3, 2, {"Sine", "Triangle", "Saw", "Pulse"}},
        {1, -4, 4, 0, {"-4", "-3", "-2", "-1", "0", "+1", "+2", "+3", "+4"}},
        {8, 0, 3, 1, {"Bypass", "Low-pass", "High-pass", "Band-pass"}},
        {13, 0, 1, 0, {"Off", "On"}},
        {16, 0, 4, 0, {"Sine", "Triangle", "Saw", "Square", "Sample & hold"}},
    };
    for (const auto& parameter : parameters) {
        const auto metadata = instance.parameterInfo(parameter.id);
        const auto range = parameter.maximum - parameter.minimum;
        const auto context = "parameter " + std::to_string(parameter.id) + ": ";
        require(metadata.stepCount == range,
                context + "stepCount must equal the number of intervals (max minus min)");
        const auto normalizedDefault =
            static_cast<double>(parameter.defaultValue - parameter.minimum) / range;
        require(std::abs(metadata.defaultNormalizedValue - normalizedDefault) <= 1e-12,
                context + "default normalized value differs from its public plain default");
        require(std::abs(instance.currentParameter(parameter.id) - normalizedDefault) <= 1e-12,
                context + "initial controller value differs from its default");
        require(instance.parameterText(parameter.id, metadata.defaultNormalizedValue) ==
                    parameter.labels[parameter.defaultValue - parameter.minimum],
                context + "default normalized value selects the wrong discrete label");
        for (int value = parameter.minimum; value <= parameter.maximum; ++value) {
            const auto normalized = static_cast<double>(value - parameter.minimum) / range;
            const auto* label = parameter.labels[value - parameter.minimum];
            require(instance.parameterText(parameter.id, normalized) == label,
                    context + "normalized position selects the wrong label for " + label);
            require(std::abs(instance.parseParameter(parameter.id, label) - normalized) <= 1e-12,
                    context + "discrete label does not round-trip at " + label);
        }
    }
}

void octaveMidpointPreservesPitch(const Factory& factory, const ClassInfo& info) {
    Instance automated(factory, info), reference(factory, info);
    const auto actual = automated.process(kBlock, {{1, 0, 0.5}}, {note(true, 1)});
    const auto expected = reference.process(kBlock, {}, {note(true, 1)});
    require(peak(expected, 1, kBlock) > 0.01f, "default-octave audio reference is silent");
    compare(actual, expected, automated, reference);
}

std::vector<Point> capacityPoints(const Instance& instance) {
    std::vector<Point> points;
    points.reserve(kEventCapacity);
    // 128 distinct, valid mapped CC queues, each with a point at every sample.
    // These controllers are intentionally ignored by SHELLOOP's synth, so the
    // capacity boundary has an independent audible held-note reference. Avoid
    // CC1, CC64 and channel-mode messages that would alter that reference.
    std::size_t queueCount = 0;
    for (Steinberg::int16 channel = 0; queueCount < 128; ++channel) {
        for (Steinberg::int16 controller = 2; controller < 64 && queueCount < 128;
             ++controller, ++queueCount) {
            const auto id = instance.midiParameter(channel, controller);
            for (int32 offset = 0; offset < kBlock; ++offset)
                points.push_back({id, offset, 0.0});
        }
    }
    require(points.size() == kEventCapacity, "incorrect capacity test fixture");
    return points;
}

void exactCapacity(const Factory& factory, const ClassInfo& info) {
    Instance saturated(factory, info), reference(factory, info);
    saturated.process(kBlock, {}, {note(true, 0)});
    reference.process(kBlock, {}, {note(true, 0)});
    const auto actual = saturated.process(kBlock, capacityPoints(saturated));
    const auto expected = reference.process(kBlock);
    require(peak(expected, 0, kBlock) > 0.01f, "capacity reference note is silent");
    compare(actual, expected, saturated, reference);
}

void rejectedOverflowIsAtomic(const Factory& factory, const ClassInfo& info) {
    Instance saturated(factory, info), reference(factory, info);
    saturated.process(kBlock, {}, {note(true, 0)});
    reference.process(kBlock, {}, {note(true, 0)});
    auto points = capacityPoints(saturated);
    // This audible state change comes first, so a partial translation cannot
    // pass by merely dropping the last overflowing event.
    points.insert(points.begin(), {kAmpRelease, 0, 0.0});
    require(points.size() == kEventCapacity + 1, "incorrect overflow test fixture");
    const auto rejected = saturated.reject(kBlock, points);
    require(peak(rejected, 0, kBlock) == 0.0f, "rejected block did not clear both outputs");
    require(saturated.outputSilenceFlags() == 3, "rejected stereo output was not marked silent");

    // The rejected callback must neither advance DSP nor apply the release
    // change. The untouched reference omits that callback entirely.
    const auto actual = saturated.process(kBlock, {}, {note(false, 0)});
    const auto expected = reference.process(kBlock, {}, {note(false, 0)});
    require(peak(expected, 0, kBlock) > 0.01f, "default-release recovery reference is silent");
    require(saturated.outputSilenceFlags() == 0, "audible recovery retained stale silence flags");
    compare(actual, expected, saturated, reference);
    const auto restarted = saturated.process(kBlock, {}, {note(true, 0, 67, 11)});
    const auto expectedRestart = reference.process(kBlock, {}, {note(true, 0, 67, 11)});
    require(peak(expectedRestart, 0, kBlock) > 0.01f, "recovery onset reference is silent");
    compare(restarted, expectedRestart, saturated, reference);
}

void moreThan32Notes(const Factory& factory, const ClassInfo& info) {
    Instance instance(factory, info);
    instance.process(32, {{kAmpRelease, 0, 0.0}});
    std::vector<Vst::Event> notes;
    notes.reserve(128);
    for (int32 index = 0; index < 64; ++index)
        notes.push_back(note(true, index, static_cast<Steinberg::int16>(48 + index), index));
    for (int32 index = 0; index < 64; ++index)
        notes.push_back(note(false, 128 + index, static_cast<Steinberg::int16>(48 + index), index));
    const auto audio = instance.process(kBlock, {}, notes);
    require(peak(audio, 0, 192) > 0.01f, "64-note batch produced no audible baseline");
    require(peak(audio, 192, kBlock) == 0.0f, "64-note batch left a hanging voice");
    require(peak(instance.process(kBlock), 0, kBlock) == 0.0f,
            "voice reappeared after the 64-note batch");
    require(instance.readExactlyOnce(), "setup parameter was not consumed exactly once");
}

void malformedQueueIsAtomic(const Factory& factory, const ClassInfo& info, Malformed kind) {
    Instance malformed(factory, info), reference(factory, info);
    malformed.process(kBlock, {}, {note(true, 0)});
    reference.process(kBlock, {}, {note(true, 0)});
    MalformedChanges changes(kind);
    const auto rejected = malformed.reject(kBlock, changes);
    require(peak(rejected, 0, kBlock) == 0.0f && malformed.outputSilenceFlags() == 3,
            "malformed queue did not produce marked stereo silence");
    const auto actual = malformed.process(kBlock);
    const auto expected = reference.process(kBlock);
    require(peak(expected, 0, kBlock) > 0.01f, "malformed queue recovery reference is silent");
    require(malformed.outputSilenceFlags() == 0, "malformed queue recovery retained silent flags");
    compare(actual, expected, malformed, reference);
}

void negativeQueueCount(const Factory& factory, const ClassInfo& info) {
    malformedQueueIsAtomic(factory, info, Malformed::NegativeQueueCount);
}
void nullQueue(const Factory& factory, const ClassInfo& info) {
    malformedQueueIsAtomic(factory, info, Malformed::NullQueue);
}
void negativePointCount(const Factory& factory, const ClassInfo& info) {
    malformedQueueIsAtomic(factory, info, Malformed::NegativePointCount);
}

#if defined(__linux__)
void cppHeapPositiveControl(const Factory&, const ClassInfo&) {
    using Allocate = void* (*)(std::size_t);
    using Free = void (*)(void*) noexcept;
    // Volatile function pointers prevent allocation-elision optimizations.
    Allocate volatile allocate = static_cast<Allocate>(&::operator new);
    Free volatile free = static_cast<Free>(&::operator delete);
    cpp_heap_probe::Scope probe;
    void* memory = allocate(64);
    free(memory);
    const auto observed = probe.finish();
    require(observed.allocations == 1 && observed.deallocations == 1,
            "C++ heap probe did not observe deliberate new and delete");
}

void lifecycleReleasesCppAllocations(const Factory& factory, const ClassInfo& info) {
    // Keep one-time module/SDK initialization outside the measured cycles.
    { Instance warmup(factory, info); }
    for (int32 cycle = 0; cycle < 4; ++cycle) {
        cpp_heap_probe::LifecycleCapture capture;
        // Construction initializes, activates, and starts processing; destruction
        // stops, deactivates, terminates, and releases all acquired interfaces.
        // SDK dependency-map buckets remain owned by the module until exit.
        // Their eventual frees must balance too; no cache allowance is applied.
        { Instance instance(factory, info); }
    }
}

enum class LifecycleMode { None, Instance, ReleasedControl, RetainedControl };
constexpr const char* kLifecycleCase = "repeated_instance_lifecycle_releases_cpp_allocations";
constexpr const char* kReleasedControl = "cpp_lifecycle_probe_releases_late_allocation_control";
constexpr const char* kRetainedControl = "cpp_lifecycle_probe_retained_allocation_control";

LifecycleMode lifecycleMode(const char* name) noexcept {
    if (!name) return LifecycleMode::None;
    if (std::strcmp(name, kLifecycleCase) == 0) return LifecycleMode::Instance;
    if (std::strcmp(name, kReleasedControl) == 0) return LifecycleMode::ReleasedControl;
    if (std::strcmp(name, kRetainedControl) == 0) return LifecycleMode::RetainedControl;
    return LifecycleMode::None;
}

const char* lifecycleCaseName(LifecycleMode mode) noexcept {
    if (mode == LifecycleMode::Instance) return kLifecycleCase;
    if (mode == LifecycleMode::ReleasedControl) return kReleasedControl;
    return kRetainedControl;
}

void lifecycleControl(bool releaseAtExit) {
    if (releaseAtExit)
        require(std::atexit(cpp_heap_probe::releaseLifecycleControl) == 0,
                "late-release control registration failed");
    using Allocate = void* (*)(std::size_t);
    Allocate volatile allocate = static_cast<Allocate>(&::operator new);
    cpp_heap_probe::LifecycleCapture capture;
    cpp_heap_probe::lifecycleControlMemory = allocate(64);
    // Both controls retain the pointer beyond capture. Only the positive one
    // registers its later release, so the negative control must exit with 3.
}

void completeLifecycleCase() {
    cpp_heap_probe::lifecycleComplete = true;
    std::cout << "PENDING " << cpp_heap_probe::lifecycleName
              << ": verification follows module destruction" << std::endl;
    cpp_heap_probe::prepareForLifecycleExit();
}
#endif
} // namespace

int main(int argc, char** argv) {
    if (argc < 2 || argc > 3) {
        std::cerr << "Usage: " << argv[0] << " /path/to/SHELLOOP.vst3 [case-name]\n";
        return 2;
    }
#if defined(__linux__)
    const auto lifecycle = lifecycleMode(argc == 3 ? argv[2] : nullptr);
    if (lifecycle != LifecycleMode::None &&
        !cpp_heap_probe::registerLifecycleVerification(lifecycleCaseName(lifecycle))) {
        std::cerr << "VST3 lifecycle setup failed: exit verification registration failed\n";
        return 2;
    }
#endif
    try {
#if defined(__linux__)
        // Lifecycle cases run as separate filtered processes. Controls do not
        // need a module; their first argument is only a CLI placeholder.
        if (lifecycle == LifecycleMode::ReleasedControl ||
            lifecycle == LifecycleMode::RetainedControl) {
            std::cout << "RUN " << lifecycleCaseName(lifecycle) << std::endl;
            lifecycleControl(lifecycle == LifecycleMode::ReleasedControl);
            completeLifecycleCase();
            return 0;
        }
#endif
        // The SDK HostApplication uses no-op reference counting. Keep it on
        // the stack, alive until all later-created modules and instances die.
        Vst::HostApplication host;
        Vst::PluginContextFactory::instance().setPluginContext(&host);
        std::string error;
        auto module = VST3::Hosting::Module::create(argv[1], error);
        require(module != nullptr, "module load failed: " + error);
        const auto& factory = module->getFactory();
        factory.setHostContext(&host);
        const auto classes = factory.classInfos();
        const auto found = std::find_if(classes.begin(), classes.end(), [](const ClassInfo& info) {
            return info.category() == kVstAudioEffectClass && info.name() == "SHELLOOP";
        });
        require(found != classes.end(), "SHELLOOP audio component not found in the module");
#if defined(__linux__)
        if (lifecycle == LifecycleMode::Instance) {
            std::cout << "RUN " << kLifecycleCase << std::endl;
            lifecycleReleasesCppAllocations(factory, *found);
            Vst::PluginContextFactory::instance().setPluginContext(nullptr);
            completeLifecycleCase();
            return 0;
        }
#endif
        struct Test {
            const char* name;
            void (*run)(const Factory&, const ClassInfo&);
        };
        const Test tests[]{
#if defined(__linux__)
            {"cpp_heap_probe_detects_deliberate_new_and_delete", cppHeapPositiveControl},
#endif
            {"multiple_attack_points_match_split_blocks", multipleAttackPoints},
            {"multiple_release_points_match_split_blocks", multipleReleasePoints},
            {"multiple_cc64_points_match_split_blocks", multipleSustainPoints},
            {"same_frame_attack_precedes_note_on", sameFrameAttack},
            {"same_frame_release_precedes_note_off", sameFrameRelease},
            {"same_frame_cc64_precedes_note_off", sameFrameSustain},
            {"near_maximum_cc64_matches_known_good_pedal", nearMaximumSustainControl},
            {"maximum_cc64_matches_near_maximum_pedal", maximumSustain},
            {"ordinary_stepped_parameters_cover_every_public_position", steppedParameterPositions},
            {"octave_midpoint_matches_unautomated_default_pitch", octaveMidpointPreservesPitch},
            {"exact_event_capacity_preserves_audio", exactCapacity},
            {"event_overflow_is_silent_atomic_and_recoverable", rejectedOverflowIsAtomic},
            {"more_than_32_notes_release_without_hanging", moreThan32Notes},
            {"negative_parameter_queue_count_is_silent_and_atomic", negativeQueueCount},
            {"null_parameter_queue_is_silent_and_atomic", nullQueue},
            {"negative_parameter_point_count_is_silent_and_atomic", negativePointCount},
        };
#if !defined(__linux__)
        std::cout << "C++ heap interception is Linux-only; running functional tests on this platform\n";
#endif
        int failed = 0;
        std::size_t executed = 0;
        for (const auto& test : tests) {
            if (argc == 3 && std::string(argv[2]) != test.name) continue;
            ++executed;
            // Flush before invoking the module, so even an unfixed native
            // crash identifies its case. A single case can be selected above.
            std::cout << "RUN " << test.name << std::endl;
            try {
                test.run(factory, *found);
                std::cout << "PASS " << test.name << std::endl;
            } catch (const std::exception& failure) {
                ++failed;
                std::cerr << "FAIL " << test.name << ": " << failure.what() << '\n';
            }
        }
        require(executed > 0, "unknown test case");
        std::cout << "VST3 automation: " << executed - failed << " passed, " << failed
                  << " failed\n";
        Vst::PluginContextFactory::instance().setPluginContext(nullptr);
        return failed == 0 ? 0 : 1;
    } catch (const std::exception& failure) {
        std::cerr << "VST3 host setup failed: " << failure.what() << '\n';
        Vst::PluginContextFactory::instance().setPluginContext(nullptr);
#if defined(__linux__)
        if (lifecycle != LifecycleMode::None) cpp_heap_probe::prepareForLifecycleExit();
#endif
        return 2;
    }
}
