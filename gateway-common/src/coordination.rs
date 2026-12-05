//! How a QUIC endpoint finds a peer it cannot reach directly.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Coordination {
    None,
    Relay(String),
}

impl Coordination {
    pub fn is_coordinated(&self) -> bool {
        matches!(self, Coordination::Relay(_))
    }

    pub fn relay_mode(&self) -> Result<iroh::RelayMode, String> {
        match self {
            Coordination::None => Ok(iroh::RelayMode::Disabled),
            Coordination::Relay(url) => {
                let url: iroh::RelayUrl = url
                    .parse()
                    .map_err(|e| format!("bad relay url {url}: {e}"))?;
                Ok(iroh::RelayMode::Custom(iroh::RelayMap::from_iter([url])))
            }
        }
    }
}
