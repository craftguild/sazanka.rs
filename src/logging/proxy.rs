use axum::http::HeaderMap;
use ipnet::IpNet;
use std::net::IpAddr;

fn single(headers: &HeaderMap, name: &str) -> Option<IpAddr> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?;
    if values.next().is_some() {
        return None;
    }
    value.to_str().ok()?.parse().ok()
}

pub fn client(peer: IpAddr, trusted: &[IpNet], headers: &HeaderMap) -> (IpAddr, &'static str) {
    if trusted.iter().any(|network| network.contains(&peer))
        && let Some(ip) = single(headers, "cf-connecting-ip")
    {
        if matches!(ip, IpAddr::V4(v4) if v4.octets()[0] >= 240) {
            if let Some(ip @ IpAddr::V6(_)) = single(headers, "cf-connecting-ipv6") {
                return (ip, "cf_connecting_ipv6");
            }
        } else {
            return (ip, "cf_connecting_ip");
        }
    }
    (peer, "peer")
}
