//! Shared test helpers: the observation-region sanity check.

/// True when `o` sets no bit outside the world region (bits `0..447`).
pub fn world_region_ok(o: &dianoia_core::bits::Obs) -> bool {
    o.words[7] == 0 && o.popcount() as usize <= dianoia_core::bits::WORLD_BITS
}
