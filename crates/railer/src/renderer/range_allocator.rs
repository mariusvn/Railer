//! Shares a large buffer between meshes that come and go.

use std::collections::BTreeMap;
use std::ops::Range;

pub struct RangeAllocator {
    /// Starts and ends. Two of them never touch.
    free_ranges: BTreeMap<u32, u32>,
}

impl RangeAllocator {
    pub fn new(capacity: u32) -> Self {
        Self {
            free_ranges: BTreeMap::from([(0, capacity)]),
        }
    }

    /// In as many pieces as it may be.
    pub fn free_length(&self) -> u32 {
        self.free_ranges
            .iter()
            .map(|(start, end)| end - start)
            .sum()
    }

    /// The first place that is large enough, if any.
    pub fn allocate(&mut self, length: u32) -> Option<Range<u32>> {
        let (start, free_end) = self
            .free_ranges
            .iter()
            .map(|(&start, &end)| (start, end))
            .find(|(start, end)| end - start >= length)?;
        let end = start + length;
        self.free_ranges.remove(&start);
        if end < free_end {
            self.free_ranges.insert(end, free_end);
        }
        Some(start..end)
    }

    /// Of a range given by `allocate`.
    pub fn release(&mut self, range: Range<u32>) {
        let Range { mut start, mut end } = range;
        if let Some(next_end) = self.free_ranges.remove(&end) {
            end = next_end;
        }
        if let Some((&previous_start, _)) = self
            .free_ranges
            .range(..start)
            .next_back()
            .filter(|(_, previous_end)| **previous_end == start)
        {
            start = previous_start;
        }
        self.free_ranges.insert(start, end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn released_ranges_are_joined_and_used_again() {
        let mut allocator = RangeAllocator::new(100);
        let first = allocator.allocate(30).unwrap();
        let second = allocator.allocate(30).unwrap();
        let third = allocator.allocate(40).unwrap();
        assert_eq!([&first, &second, &third], [&(0..30), &(30..60), &(60..100)]);
        assert_eq!(allocator.allocate(1), None);

        allocator.release(first);
        allocator.release(third);
        assert_eq!(allocator.allocate(41), None);
        assert_eq!(allocator.allocate(40), Some(60..100));
        allocator.release(60..100);
        allocator.release(second);
        assert_eq!(allocator.allocate(100), Some(0..100));
    }
}
