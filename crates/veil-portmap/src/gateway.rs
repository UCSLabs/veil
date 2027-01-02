//! This machine's default IPv4 gateway: the router PCP and NAT-PMP talk to.
//!
//! Purpose: PCP and NAT-PMP requests go to the default gateway on UDP 5351, and UPnP answers
//! are trusted only from it when it is known. The standard library cannot read the routing
//! table, and native calls are kept out of this crate (`unsafe` is forbidden outside
//! `veil-media`), so each OS's own tool is read instead:
//! - Linux: `/proc/net/route`, a file, no process.
//! - Windows: `route print -4 0.0.0.0`, no console window.
//! - macOS and other BSDs: `/sbin/route -n get 192.0.2.1`, by full path. That is the address
//!   Veil looks up to choose the one its calls use (`lan_ip`, `veil-app`), so both follow the
//!   same route. Nothing is sent to it.
//!
//! It also tells when the default route does not leave through the interface Veil's calls use
//! ([`Found::OffRoute`], #186). Then something else, almost always a full-tunnel VPN, carries
//! this machine's traffic: replies to guests would leave through it, so a port opened on the
//! home router can never work.
//! - Windows: no default route names `local` as its interface. A VPN's own default route is
//!   "On-link" (WireGuard) or split in two halves (OpenVPN), and neither is listed as a gateway.
//! - Linux: `local` lies in none of the subnets on the default route's interface (wg-quick and
//!   Tailscale exit nodes route by policy, so the main table still names the physical router),
//!   or the call's own default route, the only one, or a preferred one that names no gateway is
//!   on a tunnel. The kernel says which interfaces are tunnels (`/sys/class/net`), so one with a
//!   name of its own, such as `tun-home`, counts too. A preferred tunnel with an address of its
//!   own would have given it to `local`, so a `local` on the router's network then means that a
//!   policy rule keeps the call off the tunnel, and the router is right.
//! - macOS: the route's interface is a tunnel (`utun`, `ipsec`, `ppp`, `tun`, `tap`). Asking for
//!   a real destination, not `default`, also finds a VPN that adds two half routes.
//!
//! Invariants:
//! - The parsers are pure and tested on sample output; only `find` touches the system.
//! - A gateway is returned only if it is a local address (`addr::is_local`).
//! - When several default routes exist, the one on `local` (the interface Veil's calls use)
//!   wins, then the lowest metric.
//! - Off-route is reported only on positive evidence; anything unclear gives the gateway as
//!   before, so a normal network never gets the VPN warning.

use std::net::Ipv4Addr;

use crate::addr;

/// What the routing table says about leaving through the router.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// The default gateway on the call's interface.
    Gateway(Ipv4Addr),
    /// The default route does not leave through the call's interface (a VPN).
    OffRoute,
}

/// The default gateway for traffic from `local`, if the system reports one.
pub async fn find(local: Ipv4Addr) -> Option<Found> {
    let found = tokio::task::spawn_blocking(move || sys(local))
        .await
        .ok()??;
    match found {
        Found::Gateway(ip) => addr::is_local(ip).then_some(found),
        Found::OffRoute => Some(found),
    }
}

#[cfg(target_os = "linux")]
fn sys(local: Ipv4Addr) -> Option<Found> {
    let text = std::fs::read_to_string("/proc/net/route").ok()?;
    parse_proc_route(&text, local, tunnel_link, has_ipv4)
}

/// Whether `interface` has an IPv4 address. Yes if that cannot be read, so an unclear case gives
/// the router and no VPN warning.
#[cfg(target_os = "linux")]
fn has_ipv4(interface: &str) -> bool {
    if_addrs::get_if_addrs().map_or(true, |all| {
        all.iter().any(|one| one.name == interface && one.ip().is_ipv4())
    })
}

