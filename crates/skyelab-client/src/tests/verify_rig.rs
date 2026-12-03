//! The debug-only hook dials a listed name at its loopback address with real TLS (the hook's CA, exact name), whois
//! and device approval; an unlisted name stays refused.

use std::time::Duration;

use super::*;
use crate::VerifyRemote;

fn rig_options(port: u16, ca: Option<&[u8]>) -> Options {
    let hosts = format!("{HOST}=127.0.0.1:{port}");
    let verify = VerifyRemote::parse(Some(&hosts), ca)
        .expect("valid hook")
        .expect("set");
    let mut options = Options::default()
        .with_device_key(TEST_KEY.into())
        .verify_remote(verify);
    options.backoff_min = Duration::from_millis(50);
    options.backoff_max = Duration::from_millis(200);
    options
}

fn ca_pem() -> Vec<u8> {
    let chain =
        String::from_utf8(skyelab_daemon::testing::ca().issue(HOST).cert_pem).expect("text");
    let at = chain
        .rfind("-----BEGIN CERTIFICATE-----")
        .expect("CA block");
    chain.as_bytes()[at..].to_vec()
}

#[test]
fn a_listed_name_connects_through_the_hook() {
    let env = Env::start();
    let client = Client::connect(HOST, rig_options(env.port, Some(&ca_pem()))).expect("client");
    connected(&client);
}

#[test]
fn without_the_ca_the_usual_roots_refuse_the_certificate() {
    let env = Env::start();
    let client = Client::connect(HOST, rig_options(env.port, None)).expect("client");
    match next(&client) {
        Update::Disconnected(d) => assert_eq!(d.kind, crate::DisconnectKind::Certificate, "{d}"),
        other => panic!("expected a certificate failure, got {other:?}"),
    }
}

#[test]
fn an_unlisted_loopback_name_stays_refused() {
    let env = Env::start();
    let client =
        Client::connect("localhost", rig_options(env.port, Some(&ca_pem()))).expect("client");
    match next(&client) {
        Update::Disconnected(d) => assert!(d.message.contains("refusing"), "{d}"),
        other => panic!("expected a refusal, got {other:?}"),
    }
}
