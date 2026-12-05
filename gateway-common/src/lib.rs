//! Runtime pieces both ends of a gateway connection use. Wire types live in
//! `discordia-protocol`; this holds what needs tokio or iroh, so the client
//! core can share it without depending on the server (#450).

pub mod coordination;
pub mod host;
pub mod watchdog;

pub use coordination::Coordination;
