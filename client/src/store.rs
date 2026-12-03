#[cfg(feature = "ui")]
pub(crate) type Store<T> = dioxus::prelude::Signal<T>;

#[cfg(feature = "ui")]
pub(crate) mod prelude {
    pub(crate) use dioxus::prelude::{ReadableExt, WritableExt};
}

#[cfg(not(feature = "ui"))]
pub(crate) use headless::{Store, StoreMut, StoreOwner, StoreRef};

#[cfg(not(feature = "ui"))]
pub(crate) mod prelude {}

#[cfg(not(feature = "ui"))]
mod headless {
    use std::cell::{Ref, RefMut};
    use std::marker::PhantomData;
    use std::ops::{Deref, DerefMut};

    use generational_box::{GenerationalBox, GenerationalRef, GenerationalRefMut, Owner};
    use tokio::sync::watch;

    pub(crate) struct Store<T: 'static> {
        value: GenerationalBox<T>,
        changes: GenerationalBox<watch::Sender<u64>>,
    }

    impl<T> Clone for Store<T> {
        fn clone(&self) -> Self {
            *self
        }
    }

    impl<T> Copy for Store<T> {}

    impl<T> PartialEq for Store<T> {
        fn eq(&self, other: &Self) -> bool {
            self.value.ptr_eq(&other.value)
        }
    }

    pub(crate) struct StoreOwner(#[allow(dead_code)] Owner);

    pub(crate) struct StoreRef<'a, T: 'static> {
        guard: GenerationalRef<Ref<'static, T>>,
        _borrow: PhantomData<&'a ()>,
    }

    impl<T> Deref for StoreRef<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            &self.guard
        }
    }

    pub(crate) struct StoreMut<'a, T: 'static> {
        guard: Option<GenerationalRefMut<RefMut<'static, T>>>,
        changes: GenerationalBox<watch::Sender<u64>>,
        _borrow: PhantomData<&'a mut ()>,
    }

    impl<T> Deref for StoreMut<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            self.guard.as_ref().expect("held until drop")
        }
    }

    impl<T> DerefMut for StoreMut<'_, T> {
        fn deref_mut(&mut self) -> &mut T {
            self.guard.as_mut().expect("held until drop")
        }
    }

    impl<T> Drop for StoreMut<'_, T> {
        fn drop(&mut self) {
            // Released first, so a watcher woken by the bump can read at once.
            drop(self.guard.take());
            if let Ok(changes) = self.changes.try_read() {
                changes.send_modify(|n| *n = n.wrapping_add(1));
            }
        }
    }

    impl<T: 'static> Store<T> {
        #[track_caller]
        pub(crate) fn new(value: T) -> (Self, StoreOwner) {
            let owner = Owner::default();
            let (changes, _) = watch::channel(0);
            let store = Self {
                value: owner.insert(value),
                changes: owner.insert(changes),
            };
            (store, StoreOwner(owner))
        }

        #[track_caller]
        pub(crate) fn read(&self) -> StoreRef<'_, T> {
            StoreRef {
                guard: self.value.read(),
                _borrow: PhantomData,
            }
        }

        #[track_caller]
        pub(crate) fn peek(&self) -> StoreRef<'_, T> {
            self.read()
        }

        #[track_caller]
        pub(crate) fn write(&mut self) -> StoreMut<'_, T> {
            StoreMut {
                guard: Some(self.value.write()),
                changes: self.changes,
                _borrow: PhantomData,
            }
        }

        #[track_caller]
        pub(crate) fn set(&mut self, value: T) {
            *self.write() = value;
        }

        #[track_caller]
        pub(crate) fn changes(&self) -> watch::Receiver<u64> {
            self.changes.read().subscribe()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::Store;
        use std::panic::AssertUnwindSafe;

        #[test]
        fn reads_writes_peeks_and_sets() {
            let (mut store, _owner) = Store::new(vec![1]);
            store.write().push(2);
            assert_eq!(*store.read(), [1, 2]);
            assert_eq!(*store.peek(), [1, 2]);
            store.set(vec![3]);
            assert_eq!(*store.read(), [3]);
            let copy = store;
            assert_eq!(*copy.read(), [3]);
            assert!(copy == store);
        }

        #[test]
        fn every_write_bumps_the_change_counter_and_reads_do_not() {
            let (mut store, _owner) = Store::new(0u32);
            let changes = store.changes();
            assert_eq!(*changes.borrow(), 0);
            let _ = *store.read();
            let _ = *store.peek();
            assert!(!changes.has_changed().unwrap());
            *store.write() += 1;
            assert_eq!(*changes.borrow(), 1);
            store.set(5);
            assert_eq!(*changes.borrow(), 2);
            assert!(changes.has_changed().unwrap());
        }

        #[test]
        #[should_panic]
        fn a_write_while_reading_panics() {
            let (store, _owner) = Store::new(0u32);
            let _read = store.read();
            let mut other = store;
            *other.write() = 1;
        }

        #[test]
        #[should_panic]
        fn a_read_after_the_owner_drops_panics() {
            let (store, owner) = Store::new(String::from("gone"));
            drop(owner);
            let _ = store.read().len();
        }

        #[test]
        fn a_use_after_the_owner_drops_is_an_error_not_a_value() {
            let (mut store, owner) = Store::new(1u8);
            drop(owner);
            let read = std::panic::catch_unwind(AssertUnwindSafe(|| *store.read()));
            assert!(read.is_err());
            let write = std::panic::catch_unwind(AssertUnwindSafe(|| store.set(2)));
            assert!(write.is_err());
        }
    }
}
