#[cfg(feature = "ui")]
pub(crate) type Task = dioxus::core::Task;

#[cfg(not(feature = "ui"))]
pub(crate) struct Task(tokio::task::AbortHandle);

#[cfg(not(feature = "ui"))]
impl Task {
    pub(crate) fn cancel(self) {
        self.0.abort();
    }
}

#[cfg(feature = "ui")]
pub fn spawn(future: impl std::future::Future<Output = ()> + 'static) -> Task {
    let task = dioxus::prelude::spawn(future);
    #[cfg(target_os = "android")]
    crate::platform::window().keep_alive_task(task);
    task
}

#[cfg(not(feature = "ui"))]
pub fn spawn(future: impl std::future::Future<Output = ()> + 'static) -> Task {
    Task(tokio::task::spawn_local(future).abort_handle())
}