/// Whether the kernel made `interface` as a tunnel. Its name decides only if the kernel's
/// record of it cannot be read.
#[cfg(target_os = "linux")]
fn tunnel_link(interface: &str) -> bool {
    let link = std::path::Path::new("/sys/class/net").join(interface);
    match std::fs::read_to_string(link.join("uevent")) {
        Ok(uevent) => is_tunnel_link(link.join("tun_flags").exists(), &uevent),
        Err(_) => is_tunnel(interface, &["tun", "tap", "wg"]),
    }
}

#[cfg(windows)]
fn sys(local: Ipv4Addr) -> Option<Found> {
    use std::os::windows::process::CommandExt;
    /// No console window flashes up while the call starts.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = std::process::Command::new("route")
        .args(["print", "-4", "0.0.0.0"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    parse_route_print(&String::from_utf8_lossy(&output.stdout), local)
}

/// The documentation address `lan_ip` looks up too (TEST-NET-1). Keep the two the same.
#[cfg(all(unix, not(target_os = "linux")))]
const ROUTE_PROBE: &str = "192.0.2.1";

#[cfg(all(unix, not(target_os = "linux")))]
fn sys(_local: Ipv4Addr) -> Option<Found> {
    let output = std::process::Command::new("/sbin/route")
        .args(["-n", "get", ROUTE_PROBE])
        .output()
        .ok()?;
    parse_route_get(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(not(any(unix, windows)))]
fn sys(_local: Ipv4Addr) -> Option<Found> {
    None
}

/// Linux: TUN and TAP links have a `tun_flags` file, and WireGuard names itself in `uevent`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code, reason = "Linux only"))]
fn is_tunnel_link(tun_flags: bool, uevent: &str) -> bool {
    tun_flags || uevent.lines().any(|line| line == "DEVTYPE=wireguard")
}

/// Whether `interface` is named like one of `kinds`: the kind, then a number.
fn is_tunnel(interface: &str, kinds: &[&str]) -> bool {
    kinds.iter().any(|kind| {
        interface
            .strip_prefix(kind)
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Linux `/proc/net/route`: the default route (destination and mask 0) with the gateway flag,
/// one on an interface whose subnet holds `local` first, then lowest metric. Addresses are
/// hexadecimal in the kernel's (little-endian) order. Off-route when that interface has subnet
/// routes and `local` is in none of them, or `local` is on it and `tunnel` says it is one. Also
/// off-route when a default route without a gateway leaves through a tunnel (`ip route add default
/// dev wg0`) and its metric is lower than that of every other default route, unless `local` is on
/// the router's network and `addressed` says that the tunnel has an address `local` could have had.
/// `ppp` is not taken for a tunnel here: Linux also uses it for the internet connection itself.
#[cfg_attr(not(target_os = "linux"), allow(dead_code, reason = "Linux only"))]
fn parse_proc_route(
    text: &str,
    local: Ipv4Addr,
    tunnel: impl Fn(&str) -> bool,
    addressed: impl Fn(&str) -> bool,
) -> Option<Found> {
    const RTF_GATEWAY: u32 = 0x2;
    let hex = |s: &str| u32::from_str_radix(s, 16).ok();
    let ip = |n: u32| Ipv4Addr::from(n.to_le_bytes());
    let rows: Vec<(&str, u32, u32, u32, u32, u32)> = text
        .lines()
        .skip(1)
        .filter_map(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            let (dest, gateway, flags) =
                (hex(cols.get(1)?)?, hex(cols.get(2)?)?, hex(cols.get(3)?)?);
            let (metric, mask) = (cols.get(6)?.parse::<u32>().ok()?, hex(cols.get(7)?)?);
            Some((*cols.first()?, dest, gateway, flags, metric, mask))
        })
        .collect();
    let local = u32::from(local);
    // Whether `iface` has subnets of its own, and whether `local` is in one. A route through a
    // gateway is a network further away, not one this interface is on.
    let subnets = |iface: &str| {
        rows.iter()
            .filter(|r| r.0 == iface && r.5 != 0 && r.3 & RTF_GATEWAY == 0)
            .map(|r| local & u32::from(ip(r.5)) == u32::from(ip(r.1)))
            .fold((false, false), |(_, on_it), here| (true, on_it || here))
    };
    let defaults = || rows.iter().filter(|r| r.1 == 0 && r.5 == 0);
    // The kernel takes the lowest metric, so a tunnel with it carries the call's traffic, even
    // when its route names no gateway. An equal metric is not evidence enough.
    let on_link_tunnel =
        |r: &&(&str, u32, u32, u32, u32, u32)| (r.3 & RTF_GATEWAY == 0 || r.2 == 0) && tunnel(r.0);
    let others = defaults().filter(|r| !on_link_tunnel(r)).map(|r| r.4).min();
    let preferred = defaults()
        .filter(on_link_tunnel)
        .min_by_key(|r| r.4)
        .filter(|r| others.is_none_or(|metric| r.4 < metric));
    let Some((iface, gateway)) = defaults()
        .filter(|r| r.3 & RTF_GATEWAY != 0 && r.2 != 0)
        .min_by_key(|r| (!subnets(r.0).1, r.4))
        .map(|r| (r.0, ip(r.2)))
    else {
        return preferred.map(|_| Found::OffRoute);
    };
    let (has_subnets, on_it) = subnets(iface);
    let vpn = preferred.is_some_and(|r| !on_it || !addressed(r.0)) || (on_it && tunnel(iface));
    Some(if vpn || (has_subnets && !on_it) {
        Found::OffRoute
    } else {
        Found::Gateway(gateway)
    })
}

/// Windows `route print -4 0.0.0.0`: rows `0.0.0.0 0.0.0.0 GATEWAY INTERFACE METRIC`. Headers
/// are translated on other languages, so only the rows' shape is read. "On-link" rows have
/// no gateway and are skipped. Off-route when there are rows and none is on `local`.
#[cfg_attr(not(windows), allow(dead_code, reason = "Windows only"))]
fn parse_route_print(text: &str, local: Ipv4Addr) -> Option<Found> {
    text.lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            let [dest, mask, gateway, interface, metric] = cols.as_slice() else {
                return None;
            };
            if *dest != "0.0.0.0" || *mask != "0.0.0.0" {
                return None;
            }
            let gateway: Ipv4Addr = gateway.parse().ok()?;
            let interface: Ipv4Addr = interface.parse().ok()?;
            let metric: u32 = metric.parse().ok()?;
            Some((interface != local, metric, gateway))
        })
        .min_by_key(|(other, metric, _)| (*other, *metric))
        .map(|(other, _, ip)| if other { Found::OffRoute } else { Found::Gateway(ip) })
}

/// macOS `route -n get 192.0.2.1`: the `gateway:` line, or off-route when the `interface:` line
/// names a tunnel.
#[cfg_attr(
    not(all(unix, not(target_os = "linux"))),
    allow(dead_code, reason = "macOS and BSD only")
)]
fn parse_route_get(text: &str) -> Option<Found> {
    let field = |name: &str| {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(name)?.strip_prefix(':').map(str::trim))
    };
    let kinds = ["utun", "ipsec", "ppp", "tun", "tap"];
    if field("interface").is_some_and(|i| is_tunnel(i, &kinds)) {
        return Some(Found::OffRoute);
    }
    field("gateway")?.parse().ok().map(Found::Gateway)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCAL: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 20);

    /// No interface is a tunnel, or none has an address.
    fn none(_: &str) -> bool {
        false
    }

    #[test]
    fn linux_proc_route() {
        let text = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                    wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
                    eth0\t00000000\t0100000A\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
                    wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n\
                    eth0\t0000000A\t00000000\t0001\t0\t0\t100\t000000FF\t0\t0\t0\n";
        let on_eth = Ipv4Addr::new(10, 0, 0, 7);
        assert_eq!(
            parse_proc_route(text, on_eth, none, none),
            Some(Found::Gateway(Ipv4Addr::new(10, 0, 0, 1)))
        );
        assert_eq!(
            parse_proc_route(text, LOCAL, none, none),
            Some(Found::Gateway(Ipv4Addr::new(192, 168, 1, 1))),
            "the call interface's route wins over a lower metric"
        );
        assert_eq!(parse_proc_route("Iface\n", LOCAL, none, none), None);
    }

    #[test]
    fn linux_vpn_with_its_own_default_route_is_off_route() {
        // NetworkManager's OpenVPN: a lower metric default route through the tunnel's gateway,
        // and a far network reached through the home router.
        let text = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                    tun0\t00000000\t0100080A\t0003\t0\t0\t50\t00000000\t0\t0\t0\n\
                    wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
                    wlan0\t0000000A\t0201A8C0\t0003\t0\t0\t600\t000000FF\t0\t0\t0\n\
                    tun0\t0000080A\t00000000\t0001\t0\t0\t50\t00FFFFFF\t0\t0\t0\n\
                    wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n";
        let on_vpn = Ipv4Addr::new(10, 8, 0, 2);
        for name in ["tun0", "tun-home"] {
            let text = text.replace("tun0", name);
            let tunnel = |interface: &str| interface == name;
            assert_eq!(parse_proc_route(&text, on_vpn, tunnel, none), Some(Found::OffRoute), "{name}");
            assert_eq!(
                parse_proc_route(&text, LOCAL, tunnel, none),
                Some(Found::Gateway(Ipv4Addr::new(192, 168, 1, 1))),
                "a call on the home network keeps its router"
            );
            assert_eq!(
                parse_proc_route(&text, Ipv4Addr::new(10, 9, 0, 2), tunnel, none),
                Some(Found::OffRoute),
                "a network behind the router is not the router's own"
            );
        }
    }

    #[test]
    fn linux_default_route_on_a_tunnel_without_a_gateway_is_off_route() {
        // `ip route replace default dev wg0`: no gateway and no gateway flag.
        let text = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                    wg0\t00000000\t00000000\t0001\t0\t0\t0\t00000000\t0\t0\t0\n\
                    wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n";
        let wg = |interface: &str| interface == "wg0";
        assert_eq!(parse_proc_route(text, LOCAL, wg, none), Some(Found::OffRoute));
        assert_eq!(parse_proc_route(text, LOCAL, none, none), None, "no tunnel, no warning");

        // `ip route add default dev wg0`: the router's own route stays.
        let router = Some(Found::Gateway(Ipv4Addr::new(192, 168, 1, 1)));
        let beside = |metric: u32| {
            format!("{text}wlan0\t00000000\t0101A8C0\t0003\t0\t0\t{metric}\t00000000\t0\t0\t0\n")
        };
        assert_eq!(parse_proc_route(&beside(600), LOCAL, wg, none), Some(Found::OffRoute));
        assert_eq!(parse_proc_route(&beside(600), LOCAL, none, none), router);
        // The tunnel has an address, yet the kernel gave the call the home network's: a policy
        // rule sends it around the tunnel.
        assert_eq!(parse_proc_route(&beside(600), LOCAL, wg, wg), router);
        let on_tunnel = Ipv4Addr::new(10, 8, 0, 2);
        assert_eq!(parse_proc_route(&beside(600), on_tunnel, wg, wg), Some(Found::OffRoute));
        assert_eq!(parse_proc_route(&beside(0), LOCAL, wg, none), router, "the tunnel is not preferred");
        // A line without a gateway carries the traffic, and the tunnel stands by.
        let standby = text.replace("0001\t0\t0\t0\t", "0001\t0\t0\t100\t")
            + "eth0\t00000000\t00000000\t0001\t0\t0\t50\t00000000\t0\t0\t0\n";
        assert_eq!(parse_proc_route(&standby, LOCAL, wg, none), None);
        let standby = standby + "wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n";
        assert_eq!(parse_proc_route(&standby, LOCAL, wg, none), router);
    }

    #[test]
    fn linux_tunnels_are_known_by_what_the_kernel_made() {
        assert!(is_tunnel_link(true, "INTERFACE=tun-home\nIFINDEX=7\n"));
        assert!(is_tunnel_link(false, "DEVTYPE=wireguard\nINTERFACE=home\nIFINDEX=8\n"));
        assert!(!is_tunnel_link(false, "INTERFACE=tunnel-lan\nIFINDEX=2\n"));
        assert!(!is_tunnel_link(false, "DEVTYPE=wlan\nINTERFACE=wlan0\nIFINDEX=3\n"));
    }

    #[test]
    fn tunnels_are_known_by_name_and_number() {
        assert!(is_tunnel("utun4", &["utun"]));
        assert!(!is_tunnel("tun", &["tun"]));
        assert!(!is_tunnel("tunnel-lan", &["tun"]));
        assert!(!is_tunnel("en0", &["utun", "tun"]));
    }

    #[test]
    fn linux_vpn_by_policy_is_off_route() {
        // wg-quick: the main table keeps the router on wlan0; calls leave from wg0's address.
        let text = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                    wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
                    wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n\
                    wg0\t0000080A\t00000000\t0001\t0\t0\t0\t00FFFFFF\t0\t0\t0\n";
        assert_eq!(parse_proc_route(text, Ipv4Addr::new(10, 8, 0, 2), none, none), Some(Found::OffRoute));
        assert_eq!(
            parse_proc_route(text, LOCAL, none, none),
            Some(Found::Gateway(Ipv4Addr::new(192, 168, 1, 1)))
        );
        // No subnet route on the default interface (point to point): no evidence, no warning.
        let ppp = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                   ppp0\t00000000\t0100000A\t0003\t0\t0\t0\t00000000\t0\t0\t0\n";
        assert!(matches!(parse_proc_route(ppp, LOCAL, none, none), Some(Found::Gateway(_))));
    }

    #[test]
    fn windows_route_print() {
        let text = "===========================================================================\n\
                    Active Routes:\n\
                    Network Destination        Netmask          Gateway       Interface  Metric\n\
                    \x20         0.0.0.0          0.0.0.0     10.8.0.1      10.8.0.5      5\n\
                    \x20         0.0.0.0          0.0.0.0      192.168.1.1   192.168.1.20     35\n\
                    \x20         0.0.0.0          0.0.0.0         On-link     172.20.0.1    500\n\
                    ===========================================================================\n\
                    Persistent Routes:\n  None\n";
        assert_eq!(
            parse_route_print(text, LOCAL),
            Some(Found::Gateway(Ipv4Addr::new(192, 168, 1, 1))),
            "the call interface's route wins over a lower metric"
        );
        assert_eq!(
            parse_route_print(text, Ipv4Addr::new(172, 16, 0, 9)),
            Some(Found::OffRoute),
            "calls leave from an address no default route uses: a VPN"
        );
        assert_eq!(parse_route_print("Active Routes:\n  None\n", LOCAL), None);
    }

    #[test]
    fn macos_route_get() {
        let text = "   route to: default\ndestination: default\n       mask: default\n    \
                    gateway: 192.168.0.1\n  interface: en0\n";
        assert_eq!(
            parse_route_get(text),
            Some(Found::Gateway(Ipv4Addr::new(192, 168, 0, 1)))
        );
        let vpn = "   route to: default\ndestination: default\n  interface: utun4\n";
        assert_eq!(parse_route_get(vpn), Some(Found::OffRoute));
        // OpenVPN's two half routes: `default` would still name the home router on en0.
        let halves = "   route to: 192.0.2.1\ndestination: 128.0.0.0\n       mask: 128.0.0.0\n    \
                      gateway: 10.8.0.1\n  interface: utun4\n      flags: <UP,GATEWAY,DONE,STATIC,PRCLONING>\n";
        assert_eq!(parse_route_get(halves), Some(Found::OffRoute));
        assert_eq!(
            parse_route_get("route: writing to routing socket: not in table\n"),
            None
        );
    }
}
