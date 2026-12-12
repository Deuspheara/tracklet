//! Which addresses the server agrees to call. A webhook's address is typed by a person and the
//! server sits next to other services, so unless `WEBHOOK_ALLOW_PRIVATE` is set only HTTPS to a
//! public address is accepted, checked again against what the name resolves to at each delivery.
//!
//! Owns: `check`, `is_public`.
//! Not allowed: IO.
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::{Host, Url};

/// Longest address accepted.
const MAX_URL: usize = 2_000;

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let special = ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        // This network, carrier-grade NAT, protocol assignments, benchmarking, reserved.
        || a == 0
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b == 18 || b == 19))
        || a >= 240;
    !special
}

fn public_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return public_v4(v4);
    }
    let first = ip.segments()[0];
    // Only global unicast (2000::/3), less the ranges that tunnel to IPv4 or are examples.
    let global = first & 0xe000 == 0x2000;
    let tunnel = first == 0x2002 || (first == 0x2001 && ip.segments()[1] == 0);
    let example = first == 0x2001 && ip.segments()[1] == 0x0db8;
    global && !tunnel && !example
}

/// Whether `ip` is an address on the public internet.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => public_v4(v4),
        IpAddr::V6(v6) => public_v6(v6),
    }
}

/// The address as parsed, or why it is refused. Names are checked again once resolved.
pub fn check(address: &str, allow_private: bool) -> Result<Url, &'static str> {
    if address.len() > MAX_URL {
        return Err("the address is too long");
    }
    let url = Url::parse(address).map_err(|_| "that is not an address")?;
    let secure = url.scheme() == "https";
    if !secure && !(allow_private && url.scheme() == "http") {
        return Err("the address must start with https://");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("the address must not carry a user name or password");
    }
    let public = match url.host() {
        None => return Err("the address has no host"),
        Some(Host::Ipv4(ip)) => is_public(ip.into()),
        Some(Host::Ipv6(ip)) => is_public(ip.into()),
        Some(Host::Domain(d)) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            d.contains('.') && !d.ends_with(".local") && !d.ends_with(".localhost")
        }
    };
    if !public && !allow_private {
        return Err("the address must be reachable on the public internet");
    }
    // Low ports belong to other services (mail, shell); web servers elsewhere sit above them.
    let port = url.port_or_known_default().unwrap_or_default();
    if port < 1024 && port != 443 && !allow_private {
        return Err("the address must use port 443 or one above 1023");
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_to_the_public_internet_is_accepted() {
        for good in [
            "https://hooks.example.com/t",
            "https://93.184.216.34:8443/x",
            "https://[2606:4700::1111]/x",
            "https://hooks.example.com:3000/x",
        ] {
            assert!(check(good, false).is_ok(), "{good}");
        }
        for bad in [
            "http://hooks.example.com/t",
            "https://localhost/x",
            "https://server/x",
            "https://box.local/x",
            "https://127.0.0.1/x",
            "https://2130706433/x",
            "https://10.1.2.3/x",
            "https://100.64.0.1/x",
            "https://169.254.169.254/latest",
            "https://172.16.0.1/x",
            "https://192.168.1.1/x",
            "https://0.0.0.0/x",
            "https://[::1]/x",
            "https://[fd00::1]/x",
            "https://[fe80::1]/x",
            "https://[::ffff:127.0.0.1]/x",
            "https://[2002:7f00:1::]/x",
            "https://user:pw@hooks.example.com/x",
            "https://hooks.example.com:22/x",
            "https://hooks.example.com:25/x",
            "ftp://hooks.example.com/x",
            "hooks.example.com",
        ] {
            assert!(check(bad, false).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_server_told_to_may_call_its_own_network() {
        assert!(check("http://127.0.0.1:9000/x", true).is_ok());
        assert!(check("ftp://127.0.0.1/x", true).is_err());
    }
}
