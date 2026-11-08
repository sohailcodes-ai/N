use serde::{Deserialize, Serialize};

/// A bounded, tick-indexed time series of generic samples.
///
/// Samples are appended in tick order. Old samples are evicted from the front
/// when `max_samples` is reached, keeping memory O(1).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeSeries<T> {
    pub samples: Vec<(u64, T)>,
    pub max_samples: usize,
}

impl<T> Default for TimeSeries<T> {
    fn default() -> Self {
        Self {
            samples: Vec::new(),
            max_samples: 10_000,
        }
    }
}

impl<T> TimeSeries<T> {
    pub fn new(max_samples: usize) -> Self {
        Self {
            samples: Vec::new(),
            max_samples,
        }
    }

    pub fn push(&mut self, tick: u64, value: T) {
        if self.samples.len() >= self.max_samples {
            self.samples.remove(0);
        }
        self.samples.push((tick, value));
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn first(&self) -> Option<(u64, &T)> {
        self.samples.first().map(|(t, v)| (*t, v))
    }

    pub fn last(&self) -> Option<(u64, &T)> {
        self.samples.last().map(|(t, v)| (*t, v))
    }

    /// Values within a closed tick interval [from, to].
    pub fn range(&self, from: u64, to: u64) -> Vec<(u64, &T)> {
        self.samples
            .iter()
            .filter(|(t, _)| *t >= from && *t <= to)
            .map(|(t, v)| (*t, v))
            .collect()
    }

    /// Clear all samples.
    pub fn clear(&mut self) {
        self.samples.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_keeps_tick_order() {
        let mut ts = TimeSeries::new(10);
        ts.push(100, "a");
        ts.push(50, "b");
        assert_eq!(ts.first(), Some((100, &"a")));
        assert_eq!(ts.last(), Some((50, &"b")));
    }

    #[test]
    fn range_filters_by_tick() {
        let mut ts = TimeSeries::new(10);
        ts.push(10, 1);
        ts.push(20, 2);
        ts.push(30, 3);
        let r: Vec<(u64, &i32)> = ts.range(15, 25);
        assert_eq!(r, vec![(20, &2)]);
    }

    #[test]
    fn evicts_old_samples_when_full() {
        let mut ts = TimeSeries::new(3);
        ts.push(1, 1);
        ts.push(2, 2);
        ts.push(3, 3);
        ts.push(4, 4);
        assert_eq!(ts.len(), 3);
        assert_eq!(ts.first(), Some((2, &2)));
        assert_eq!(ts.last(), Some((4, &4)));
    }
}
