//! "Where does my data actually go?", answered from this client's seat.
//!
//! Deliberately not a diagram of the system — a diagram of *this session*. The
//! honest answers differ per row (a self-host keeps the database on this disk;
//! a relayed connection hides your address from the host but not from the
//! relay) and a picture that averaged them would be wrong for everybody.
//!
//! Every claim here is one the code can back. Nothing aspirational: if a leg is
//! only encrypted in transit, it says so rather than showing a padlock.

use crate::state::{AppState, Transport};

/// How protected a leg is, in the only three grades worth distinguishing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seal {
    /// Nobody in the middle can read it, including whoever forwards it.
    EndToEnd,
    /// Encrypted on the wire, but an endpoint on the path can read it.
    InTransit,
    /// Not encrypted, because it never leaves this machine.
    Local,
}

impl Seal {
    pub(crate) fn chip(self) -> (&'static str, &'static str) {
        match self {
            Seal::EndToEnd => ("end to end", "var(--success)"),
            Seal::InTransit => ("in transit", "var(--warn)"),
            Seal::Local => ("stays local", "var(--text-muted)"),
        }
    }
}

pub(crate) struct Leg {
    pub(crate) what: &'static str,
    /// Short enough for the box in the picture; `where_to` carries the address.
    pub(crate) node: &'static str,
    pub(crate) where_to: String,
    pub(crate) seal: Seal,
    pub(crate) note: String,
    /// Draws the little cylinder beside this node: the one that holds messages.
    pub(crate) holds_db: bool,
    /// `false` for a row that describes something staying put. It still earns a
    /// card below, but drawing an arrow to it would contradict what it says.
    pub(crate) travels: bool,
    /// A machine the traffic passes *through* on the way. Drawn on the arrow,
    /// because a hop that only appears in prose is a hop nobody reads about.
    pub(crate) via: Option<String>,
}

pub(crate) struct Topology {
    pub(crate) legs: Vec<Leg>,
    pub(crate) db_line: &'static str,
    pub(crate) you: &'static str,
}

/// In a call whose media key is held: its voice leg is end-to-end.
pub(crate) fn voice_sealed(s: &AppState) -> bool {
    s.voice
        .channel_id()
        .is_some_and(|c| s.media_key.held_for(c).is_some())
}

/// Hosting, and listed in the rendezvous's public directory.
pub(crate) fn listed_public(s: &AppState) -> bool {
    s.host_info.as_ref().is_some_and(|h| h.listed_public)
}

