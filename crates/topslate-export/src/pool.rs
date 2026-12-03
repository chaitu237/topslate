//! Frame buffers that are used again instead of allocated for every frame. A 1080p frame is
//! 8.3 MB as drawn and 3.1 MB as sent to the encoder; fresh allocations that size were measured
//! at nearly a million page reclaims in one render.

use std::sync::{Mutex, PoisonError};

pub(crate) struct Pool {
    free: Mutex<Vec<Vec<u8>>>,
    /// How many idle buffers are kept. More than this are let go, so a burst cannot pin memory.
    keep: usize,
}

impl Pool {
    pub fn new(keep: usize) -> Pool {
        Pool {
            free: Mutex::new(Vec::new()),
            keep,
        }
    }

    /// An idle buffer with whatever it held last, or a new empty one.
    pub fn take(&self) -> Vec<u8> {
        self.free
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop()
            .unwrap_or_default()
    }

    pub fn put(&self, buffer: Vec<u8>) {
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        if free.len() < self.keep {
            free.push(buffer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_buffer_that_was_put_back_comes_out_again_with_its_room() {
        let pool = Pool::new(4);
        let mut buffer = Vec::with_capacity(1_000);
        buffer.push(1_u8);
        let address = buffer.as_ptr();
        pool.put(buffer);
        let again = pool.take();
        assert_eq!(again.as_ptr(), address);
        assert!(again.capacity() >= 1_000);
        // Nothing left: a new, empty one.
        assert_eq!(pool.take().capacity(), 0);
    }

    #[test]
    fn only_so_many_idle_buffers_are_kept() {
        let pool = Pool::new(2);
        for _ in 0..5 {
            pool.put(Vec::with_capacity(10));
        }
        assert!(pool.take().capacity() >= 10);
        assert!(pool.take().capacity() >= 10);
        assert_eq!(pool.take().capacity(), 0);
    }
}
