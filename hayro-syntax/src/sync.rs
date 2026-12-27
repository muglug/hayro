#[cfg(feature = "std")]
pub(crate) use std::collections::HashMap;

#[cfg(not(feature = "std"))]
pub(crate) use alloc::collections::BTreeMap as HashMap;

#[cfg(feature = "std")]
pub(crate) use rustc_hash::{FxHashMap, FxHashSet};

#[cfg(not(feature = "std"))]
pub(crate) use alloc::collections::BTreeMap as FxHashMap;

#[cfg(not(feature = "std"))]
pub(crate) use alloc::collections::BTreeSet as FxHashSet;

// Keep in sync with the implementation in `page`.
#[cfg(feature = "std")]
pub(crate) use std::sync::Arc;

#[cfg(not(feature = "std"))]
pub(crate) use alloc::rc::Rc as Arc;

#[cfg(feature = "std")]
pub(crate) use std::sync::OnceLock;

#[cfg(not(feature = "std"))]
pub(crate) use core::cell::OnceCell as OnceLock;

#[derive(Debug, Default)]
pub(crate) struct Counter(
    #[cfg(feature = "std")] core::sync::atomic::AtomicUsize,
    #[cfg(not(feature = "std"))] core::cell::Cell<usize>,
);

impl Counter {
    pub(crate) fn add_within(&self, len: usize, max: usize) -> bool {
        #[cfg(feature = "std")]
        {
            use core::sync::atomic::Ordering;

            let mut count = self.0.load(Ordering::Relaxed);

            loop {
                let Some(new) = count.checked_add(len).filter(|new| *new <= max) else {
                    return false;
                };

                match self
                    .0
                    .compare_exchange_weak(count, new, Ordering::Relaxed, Ordering::Relaxed)
                {
                    Ok(_) => return true,
                    Err(current) => count = current,
                }
            }
        }

        #[cfg(not(feature = "std"))]
        {
            let count = self.0.get().checked_add(len).filter(|count| *count <= max);
            count.inspect(|count| self.0.set(*count)).is_some()
        }
    }

    pub(crate) fn sub(&self, len: usize) {
        #[cfg(feature = "std")]
        self.0.fetch_sub(len, core::sync::atomic::Ordering::Relaxed);

        #[cfg(not(feature = "std"))]
        self.0.set(self.0.get() - len);
    }

    pub(crate) fn reset(&self) {
        #[cfg(feature = "std")]
        self.0.store(0, core::sync::atomic::Ordering::Relaxed);

        #[cfg(not(feature = "std"))]
        self.0.set(0);
    }
}
