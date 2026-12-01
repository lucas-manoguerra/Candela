//! Bounded cache for formatted time-axis tick labels.

use std::collections::{HashMap, VecDeque};

use crate::tick_mark_formatter::{TickMarkFormatOptions, TickMarkFormatter, format_tick_mark};
use crate::time::TickMarkWeight;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct LabelCacheKey {
    timestamp_ms: i64,
    weight: TickMarkWeight,
    options: TickMarkFormatOptions,
    formatter_revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickMarkLabelCache {
    capacity: usize,
    entries: HashMap<LabelCacheKey, String>,
    usage: VecDeque<LabelCacheKey>,
}

impl Default for TickMarkLabelCache {
    fn default() -> Self {
        Self::new(50)
    }
}

impl TickMarkLabelCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: HashMap::new(),
            usage: VecDeque::new(),
        }
    }

    pub fn format(
        &mut self,
        timestamp_ms: i64,
        weight: TickMarkWeight,
        options: TickMarkFormatOptions,
        formatter_revision: u64,
        formatter: Option<&dyn TickMarkFormatter>,
    ) -> String {
        if self.capacity == 0 {
            let label = format_tick_mark(timestamp_ms, weight, options, formatter);
            self.entries.clear();
            self.usage.clear();
            return label;
        }

        let key = LabelCacheKey {
            timestamp_ms,
            weight,
            options,
            formatter_revision,
        };
        if self.entries.contains_key(&key) {
            self.usage.retain(|entry| *entry != key);
            self.usage.push_back(key);
            return self.entries.get(&key).expect("cache entry exists").clone();
        }

        let label = format_tick_mark(timestamp_ms, weight, options, formatter);
        if self.entries.len() == self.capacity
            && let Some(oldest) = self.usage.pop_front()
        {
            self.entries.remove(&oldest);
        }
        self.entries.insert(key, label);
        self.usage.push_back(key);
        self.entries
            .get(&key)
            .expect("inserted cache entry")
            .clone()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.usage.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tick_mark_formatter::{TickMarkFormatOptions, TickMarkType};

    struct RevisionFormatter(&'static str);

    impl TickMarkFormatter for RevisionFormatter {
        fn format(&self, _: i64, _: TickMarkType) -> Option<String> {
            Some(self.0.to_owned())
        }
    }

    #[test]
    fn caches_labels_by_time_weight_options_and_formatter_revision() {
        let mut cache = TickMarkLabelCache::default();
        let default = TickMarkFormatOptions::default();
        assert_eq!(
            cache.format(
                0,
                TickMarkWeight::Year,
                default,
                0,
                Some(&RevisionFormatter("A"))
            ),
            "A"
        );
        assert_eq!(
            cache.format(
                0,
                TickMarkWeight::Year,
                default,
                0,
                Some(&RevisionFormatter("B"))
            ),
            "A"
        );
        assert_eq!(
            cache.format(
                0,
                TickMarkWeight::Year,
                default,
                1,
                Some(&RevisionFormatter("B"))
            ),
            "B"
        );
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn format_options_are_part_of_the_cache_key() {
        let mut cache = TickMarkLabelCache::default();
        assert_eq!(
            cache.format(
                3_723_000,
                TickMarkWeight::Second,
                TickMarkFormatOptions {
                    time_visible: true,
                    seconds_visible: false,
                },
                0,
                None
            ),
            "01:02"
        );
        assert_eq!(
            cache.format(
                3_723_000,
                TickMarkWeight::Second,
                TickMarkFormatOptions {
                    time_visible: true,
                    seconds_visible: true,
                },
                0,
                None
            ),
            "01:02:03"
        );
    }

    #[test]
    fn evicts_least_recently_used_entry_at_capacity() {
        let mut cache = TickMarkLabelCache::new(2);
        let options = TickMarkFormatOptions::default();
        cache.format(0, TickMarkWeight::Year, options, 0, None);
        cache.format(1, TickMarkWeight::Year, options, 0, None);
        cache.format(0, TickMarkWeight::Year, options, 0, None);
        cache.format(2, TickMarkWeight::Year, options, 0, None);
        assert_eq!(cache.len(), 2);
        assert_eq!(
            cache.format(0, TickMarkWeight::Year, options, 0, None),
            "1970"
        );
        assert!(!cache.entries.contains_key(&LabelCacheKey {
            timestamp_ms: 1,
            weight: TickMarkWeight::Year,
            options,
            formatter_revision: 0,
        }));
    }

    #[test]
    fn clear_invalidates_all_formatted_labels() {
        let mut cache = TickMarkLabelCache::default();
        cache.format(
            0,
            TickMarkWeight::Year,
            TickMarkFormatOptions::default(),
            0,
            None,
        );
        cache.clear();
        assert!(cache.is_empty());
    }

    #[test]
    fn zero_capacity_formats_without_retaining_entries() {
        let mut cache = TickMarkLabelCache::new(0);
        assert_eq!(
            cache.format(
                0,
                TickMarkWeight::Year,
                TickMarkFormatOptions::default(),
                0,
                None
            ),
            "1970"
        );
        assert!(cache.is_empty());
    }
}
