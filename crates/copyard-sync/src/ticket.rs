//! What a new device needs to connect, as letters that fit into a small picture.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use data_encoding::BASE64URL_NOPAD;
use iroh::{EndpointAddr, EndpointId, RelayUrl, TransportAddr};

/// Opens the app on a phone when its camera reads the picture.
const START: &str = "copyard://connect/";

const VERSION: u8 = 1;

/// More addresses only make the picture finer. The other device finds the rest by itself.
const MAX_PLACES: usize = 5;

/// Shown by one device and read by another one. Whoever has it can connect as long as it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub(crate) place: EndpointAddr,
    pub(crate) secret: [u8; 16],
}

impl Ticket {
    pub(crate) fn new(place: EndpointAddr) -> Ticket {
        let mut secret = [0; 16];
        secret.copy_from_slice(&iroh::SecretKey::generate().to_bytes()[..16]);
        Ticket { place, secret }
    }

    pub(crate) fn write(&self) -> String {
        let mut bytes = vec![VERSION];
        bytes.extend(self.place.id.as_bytes());
        bytes.extend(self.secret);
        let places: Vec<(Ipv4Addr, u16)> = self
            .place
            .ip_addrs()
            .filter_map(|place| match place.ip() {
                IpAddr::V4(ip) if !ip.is_loopback() => Some((ip, place.port())),
                _ => None,
            })
            .collect();
        // Addresses of a home come first, before those of virtual networks.
        let mut places = places;
        places.sort_by_key(|(ip, _)| match ip.octets() {
            [192, 168, ..] => 0,
            [10, ..] => 1,
            [100, 64..=127, ..] => 2,
            _ => 3,
        });
        places.truncate(MAX_PLACES);
        bytes.push(places.len() as u8);
        for (ip, port) in places {
            bytes.extend(ip.octets());
            bytes.extend(port.to_be_bytes());
        }
        if let Some(relay) = self.place.relay_urls().next() {
            bytes.extend(relay.as_str().as_bytes());
        }
        format!("{START}{}", BASE64URL_NOPAD.encode(&bytes))
    }

    /// Reads what [`Ticket::write`] wrote, also without its beginning or with spaces around it.
    pub fn read(text: &str) -> Option<Ticket> {
        let text: String = text.split_whitespace().collect();
        let text = text.strip_prefix(START).unwrap_or(&text);
        let bytes = BASE64URL_NOPAD.decode(text.as_bytes()).ok()?;
        let (version, rest) = bytes.split_first()?;
        if *version != VERSION {
            return None;
        }
        let (key, rest) = rest.split_first_chunk::<32>()?;
        let (secret, rest) = rest.split_first_chunk::<16>()?;
        let (count, mut rest) = rest.split_first()?;
        let mut places = Vec::new();
        for _ in 0..*count {
            let (place, more) = rest.split_first_chunk::<6>()?;
            let [a, b, c, d, high, low] = *place;
            places.push(TransportAddr::Ip(SocketAddr::from(([a, b, c, d], u16::from_be_bytes([high, low])))));
            rest = more;
        }
        if !rest.is_empty() {
            let relay: RelayUrl = std::str::from_utf8(rest).ok()?.parse().ok()?;
            places.push(TransportAddr::Relay(relay));
        }
        let place = EndpointAddr::from_parts(EndpointId::from_bytes(key).ok()?, places);
        Some(Ticket { place, secret: *secret })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket(places: &[&str]) -> Ticket {
        let places = places.iter().map(|place| match place.parse() {
            Ok(place) => TransportAddr::Ip(place),
            Err(_) => TransportAddr::Relay(place.parse().unwrap()),
        });
        Ticket::new(EndpointAddr::from_parts(iroh::SecretKey::generate().public(), places))
    }

    #[test]
    fn a_ticket_can_be_read_again() {
        for places in [&[][..], &["192.168.1.7:41817"], &["10.0.0.2:5", "https://relay.example.org/"]] {
            let ticket = ticket(places);
            let text = ticket.write();
            assert_eq!(Ticket::read(&text), Some(ticket.clone()));
            let bare = text.strip_prefix(START).unwrap();
            assert_eq!(Ticket::read(&format!("  {}\n{} ", &bare[..20], &bare[20..])), Some(ticket));
        }
    }

    #[test]
    fn a_ticket_is_short_and_has_the_best_places() {
        let ticket = ticket(&[
            "172.17.0.1:41817",
            "100.100.1.2:41817",
            "[fe80::1]:41817",
            "127.0.0.1:41817",
            "192.168.1.7:41817",
            "10.8.0.1:41817",
            "172.18.0.1:41817",
            "172.19.0.1:41817",
        ]);
        let text = ticket.write();
        assert!(text.len() < 150, "{}", text.len());
        let places: Vec<String> =
            Ticket::read(&text).unwrap().place.ip_addrs().map(|ip| ip.to_string()).collect();
        assert_eq!(places.len(), MAX_PLACES);
        assert!(places.contains(&"192.168.1.7:41817".to_owned()));
        assert!(places.contains(&"100.100.1.2:41817".to_owned()));
    }

    #[test]
    fn other_texts_are_no_tickets() {
        for text in ["", "copyard://connect/", "https://example.org", "copyard://connect/AQID", "482913"] {
            assert_eq!(Ticket::read(text), None, "{text}");
        }
        let text = ticket(&["192.168.1.7:41817"]).write();
        assert_eq!(Ticket::read(&text[..text.len() - 4]), None);
    }
}
