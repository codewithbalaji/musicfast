use std::time::{SystemTime, UNIX_EPOCH};

use crate::store::Repeat;

/// Play order over indices of the playing list.
pub struct Queue {
    order: Vec<usize>,
    pos: usize,
    shuffle: bool,
    repeat: Repeat,
    rng: u64,
    /// One-shot: the next `next_*` returns the current index again (used after removing the current row).
    held: bool,
}

impl Queue {
    pub fn new(len: usize, start: usize, shuffle: bool, repeat: Repeat) -> Self {
        // shortcut: clock-seeded xorshift, not crypto-quality; fine for shuffle.
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        Self::with_seed(len, start, shuffle, repeat, seed)
    }

    pub fn with_seed(len: usize, start: usize, shuffle: bool, repeat: Repeat, seed: u64) -> Self {
        let mut q = Queue {
            order: (0..len).collect(),
            pos: start.min(len.saturating_sub(1)),
            shuffle,
            repeat,
            rng: seed | 1,
            held: false,
        };
        if shuffle && len > 0 {
            q.reshuffle(Some(q.pos));
        }
        q
    }

    pub fn hold(&mut self) {
        self.held = !self.order.is_empty();
    }

    pub fn current(&self) -> Option<usize> {
        self.order.get(self.pos).copied()
    }

    /// Track ended on its own.
    pub fn next_auto(&mut self) -> Option<usize> {
        if std::mem::take(&mut self.held) {
            return self.current();
        }
        if self.repeat == Repeat::One {
            return self.current();
        }
        self.next_manual()
    }

    /// Next button, or skipping a broken file. Repeat One behaves like All.
    pub fn next_manual(&mut self) -> Option<usize> {
        if std::mem::take(&mut self.held) {
            return self.current();
        }
        if self.order.is_empty() {
            return None;
        }
        if self.pos + 1 < self.order.len() {
            self.pos += 1;
        } else if self.repeat == Repeat::Off {
            return None;
        } else if self.shuffle {
            let last = self.order[self.pos];
            self.reshuffle(None);
            if self.order.len() > 1 && self.order[0] == last {
                self.order.swap(0, 1); // no immediate repeat across the wrap
            }
            self.pos = 0;
        } else {
            self.pos = 0;
        }
        self.current()
    }

    pub fn prev(&mut self) -> Option<usize> {
        self.held = false;
        if self.order.is_empty() {
            return None;
        }
        if self.pos > 0 {
            self.pos -= 1;
        } else if self.repeat != Repeat::Off {
            self.pos = self.order.len() - 1;
        }
        self.current()
    }

