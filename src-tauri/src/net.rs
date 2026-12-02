//! The PC's private IPv4 addresses (real first, virtual after) and the QR code.

use serde::Serialize;
use std::net::Ipv4Addr;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Address {
    pub ip: Ipv4Addr,
    pub interface: String,
    #[serde(rename = "virtual")]
    pub is_virtual: bool,
}

pub fn is_private(ip: Ipv4Addr) -> bool {
    ip.is_private() && !ip.is_loopback()
}

/// Names of WSL, Hyper-V, Docker, VM and VPN adapters on the three systems.
pub fn is_virtual(interface: &str) -> bool {
    const HINTS: [&str; 20] = [
        "vethernet",
        "wsl",
        "hyper-v",
        "virtualbox",
        "vmware",
        "vmnet",
        "docker",
        "br-",
        "veth",
        "virbr",
        "tun",
        "tap",
        "utun",
        "wg",
        "tailscale",
        "zerotier",
        "vpn",
        "bridge",
        "anpi",
        "loopback",
    ];
    let n = interface.to_lowercase();
    HINTS.iter().any(|h| n.contains(h))
}

/// Primary (the default-route address) first, then real, then virtual; stable otherwise.
pub fn sort(mut v: Vec<Address>, primary: Option<Ipv4Addr>) -> Vec<Address> {
    v.sort_by_key(|a| (Some(a.ip) != primary, a.is_virtual));
    v.dedup_by_key(|a| a.ip);
    v
}

/// Local address of the default route: connecting a UDP socket sends no packet.
fn default_route_ip() -> Option<Ipv4Addr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if is_private(ip) => Some(ip),
        _ => None,
    }
}

pub fn addresses() -> Vec<Address> {
    let list = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(ip) if is_private(ip) => Some(Address {
                ip,
                is_virtual: is_virtual(&i.name),
                interface: i.name,
            }),
            _ => None,
        })
        .collect();
    sort(list, default_route_ip())
}

pub fn qr_svg(text: &str) -> Result<String, String> {
    use qrcode::render::svg;
    let code = qrcode::QrCode::new(text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(220, 220)
        .quiet_zone(true)
        .build())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(ip: [u8; 4], name: &str) -> Address {
        Address {
            ip: ip.into(),
            interface: name.into(),
            is_virtual: is_virtual(name),
        }
    }

    #[test]
    fn wifi_before_wsl() {
        let v = sort(
            vec![
                a([172, 20, 96, 1], "vEthernet (WSL (Hyper-V firewall))"),
                a([10, 8, 0, 2], "Ethernet 2"),
                a([192, 168, 1, 2], "Wi-Fi"),
            ],
            Some([192, 168, 1, 2].into()),
        );
        assert_eq!(v[0].interface, "Wi-Fi");
        assert_eq!(v[1].interface, "Ethernet 2");
        assert!(v[2].is_virtual);
        // Without a default route: real before virtual.
        let v = sort(
            vec![a([172, 17, 0, 1], "docker0"), a([192, 168, 0, 9], "wlan0")],
            None,
        );
        assert_eq!(v[0].interface, "wlan0");
    }

    #[test]
    fn private_only() {
        assert!(is_private([192, 168, 1, 2].into()));
        assert!(is_private([10, 0, 0, 1].into()));
        assert!(!is_private([127, 0, 0, 1].into()));
        assert!(!is_private([8, 8, 8, 8].into()));
        assert!(is_virtual("utun3") && is_virtual("Tailscale") && !is_virtual("en0"));
    }

    #[test]
    fn qr() {
        let s = qr_svg("http://192.168.1.2:4650").unwrap();
        assert!(s.starts_with("<?xml") || s.starts_with("<svg"));
    }
}