pub(crate) fn topology(s: &AppState) -> Topology {
    let snapshot = s;
    let host = snapshot.host_info.clone();
    let transport = snapshot.transport;
    let origin = snapshot.server_origin.clone().unwrap_or_default();
    let rendezvous = snapshot.rendezvous_url.clone();
    let relays: Vec<String> = snapshot.nostr_relays_up.iter().cloned().collect();
    let in_voice = snapshot.voice.channel_id().is_some();
    let voice_sealed = voice_sealed(snapshot);

    let self_hosting = host.is_some();
    let voice_bundled = host.as_ref().map(|h| h.voice_bundled).unwrap_or(false);
    let rendezvous_label = rendezvous
        .as_deref()
        .and_then(|r| crate::protocol::host_origin(r, 443))
        .or_else(|| rendezvous.clone());

    // Only when it is actually carrying the connection. A rendezvous that
    // merely resolved a code is not on the path afterwards, and drawing it
    // there would be the same lie as leaving it out when it is.
    // The pill says only *that* there is a hop. Squeezing a hostname into it
    // truncated the hostname to nothing, and the row below names the machine
    // in full anyway.
    let relay_hop = matches!(transport, Transport::QuicRelayed).then(|| "via relay".to_string());

    let db_line = if self_hosting {
        "On this disk. You are the server, so every message, member and guild row is a file here and nowhere else."
    } else {
        "On the server's disk, not yours. Messages live only in its database (this client holds what it fetched, in memory)."
    };

    let (gateway_where, gateway_seal, gateway_note) = match (self_hosting, transport) {
        (true, _) => (
            "loopback on this machine".to_string(),
            Seal::Local,
            "The gateway is a thread in this process. This leg never reaches a network interface.".to_string(),
        ),
        (false, Transport::Quic) => (
            origin.clone(),
            Seal::EndToEnd,
            "QUIC straight to the host, authenticated by its key. Nobody in between can read it. The host sees your IP address.".to_string(),
        ),
        (false, Transport::QuicRelayed) => (
            origin.clone(),
            Seal::EndToEnd,
            "Carried by the Signpost's relay. It forwards ciphertext and sees only the two keys — but it, not the host, learns your address.".to_string(),
        ),
        (false, Transport::Proxied) => (
            origin.clone(),
            Seal::InTransit,
            "TLS to a proxy in front of the gateway. The proxy's operator — usually the server's — can read this leg. Nobody else on the path can.".to_string(),
        ),
        (false, Transport::Loopback) => (
            origin.clone(),
            Seal::Local,
            "A plain WebSocket to this machine. Allowed only because it is loopback.".to_string(),
        ),
    };

    let mut legs = vec![Leg {
        what: "channels · members",
        node: if self_hosting {
            "Your own server"
        } else {
            "Server"
        },
        where_to: gateway_where,
        seal: gateway_seal,
        note: gateway_note,
        holds_db: true,
        travels: true,
        via: relay_hop.clone(),
    }];

    legs.push(Leg {
        what: "direct messages",
        node: "Nostr relays",
        holds_db: false,
        travels: true,
        via: None,
        where_to: if relays.is_empty() {
            "no relay connected".to_string()
        } else if relays.len() == 1 {
            relays[0].clone()
        } else {
            crate::i18n::text("{0} and {1} more", &[relays[0].clone(), (relays.len() - 1).to_string()])
        },
        seal: Seal::EndToEnd,
        note: "Nostr relays, never the gateway. Sealed to the recipient's key and wrapped again so the relay cannot see who sent it. The relay stores the ciphertext and cannot be made to forget it.".to_string(),
    });

    if in_voice {
        legs.push(Leg {
            what: "voice · screen",
            node: "SFU",
            holds_db: false,
            travels: true,
            via: None,
            where_to: if voice_bundled {
                "an SFU on this machine".to_string()
            } else {
                "the SFU this server uses".to_string()
            },
            seal: if voice_sealed {
                Seal::EndToEnd
            } else {
                Seal::InTransit
            },
            note: if voice_sealed {
                "Frames are encrypted before they leave. The SFU forwards what it cannot decrypt — including one you run yourself.".to_string()
            } else {
                "No media key for this channel yet. Until one arrives the SFU is trusted with the frames.".to_string()
            },
        });
    }

    // The control plane, and only when there is one. It carries no message and
    // no frame — but it learns things, and a panel about where data goes that
    // omits the machine holding your address is not answering the question.
    let listed = listed_public(snapshot);
    if let Some(rz) = rendezvous_label.clone() {
        legs.push(Leg {
            what: "discovery",
            node: "Signpost",
            where_to: rz,
            seal: Seal::InTransit,
            holds_db: false,
            travels: true,
            via: None,
            note: if self_hosting {
                format!(
                    "This machine registered here so a friend can find it by code. It holds your address and your key{}. No message or frame passes through it{}.",
                    if listed {
                        ", and this guild is listed in its public directory"
                    } else {
                        ""
                    },
                    if relay_hop.is_some() {
                        " except while relaying, as above"
                    } else {
                        ""
                    },
                )
            } else {
                "It answered your join code with the host's address, so it knows you asked for that code and it saw your IP. Nothing you say afterwards goes through it unless the connection is relayed.".to_string()
            },
        });
    }

    legs.push(Leg {
        what: "your key",
        node: "Stays here",
        holds_db: false,
        travels: false,
        via: None,
        where_to: "never sent".to_string(),
        seal: Seal::Local,
        note: "The private half never leaves. It signs a login for the exact address you dialled, so a signature for one server is useless to another.".to_string(),
    });

    let you = if self_hosting {
        "host + client"
    } else {
        "this client"
    };
    Topology { legs, db_line, you }
}
