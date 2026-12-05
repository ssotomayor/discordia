//! What a host's own client is told about the server it runs: how each
//! connection reached it, and what became of its rendezvous listing.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GatewayRoute {
    Ipv4,
    Ipv6,
    Relay,
    Local,
    Unknown,
}

impl GatewayRoute {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ipv4 => "Direct · IPv4",
            Self::Ipv6 => "Direct · IPv6",
            Self::Relay => "Relay",
            Self::Local => "Local / proxy",
            Self::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostConnection {
    pub id: u64,
    pub pubkey: String,
    pub name: String,
    pub route: GatewayRoute,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostUpdate {
    Lost {
        error: String,
    },
    Restored {
        shortcode: String,
    },
    /// Final: the key registered the name again elsewhere, so this host stops
    /// re-registering rather than take it back and start a tug of war.
    Superseded,
}
