use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use super::Renderer;

pub struct PassStamps {
    queries: wgpu::QuerySet,
    count: u32,
    next: AtomicU32,
}

impl PassStamps {
    pub fn new(device: &wgpu::Device, count: u32) -> PassStamps {
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("kelvin stamps"), ty: wgpu::QueryType::Timestamp, count });
        PassStamps { queries, count, next: AtomicU32::new(0) }
    }

    pub fn queries(&self) -> &wgpu::QuerySet {
        &self.queries
    }

    pub fn pair(&self) -> Option<u32> {
        let at = self.next.fetch_add(2, Ordering::Relaxed);
        (at + 2 <= self.count).then_some(at)
    }

    pub fn used(&self) -> u32 {
        self.next.load(Ordering::Relaxed)
    }

    pub fn restart(&self) {
        self.next.store(0, Ordering::Relaxed);
    }
}

pub fn stamp_span(ticks: &[u64], after: u64, until: u64, longest: u64) -> Option<(u64, u64)> {
    ticks
        .chunks_exact(2)
        .filter(|p| p[0] > after && p[1] >= p[0] && p[1] <= until && p[1] - p[0] <= longest && p[1] != u64::MAX)
        .map(|p| (p[0], p[1]))
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

impl Renderer {
    pub fn stamp_passes(&mut self, stamps: Option<Arc<PassStamps>>) {
        self.stamps = stamps;
    }

    pub(super) fn render_stamps(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let stamps = self.stamps.as_deref()?;
        let at = stamps.pair()?;
        Some(wgpu::RenderPassTimestampWrites { query_set: stamps.queries(), beginning_of_pass_write_index: Some(at), end_of_pass_write_index: Some(at + 1) })
    }

    pub(super) fn compute_stamps(&self) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        let stamps = self.stamps.as_deref()?;
        let at = stamps.pair()?;
        Some(wgpu::ComputePassTimestampWrites { query_set: stamps.queries(), beginning_of_pass_write_index: Some(at), end_of_pass_write_index: Some(at + 1) })
    }
}

#[cfg(test)]
mod tests {
    use super::stamp_span;

    #[test]
    fn a_span_covers_overlapping_passes_and_leaves_out_pairs_no_pass_of_this_frame_wrote() {
        let ticks = [50, 60, 200, 260, 210, 240, 0, 0, 300, u64::MAX, 400, 390, 250, 280];
        assert_eq!(stamp_span(&ticks, 100, u64::MAX, 1_000), Some((200, 280)));
        assert_eq!(stamp_span(&ticks, 0, u64::MAX, 1_000), Some((50, 280)));
        assert_eq!(stamp_span(&ticks, 280, u64::MAX, 1_000), None);
        assert_eq!(stamp_span(&[], 0, u64::MAX, 1_000), None);
    }

    #[test]
    fn a_span_leaves_out_a_pair_past_the_bound_or_longer_than_a_pass_can_be() {
        let ticks = [200, 260, 210, 1 << 60, 1 << 61, (1 << 61) + 5];
        assert_eq!(stamp_span(&ticks, 100, 10_000, 1_000), Some((200, 260)));
        assert_eq!(stamp_span(&ticks, 100, u64::MAX, 1_000), Some((200, (1 << 61) + 5)));
        assert_eq!(stamp_span(&ticks[..4], 100, u64::MAX, 1_000), Some((200, 260)));
    }
}
