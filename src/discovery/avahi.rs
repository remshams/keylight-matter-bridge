//! Asks the Avahi daemon which lights announce themselves through mDNS.

use std::net::SocketAddrV4;
use std::process::Command;

use super::{DiscoveryError, FoundLight};

const SERVICE: &str = "_elg._tcp";

/// How many seconds `avahi-browse` gets, so that it can never hold up the bridge for good.
const TIMEOUT: &str = "10";

pub fn browse() -> Result<Vec<FoundLight>, DiscoveryError> {
    let output = Command::new("timeout")
        .args([TIMEOUT, "avahi-browse"])
        .args(["--resolve", "--parsable", "--terminate", SERVICE])
        .output()
        .map_err(|error| format!("cannot run avahi-browse: {error}"))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(format!("avahi-browse failed, {}: {}", output.status, reason.trim()).into());
    }
    Ok(parse(&String::from_utf8_lossy(&output.stdout)))
}

fn parse(output: &str) -> Vec<FoundLight> {
    output.lines().filter_map(parse_line).collect()
}

/// Resolved services have the form `=;interface;IPv4;name;type;domain;host;address;port;txt`.
/// Everything else, such as IPv6 addresses, is not a light the bridge can use.
fn parse_line(line: &str) -> Option<FoundLight> {
    let fields: Vec<&str> = line.splitn(10, ';').collect();
    let ["=", _, _, name, _, _, _, address, port, txt] = fields[..] else {
        return None;
    };
    let id = txt
        .split('"')
        .find_map(|entry| entry.strip_prefix("id="))?
        .parse()
        .ok()?;
    Some(FoundLight {
        id,
        name: unescape(name),
        address: SocketAddrV4::new(address.parse().ok()?, port.parse().ok()?),
    })
}

/// Avahi writes special characters as `\DDD`, their decimal byte value, or as `\` and the
/// character itself. `Key\032Light` is "Key Light".
fn unescape(name: &str) -> String {
    let mut bytes = Vec::with_capacity(name.len());
    let mut rest = name.as_bytes();
    while let [first, tail @ ..] = rest {
        rest = tail;
        if *first != b'\\' {
            bytes.push(*first);
        } else if let Some(byte) = decimal_byte(tail) {
            bytes.push(byte);
            rest = &tail[3..];
        } else if let [escaped, after @ ..] = tail {
            bytes.push(*escaped);
            rest = after;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn decimal_byte(text: &[u8]) -> Option<u8> {
    let digits = std::str::from_utf8(text.get(..3)?).ok()?;
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const RESOLVED: &str = r#"=;eth0;IPv4;Desk\032Light;_elg._tcp;local;desk.local;192.0.2.10;9123;"mf=Elgato" "id=02:00:00:00:00:01" "md=Elgato Key Light; new""#;

    #[test]
    fn finds_the_resolved_ipv4_lights() {
        let output = format!(
            "+;eth0;IPv4;Desk\\032Light;_elg._tcp;local\n{RESOLVED}\n{}\n",
            RESOLVED
                .replace("IPv4", "IPv6")
                .replace("192.0.2.10", "fe80::1")
        );

        assert_eq!(
            parse(&output),
            [FoundLight {
                id: "02:00:00:00:00:01".parse().unwrap(),
                name: "Desk Light".into(),
                address: "192.0.2.10:9123".parse().unwrap(),
            }]
        );
    }

    #[test]
    fn names_are_unescaped() {
        assert_eq!(unescape(r"B\195\188ro\032\(left\)"), "Büro (left)");
        assert_eq!(unescape(r"back\\slash"), r"back\slash");
        assert_eq!(unescape(r"half\03\"), "half03");
    }

    proptest! {
        #[test]
        fn a_damaged_line_never_panics(cut in 0..RESOLVED.len(), junk in "[;\\\\\"=0-9a-zé]{0,12}") {
            parse(&format!("{}{junk}", &RESOLVED[..cut]));
        }
    }
}
