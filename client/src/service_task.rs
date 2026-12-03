#[cfg(feature = "ui")]
pub(crate) type Task = dioxus::core::Task;

#[cfg(not(feature = "ui"))]
pub(crate) use headless::{Owner, Task, cancel_owned, owned_by, running, running_owned};

#[cfg(feature = "ui")]
pub fn spawn(future: impl std::future::Future<Output = ()> + 'static) -> Task {
    let task = dioxus::prelude::spawn(future);
    #[cfg(target_os = "android")]
    crate::platform::window().keep_alive_task(task);
    task
}

#[cfg(not(feature = "ui"))]
pub fn spawn(future: impl std::future::Future<Output = ()> + 'static) -> Task {
    headless::spawn(future)
}

/// Outlives the component that started it: the app's root owns it.
#[cfg(feature = "ui")]
pub fn spawn_forever(future: impl std::future::Future<Output = ()> + 'static) -> Task {
    dioxus::core::spawn_forever(future)
}

/// No component scope to outlive here: the caller's owner (`owned_by`) keeps it.
#[cfg(not(feature = "ui"))]
pub fn spawn_forever(future: impl std::future::Future<Output = ()> + 'static) -> Task {
    headless::spawn(future)
}

#[cfg(not(feature = "ui"))]
mod headless {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::future::Future;

    use tokio::task::AbortHandle;

    // An id, as Dioxus's is, so a `Copy` call stage can hold one.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub(crate) struct Task(u64);

    /// What a Dioxus scope is to its tasks: a task spawned while one runs
    /// belongs to it, and so does everything that task spawns.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub(crate) struct Owner(u64);

    struct Entry {
        handle: AbortHandle,
        owner: Option<Owner>,
    }

    thread_local! {
        static NEXT: Cell<u64> = const { Cell::new(0) };
        static CURRENT: Cell<Option<Owner>> = const { Cell::new(None) };
        static RUNNING: RefCell<HashMap<u64, Entry>> = RefCell::new(HashMap::new());
    }

    fn next_id() -> u64 {
        NEXT.with(|next| {
            let id = next.get();
            next.set(id.wrapping_add(1));
            id
        })
    }

    impl Task {
        pub(crate) fn cancel(self) {
            let handle = RUNNING.with(|running| {
                running
                    .borrow()
                    .get(&self.0)
                    .map(|entry| entry.handle.clone())
            });
            if let Some(handle) = handle {
                handle.abort();
            }
        }
    }

    impl Owner {
        pub(crate) fn new() -> Self {
            Self(next_id())
        }
    }

    struct Finished(u64);

    impl Drop for Finished {
        fn drop(&mut self) {
            let _ = RUNNING.try_with(|running| running.borrow_mut().remove(&self.0));
        }
    }

    fn within<R>(owner: Option<Owner>, f: impl FnOnce() -> R) -> R {
        let outer = CURRENT.replace(owner);
        let result = f();
        CURRENT.set(outer);
        result
    }

    pub(crate) fn owned_by<R>(owner: Owner, f: impl FnOnce() -> R) -> R {
        within(Some(owner), f)
    }

    pub(super) fn spawn(future: impl Future<Output = ()> + 'static) -> Task {
        let id = next_id();
        let owner = CURRENT.get();
        let finished = Finished(id);
        let mut future = Box::pin(future);
        let handle = tokio::task::spawn_local(async move {
            let _finished = finished;
            std::future::poll_fn(|cx| within(owner, || future.as_mut().poll(cx))).await;
        });
        RUNNING.with(|running| {
            running.borrow_mut().insert(
                id,
                Entry {
                    handle: handle.abort_handle(),
                    owner,
                },
            )
        });
        Task(id)
    }

    /// Ends every task `owner` started; each is gone once the runtime drops it.
    pub(crate) fn cancel_owned(owner: Owner) {
        let handles: Vec<AbortHandle> = RUNNING.with(|running| {
            running
                .borrow()
                .values()
                .filter(|entry| entry.owner == Some(owner))
                .map(|entry| entry.handle.clone())
                .collect()
        });
        for handle in handles {
            handle.abort();
        }
    }

    /// Tasks spawned on this thread that the runtime has not dropped yet.
    pub(crate) fn running() -> usize {
        RUNNING.with(|running| running.borrow().len())
    }

    pub(crate) fn running_owned(owner: Owner) -> usize {
        RUNNING.with(|running| {
            running
                .borrow()
                .values()
                .filter(|entry| entry.owner == Some(owner))
                .count()
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn an_owner_ends_what_it_started_and_what_that_started() {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            tokio::task::LocalSet::new().block_on(&runtime, async {
                let owner = Owner::new();
                let other = super::spawn(std::future::pending());
                owned_by(owner, || {
                    super::spawn(async {
                        super::spawn(std::future::pending());
                        std::future::pending::<()>().await;
                    })
                });
                tokio::task::yield_now().await;
                assert_eq!(running_owned(owner), 2);
                cancel_owned(owner);
                for _ in 0..10 {
                    tokio::task::yield_now().await;
                }
                assert_eq!(running_owned(owner), 0);
                assert_eq!(running(), 1);
                other.cancel();
                for _ in 0..10 {
                    tokio::task::yield_now().await;
                }
                assert_eq!(running(), 0);
            });
        }
    }
}
