//! A bad hook value is refused, never skipped.

use super::VerifyRemote;

fn parse(hosts: Option<&str>, ca: Option<&[u8]>) -> Result<Option<VerifyRemote>, String> {
    VerifyRemote::parse(hosts, ca)
}

/// The test CA's own PEM block: the last one in an issued chain (leaf, then CA).
fn ca_pem() -> Vec<u8> {
    let chain = skyelab_daemon::testing::ca()
        .issue("x.example.ts.net")
        .cert_pem;
    let chain = String::from_utf8(chain).expect("pem is text");
    let at = chain
        .rfind("-----BEGIN CERTIFICATE-----")
        .expect("a CA block");
    chain.as_bytes()[at..].to_vec()
}

#[test]
fn unset_is_none() {
    assert!(parse(None, None).expect("nothing set").is_none());
}

#[test]
fn maps_each_listed_name_to_its_loopback_address() {
    let ca = ca_pem();
    let v = parse(
        Some("A.example.ts.net=127.0.0.1:17287, b.example.ts.net=[::1]:17288"),
        Some(&ca),
    )
    .expect("valid")
    .expect("set");
    assert_eq!(
        v.addr("a.example.ts.net"),
        Some("127.0.0.1:17287".parse().expect("addr"))
    );
    assert_eq!(
        v.addr("b.example.ts.net"),
        Some("[::1]:17288".parse().expect("addr"))
    );
    assert_eq!(v.addr("c.example.ts.net"), None);
    assert!(v.roots("a.example.ts.net").is_some());
    assert!(
        v.roots("c.example.ts.net").is_none(),
        "an unlisted name keeps the usual roots"
    );
}

/// `tailscale status` writes names with a trailing dot; the client dials them without it, so the entry must match.
#[test]
fn a_trailing_dot_names_the_same_host() {
    let v = parse(Some("A.example.ts.net.=127.0.0.1:17287"), None)
        .expect("valid")
        .expect("set");
    assert_eq!(
        v.addr("a.example.ts.net"),
        Some("127.0.0.1:17287".parse().expect("addr"))
    );
}

#[test]
fn refuses_bad_values() {
    let ca = ca_pem();
    for (hosts, why) in [
        ("", "empty"),
        ("a.example.ts.net", "no address"),
        ("a.example.ts.net=127.0.0.1", "no port"),
        ("a.example.ts.net=127.0.0.1:0", "port 0"),
        ("a.example.ts.net=100.64.0.1:7287", "a tailnet address"),
        ("a.example.ts.net=192.168.1.2:7287", "a LAN address"),
        ("127.0.0.1=127.0.0.1:7287", "an IP as the name"),
        (
            "a.example.ts.net=127.0.0.1:1,A.example.ts.net=127.0.0.1:2",
            "a duplicate",
        ),
        ("a.example.ts.net=127.0.0.1:1,", "a trailing empty entry"),
        ("a.example.ts.net..=127.0.0.1:1", "two trailing dots"),
    ] {
        assert!(
            parse(Some(hosts), Some(&ca)).is_err(),
            "{why} must be refused: {hosts:?}"
        );
    }
}

#[test]
fn refuses_a_bad_or_lone_ca() {
    let hosts = Some("a.example.ts.net=127.0.0.1:17287");
    assert!(parse(hosts, Some(b"")).is_err(), "empty file");
    assert!(parse(hosts, Some(b"not a pem")).is_err(), "no certificate");
    assert!(
        parse(
            hosts,
            Some(b"-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n")
        )
        .is_err(),
        "garbage certificate"
    );
    assert!(parse(None, Some(&ca_pem())).is_err(), "a CA without hosts");
}
