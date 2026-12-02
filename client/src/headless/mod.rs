//! Front-end-free runtimes for the client's logic, for a native front end (#566).

pub(crate) mod account;
#[cfg(target_os = "android")]
pub(crate) mod android;
pub(crate) mod session;
#[cfg(test)]
pub(crate) mod tests;
