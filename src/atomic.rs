#[cfg(not(oneshot_loom))]
pub use core::sync::atomic::{AtomicU8, Ordering, fence};
#[cfg(oneshot_loom)]
pub use loom::sync::atomic::{Ordering, fence};

#[cfg(oneshot_loom)]
#[derive(Debug)]
pub struct AtomicU8(loom::sync::atomic::AtomicU8);

#[cfg(oneshot_loom)]
impl AtomicU8 {
    pub fn new(v: u8) -> Self {
        Self(loom::sync::atomic::AtomicU8::new(v))
    }

    pub fn load(&self, order: Ordering) -> u8 {
        crate::loombox::assert_live(self);
        let v = self.0.load(order);
        crate::loombox::assert_live(self);
        v
    }

    pub fn store(&self, val: u8, order: Ordering) {
        crate::loombox::assert_live(self);
        self.0.store(val, order);
        crate::loombox::assert_live(self);
    }

    pub fn swap(&self, val: u8, order: Ordering) -> u8 {
        crate::loombox::assert_live(self);
        let v = self.0.swap(val, order);
        crate::loombox::assert_live(self);
        v
    }

    pub fn fetch_add(&self, val: u8, order: Ordering) -> u8 {
        crate::loombox::assert_live(self);
        let v = self.0.fetch_add(val, order);
        crate::loombox::assert_live(self);
        v
    }

    pub fn fetch_xor(&self, val: u8, order: Ordering) -> u8 {
        crate::loombox::assert_live(self);
        let v = self.0.fetch_xor(val, order);
        crate::loombox::assert_live(self);
        v
    }

    #[cfg(feature = "async")]
    pub fn compare_exchange(
        &self,
        current: u8,
        new: u8,
        success: Ordering,
        failure: Ordering,
    ) -> Result<u8, u8> {
        crate::loombox::assert_live(self);
        let r = self.0.compare_exchange(current, new, success, failure);
        crate::loombox::assert_live(self);
        r
    }
}
