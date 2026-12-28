//! Pictures by name, never more than a set number and size of them. What was not looked at for the longest time goes first.
use std::cell::Cell;
use std::collections::HashMap;

struct Item<V> {
    value: V,
    bytes: usize,
    used: Cell<u64>,
}

pub struct Cache<V> {
    all: HashMap<String, Item<V>>,
    weigh: fn(&V) -> usize,
    clock: Cell<u64>,
}

impl<V> Cache<V> {
    /// `weigh`: how many bytes one takes.
    pub fn new(weigh: fn(&V) -> usize) -> Cache<V> {
        Cache { all: HashMap::new(), weigh, clock: Cell::new(0) }
    }
    fn now(&self) -> u64 {
        self.clock.set(self.clock.get() + 1);
        self.clock.get()
    }
    pub fn get(&self, key: &str) -> Option<&V> {
        let i = self.all.get(key)?;
        i.used.set(self.now());
        Some(&i.value)
    }
    pub fn contains_key(&self, key: &str) -> bool {
        self.all.contains_key(key)
    }
    /// Returns the one that was there before.
    pub fn insert(&mut self, key: String, value: V) -> Option<V> {
        let i = Item { bytes: (self.weigh)(&value), value, used: Cell::new(self.now()) };
        self.all.insert(key, i).map(|i| i.value)
    }
    pub fn remove(&mut self, key: &str) -> Option<V> {
        self.all.remove(key).map(|i| i.value)
    }
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.all.retain(|k, _| keep(k));
    }
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.all.keys().map(|k| k.as_str())
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
    pub fn bytes(&self) -> usize {
        self.all.values().map(|i| i.bytes).sum()
    }
    /// Of those that `may` go, keep at most `count` with `bytes` in all.
    pub fn shrink(&mut self, count: usize, bytes: usize, may: impl Fn(&str) -> bool) {
        let mut list: Vec<_> = self.all.iter().filter(|(k, _)| may(k)).map(|(k, i)| (i.used.get(), i.bytes, k)).collect();
        let (mut n, mut sum) = (list.len(), list.iter().map(|l| l.1).sum::<usize>());
        if n <= count && sum <= bytes {
            return;
        }
        list.sort_unstable();
        let mut out = vec![];
        for (_, size, k) in list {
            if n <= count && sum <= bytes {
                break;
            }
            (n, sum) = (n - 1, sum - size);
            out.push(k.clone());
        }
        for k in out {
            self.all.remove(&k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cache(n: usize) -> Cache<Vec<u8>> {
        let mut c = Cache::new(|v: &Vec<u8>| v.len());
        for i in 0..n {
            c.insert(format!("{i}"), vec![0; 10]);
        }
        c
    }
    fn left(c: &Cache<Vec<u8>>) -> Vec<&str> {
        let mut v: Vec<_> = c.keys().collect();
        v.sort_unstable();
        v
    }
    #[test]
    fn keeps_what_was_looked_at_last() {
        let mut c = cache(5);
        assert!(c.get("0").is_some() && c.get("nobody").is_none());
        c.shrink(5, 50, |_| true);
        assert_eq!(c.len(), 5);
        c.shrink(3, 1000, |_| true);
        assert_eq!(left(&c), ["0", "3", "4"]);
        c.shrink(100, 10, |_| true);
        assert_eq!((left(&c), c.bytes()), (vec!["0"], 10));
        c.shrink(100, 0, |_| true);
        assert!(c.is_empty());
    }
    #[test]
    fn some_are_not_to_go() {
        let mut c = cache(4);
        // Neither do they count: they could not make room.
        c.shrink(2, 1000, |k| k != "0");
        assert_eq!(left(&c), ["0", "2", "3"]);
        c.shrink(0, 0, |k| k != "0");
        assert_eq!(left(&c), ["0"]);
    }
    #[test]
    fn never_grows_past_its_limits() {
        let mut c = cache(0);
        for i in 0..2000 {
            c.insert(format!("{i}"), vec![0; i % 97]);
            c.shrink(50, 1000, |_| true);
            assert!(c.len() <= 50 && c.bytes() <= 1000);
            assert!(c.contains_key(&format!("{i}")), "the newest stays");
        }
        // The same name again takes the place of the old one.
        let n = c.len();
        assert!(c.insert("1999".into(), vec![0; 3]).is_some());
        assert_eq!(c.len(), n);
    }
}
