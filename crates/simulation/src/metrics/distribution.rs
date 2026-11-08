use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Distribution summary statistics for a set of values.
///
/// Computed deterministically: values are sorted before aggregation so the
/// result does not depend on iteration order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Distribution {
    pub count: usize,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub median: f64,
    pub sum: f64,
}

impl Distribution {
    pub fn from_values(values: &[f64]) -> Option<Self> {
        if values.is_empty() {
            return None;
        }
        let mut sorted = values.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let count = sorted.len();
        let sum: f64 = sorted.iter().sum();
        let mean = sum / count as f64;
        let median = if count % 2 == 1 {
            sorted[count / 2]
        } else {
            (sorted[count / 2 - 1] + sorted[count / 2]) / 2.0
        };
        Some(Self {
            count,
            min: sorted[0],
            max: sorted[count - 1],
            mean,
            median,
            sum,
        })
    }

    pub fn empty() -> Self {
        Self {
            count: 0,
            min: 0.0,
            max: 0.0,
            mean: 0.0,
            median: 0.0,
            sum: 0.0,
        }
    }
}

/// One bucket of a histogram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistogramBucket {
    pub label: String,
    pub lower: f64,
    pub upper: f64,
    pub count: usize,
}

/// Bucket values into fixed-width buckets.
///
/// Buckets are given as `(lower, upper)` pairs where `lower` is inclusive and
/// `upper` is exclusive, except the final bucket which is inclusive on both
/// ends. Values below the first lower bound or above the last upper bound are
/// counted in the nearest edge bucket.
pub fn histogram(
    values: &[f64],
    buckets: &[(f64, f64)],
    labels: Option<&[String]>,
) -> Vec<HistogramBucket> {
    let mut counts = vec![0usize; buckets.len()];
    let last = buckets.len() - 1;
    for &v in values {
        let mut placed = false;
        for (i, (lo, hi)) in buckets.iter().enumerate() {
            if i == last {
                if v >= *lo {
                    counts[i] += 1;
                    placed = true;
                }
            } else if v >= *lo && v < *hi {
                counts[i] += 1;
                placed = true;
            }
        }
        if !placed && v < buckets[0].0 {
            counts[0] += 1;
        }
    }
    buckets
        .iter()
        .zip(counts.into_iter())
        .enumerate()
        .map(|(i, ((lo, hi), count))| {
            let label = labels
                .and_then(|l| l.get(i).cloned())
                .unwrap_or_else(|| format!("{:.0}–{:.0}", lo, hi));
            HistogramBucket {
                label,
                lower: *lo,
                upper: *hi,
                count,
            }
        })
        .collect()
}

/// Gini coefficient of a set of values.
///
/// Returns 0.0 for perfect equality (all values identical or empty), and
/// approaches 1.0 as inequality grows. All-negative or zero-sum inputs yield
/// 0.0 to avoid undefined division.
pub fn gini(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len() as f64;
    let sum: f64 = sorted.iter().sum();
    if sum <= 0.0 {
        return 0.0;
    }
    let mut gini_sum: f64 = 0.0;
    for (i, &v) in sorted.iter().enumerate() {
        gini_sum += (2.0 * (i as f64 + 1.0) - n - 1.0) * v;
    }
    let gini = gini_sum / (n * sum);
    gini.clamp(0.0, 1.0)
}

/// Aggregate intent/reason counts into a sorted, deterministic vector.
pub fn sorted_counts<K: Ord + Clone>(counts: &HashMap<K, u64>) -> Vec<(K, u64)> {
    let mut entries: Vec<(K, u64)> = counts.iter().map(|(k, v)| (k.clone(), *v)).collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distribution_from_values() {
        let d = Distribution::from_values(&[1.0, 2.0, 3.0, 4.0, 5.0]).unwrap();
        assert_eq!(d.count, 5);
        assert_eq!(d.min, 1.0);
        assert_eq!(d.max, 5.0);
        assert!((d.mean - 3.0).abs() < f64::EPSILON);
        assert!((d.median - 3.0).abs() < f64::EPSILON);
        assert!((d.sum - 15.0).abs() < f64::EPSILON);
    }

    #[test]
    fn distribution_even_count_median() {
        let d = Distribution::from_values(&[1.0, 2.0, 3.0, 4.0]).unwrap();
        assert!((d.median - 2.5).abs() < f64::EPSILON);
    }

    #[test]
    fn distribution_empty_is_none() {
        assert!(Distribution::from_values(&[]).is_none());
    }

    #[test]
    fn gini_identical_wealth_is_zero() {
        assert!((gini(&[100.0, 100.0, 100.0]) - 0.0).abs() < f64::EPSILON);
        assert!((gini(&[0.0, 0.0]) - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn gini_empty_is_zero() {
        assert_eq!(gini(&[]), 0.0);
    }

    #[test]
    fn gini_maximal_inequality() {
        // One agent has everything, others have nothing.
        let g = gini(&[1000.0, 0.0, 0.0, 0.0]);
        assert!(g > 0.7, "high inequality should produce large gini: {}", g);
        assert!(g <= 1.0);
    }

    #[test]
    fn gini_order_invariant() {
        let a = gini(&[10.0, 1.0, 100.0, 5.0]);
        let b = gini(&[100.0, 5.0, 10.0, 1.0]);
        assert!((a - b).abs() < f64::EPSILON);
    }

    #[test]
    fn histogram_counts_correctly() {
        let values = [1.0, 5.0, 15.0, 25.0, 95.0, 150.0];
        let buckets = [(0.0, 50.0), (50.0, 100.0), (100.0, f64::INFINITY)];
        let hist = histogram(&values, &buckets, None);
        assert_eq!(hist.len(), 3);
        assert_eq!(hist[0].count, 4); // 1, 5, 15, 25
        assert_eq!(hist[1].count, 1); // 95
        assert_eq!(hist[2].count, 1); // 150
    }

    #[test]
    fn sorted_counts_is_deterministic() {
        let mut m = HashMap::new();
        m.insert("b".to_string(), 2);
        m.insert("a".to_string(), 1);
        let v = sorted_counts(&m);
        assert_eq!(v, vec![("a".to_string(), 1), ("b".to_string(), 2)]);
    }
}
