//! Bounded cache of fixed-size native magnifier controls.
//!
//! Resizing an existing magnifier has caused driver crashes; reuse a recent size
//! instead and release an old control on the capture thread before the cache grows.

const CAPACITY: usize = 2;

/// Reuse a recently requested size. If creation fails, retain the existing cache.
pub fn get_or_insert<T, K: PartialEq>(
    entries: &mut Vec<T>,
    key: K,
    key_of: impl Fn(&T) -> K,
    create: impl FnOnce() -> Option<T>,
) -> Option<&T> {
    let entry = if let Some(index) = entries.iter().position(|entry| key_of(entry) == key) {
        entries.remove(index)
    } else {
        let entry = create()?;
        if entries.len() >= CAPACITY {
            // Entries (and native handles) are owned by this thread.
            entries.remove(0);
        }
        entry
    };
    entries.push(entry);
    entries.last()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    struct Lens {
        side: i32,
        destroyed: Rc<RefCell<Vec<i32>>>,
    }
    impl Drop for Lens {
        fn drop(&mut self) {
            self.destroyed.borrow_mut().push(self.side);
        }
    }

    #[test]
    fn recent_sizes_are_reused_and_the_oldest_is_released() {
        let destroyed = Rc::new(RefCell::new(Vec::new()));
        let mut entries = Vec::new();
        for side in [256, 512, 256, 768, 256, 1024] {
            assert_eq!(
                get_or_insert(&mut entries, side, |l: &Lens| l.side, || Some(Lens { side, destroyed: destroyed.clone() })).unwrap().side,
                side
            );
            assert!(entries.len() <= CAPACITY);
        }
        assert_eq!(*destroyed.borrow(), vec![512, 768]);
        assert_eq!(entries.iter().map(|l| l.side).collect::<Vec<_>>(), vec![256, 1024]);
    }

    #[test]
    fn failure_does_not_evict_a_working_control() {
        let mut entries = vec![256, 512];
        assert_eq!(get_or_insert(&mut entries, 768, |x| *x, || None), None);
        assert_eq!(entries, [256, 512]);
        assert_eq!(get_or_insert(&mut entries, 256, |x| *x, || panic!("must reuse")), Some(&256));
        assert_eq!(entries, [512, 256]);
    }
}
