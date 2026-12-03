//! Control-thread accounting for decoded sample buffers retained by playback,
//! queued audio messages, and deferred garbage. Identity follows the shared
//! frame allocation, so several tracks can use one sample without double
//! charging it. Weak references never keep playback alive; dead entries are
//! dropped here before their allocation's bytes become available again.
//!
//! This bounds registered resident assets. A finalizer's incoming DecodedWav
//! remains transient and subject to the resampler's separate per-file limit.

use crate::sample::BYTES_PER_FRAME;
use crate::{SampleAssetBank, SampleAssetId, StereoFrame};
use std::sync::{Arc, Weak};

struct ResidentAllocation {
    frames: Weak<[StereoFrame]>,
    bytes: usize,
}

pub(super) struct ResidentSampleBudget {
    budget_bytes: usize,
    allocations: Vec<ResidentAllocation>,
}

impl ResidentSampleBudget {
    pub(super) fn new(budget_bytes: usize, initial: Option<&SampleAssetBank>) -> Self {
        let mut budget = Self {
            budget_bytes,
            allocations: Vec::new(),
        };
        if let Some(bank) = initial {
            budget.record_bank(bank);
        }
        budget
    }

    /// Record a bank only after its prepared playback has been admitted to
    /// the audio queue. Rejected handoffs do not reserve any project memory.
    pub(super) fn record_bank(&mut self, bank: &SampleAssetBank) {
        for index in 0..bank.len() {
            let Some(asset) = bank.get(SampleAssetId(index as u32)) else {
                continue;
            };
            let frames = Arc::downgrade(&asset.frames);
            if !self
                .allocations
                .iter()
                .any(|allocation| Weak::ptr_eq(&allocation.frames, &frames))
            {
                self.allocations.push(ResidentAllocation {
                    frames,
                    bytes: asset.byte_size(),
                });
            }
        }
    }

    pub(super) fn reclaim_released(&mut self) {
        // An Arc<[T]>'s storage also survives while Weak references exist.
        // Dropping the dead Weak here frees that storage on the control
        // thread before we credit its bytes to a later capture.
        self.allocations
            .retain(|allocation| allocation.frames.strong_count() > 0);
    }

    pub(super) fn used_bytes(&mut self) -> usize {
        self.reclaim_released();
        self.allocations
            .iter()
            .fold(0, |used, allocation| used.saturating_add(allocation.bytes))
    }

    /// Validate the incoming decoded frame count and give its temporary bank
    /// only the project's remaining capacity. This does not reserve bytes:
    /// the control thread admits one capture at a time, and record_bank runs
    /// after successful queue admission while the temporary bank is alive.
    pub(super) fn bank_for_capture(
        &mut self,
        frame_count: usize,
    ) -> Result<SampleAssetBank, String> {
        let used = self.used_bytes();
        let requested = frame_count.saturating_mul(BYTES_PER_FRAME);
        let remaining = self.budget_bytes.saturating_sub(used);
        if requested > remaining {
            return Err(format!(
                "sample memory budget exceeded: requested {requested} bytes, {used} of {} bytes already resident",
                self.budget_bytes
            ));
        }
        Ok(SampleAssetBank::new(remaining))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DecodedWav;

    fn decoded(frames: usize) -> DecodedWav {
        DecodedWav {
            sample_rate: 48_000,
            channels: 2,
            frames: vec![StereoFrame::new(0.25, 0.5); frames],
        }
    }

    fn bank() -> SampleAssetBank {
        let mut bank = SampleAssetBank::new(4 * BYTES_PER_FRAME);
        bank.insert_decoded("sample.wav", decoded(2)).unwrap();
        bank
    }

    #[test]
    fn shared_buffers_count_once_but_separate_decodes_count_individually() {
        let first = bank();
        let mut budget = ResidentSampleBudget::new(8 * BYTES_PER_FRAME, Some(&first));
        let shared = first.clone();
        budget.record_bank(&shared);
        assert_eq!(budget.used_bytes(), 2 * BYTES_PER_FRAME);

        let separate = bank();
        budget.record_bank(&separate);
        assert_eq!(budget.used_bytes(), 4 * BYTES_PER_FRAME);
    }

    #[test]
    fn final_strong_owner_must_release_before_bytes_are_credited() {
        let bank = bank();
        let retained = Arc::clone(&bank.get(SampleAssetId(0)).unwrap().frames);
        let mut budget = ResidentSampleBudget::new(4 * BYTES_PER_FRAME, Some(&bank));
        drop(bank);
        assert_eq!(Arc::strong_count(&retained), 1);
        assert_eq!(budget.used_bytes(), 2 * BYTES_PER_FRAME);
        drop(retained);
        assert_eq!(budget.used_bytes(), 0);
        assert!(budget.allocations.is_empty());
    }

    #[test]
    fn capture_admission_reports_current_usage_and_waits_to_record_success() {
        let bank = bank();
        let mut budget = ResidentSampleBudget::new(3 * BYTES_PER_FRAME, Some(&bank));
        let error = budget.bank_for_capture(2).unwrap_err();
        assert!(error.contains("requested 16 bytes"), "{error}");
        assert!(error.contains("16 of 24 bytes already resident"), "{error}");
        assert_eq!(budget.used_bytes(), 2 * BYTES_PER_FRAME);

        let mut incoming = budget.bank_for_capture(1).unwrap();
        assert_eq!(incoming.budget_bytes(), BYTES_PER_FRAME);
        incoming.insert_decoded("new.wav", decoded(1)).unwrap();
        assert_eq!(budget.used_bytes(), 2 * BYTES_PER_FRAME);
        budget.record_bank(&incoming);
        assert_eq!(budget.used_bytes(), 3 * BYTES_PER_FRAME);
    }
}