    /// Keeps the current track playing; it becomes first in the shuffled order.
    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        let cur = self.current();
        if on {
            self.reshuffle(cur.map(|_| self.pos));
        } else if let Some(c) = cur {
            self.order = (0..self.order.len()).collect();
            self.pos = c;
        }
    }

    pub fn set_repeat(&mut self, r: Repeat) {
        self.repeat = r;
    }

    fn rand(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    /// Fisher-Yates; if `first_pos` is given, that entry is moved to the front and kept there.
    fn reshuffle(&mut self, first_pos: Option<usize>) {
        let skip = match first_pos {
            Some(p) => {
                self.order.swap(0, p);
                1
            }
            None => 0,
        };
        for i in (skip + 1..self.order.len()).rev() {
            let j = skip + (self.rand() % (i - skip + 1) as u64) as usize;
            self.order.swap(i, j);
        }
        self.pos = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(len: usize, repeat: Repeat) -> Queue {
        Queue::with_seed(len, 0, false, repeat, 42)
    }

    #[test]
    fn off_ends_with_none() {
        let mut q = q(2, Repeat::Off);
        assert_eq!(q.next_auto(), Some(1));
        assert_eq!(q.next_auto(), None);
        assert_eq!(q.current(), Some(1));
    }

    #[test]
    fn all_wraps() {
        let mut q = q(2, Repeat::All);
        q.next_auto();
        assert_eq!(q.next_auto(), Some(0));
    }

    #[test]
    fn one_repeats_auto_but_manual_advances() {
        let mut q = q(3, Repeat::One);
        assert_eq!(q.next_auto(), Some(0));
        assert_eq!(q.next_manual(), Some(1));
        q.next_manual();
        assert_eq!(q.next_manual(), Some(0)); // wraps like All
        let mut last = Queue::with_seed(3, 2, false, Repeat::One, 1);
        assert_eq!(last.next_auto(), Some(2));
    }

    #[test]
    fn prev_at_start() {
        let mut off = q(3, Repeat::Off);
        assert_eq!(off.prev(), Some(0));
        let mut all = q(3, Repeat::All);
        assert_eq!(all.prev(), Some(2));
    }

    #[test]
    fn shuffle_is_permutation_with_current_first() {
        for seed in 1..20 {
            let q = Queue::with_seed(10, 4, true, Repeat::Off, seed);
            assert_eq!(q.current(), Some(4));
            let mut o = q.order.clone();
            o.sort();
            assert_eq!(o, (0..10).collect::<Vec<_>>());
        }
    }

    #[test]
    fn shuffle_reshuffles_on_wrap_without_immediate_repeat() {
        let mut q = Queue::with_seed(5, 0, true, Repeat::All, 7);
        for _ in 0..4 {
            q.next_auto();
        }
        let last = q.current().unwrap();
        let first = q.next_auto().unwrap();
        assert_ne!(last, first);
        let mut o = q.order.clone();
        o.sort();
        assert_eq!(o, (0..5).collect::<Vec<_>>());
    }

    #[test]
    fn shuffle_off_repeat_reaches_none() {
        let mut q = Queue::with_seed(4, 0, true, Repeat::Off, 5);
        for _ in 0..3 {
            assert!(q.next_auto().is_some());
        }
        assert_eq!(q.next_auto(), None);
    }

    #[test]
    fn toggle_shuffle_keeps_current() {
        let mut q = q(6, Repeat::Off);
        q.next_manual();
        q.next_manual();
        q.set_shuffle(true);
        assert_eq!(q.current(), Some(2));
        q.set_shuffle(false);
        assert_eq!(q.current(), Some(2));
        assert_eq!(q.next_manual(), Some(3));
    }

    #[test]
    fn len_one() {
        let mut off = q(1, Repeat::Off);
        assert_eq!(off.next_auto(), None);
        assert_eq!(off.prev(), Some(0));
        let mut all = q(1, Repeat::All);
        assert_eq!(all.next_auto(), Some(0));
        let mut sh = Queue::with_seed(1, 0, true, Repeat::All, 3);
        assert_eq!(sh.next_manual(), Some(0));
    }

    #[test]
    fn len_zero() {
        for r in [Repeat::Off, Repeat::All, Repeat::One] {
            let mut q = Queue::with_seed(0, 0, true, r, 1);
            assert_eq!(q.current(), None);
            assert_eq!(q.next_auto(), None);
            assert_eq!(q.next_manual(), None);
            assert_eq!(q.prev(), None);
            q.set_shuffle(false);
            assert_eq!(q.current(), None);
        }
    }

    #[test]
    fn hold_makes_next_return_current_once() {
        let at1 = || {
            let mut q = Queue::with_seed(3, 1, false, Repeat::Off, 1);
            q.hold();
            q
        };
        let mut a = at1();
        assert_eq!((a.next_manual(), a.next_manual()), (Some(1), Some(2)));
        let mut b = at1();
        assert_eq!(b.prev(), Some(0));
        assert_eq!(b.next_manual(), Some(1)); // hold was cleared by prev
        let mut c = Queue::with_seed(3, 1, false, Repeat::One, 1);
        c.hold();
        assert_eq!((c.next_auto(), c.next_manual()), (Some(1), Some(2)));
    }
}
