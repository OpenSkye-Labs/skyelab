//! The device key a client sends in hello (1.2), and what the serving machine stores and shows of it.

/// A new random device key: 32 bytes as 64 lowercase hex chars. A client makes one per install and keeps it; the
/// machine it connects to approves the key, not just the device.
pub fn new_device_key() -> std::io::Result<String> {
    use ring::rand::SecureRandom as _;
    let mut bytes = [0u8; 32];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| std::io::Error::other("the system random number generator failed"))?;
    Ok(hex(&bytes))
}

/// 64 lowercase hex chars, the only form [`new_device_key`] makes.
pub fn is_device_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// What the serving machine stores and compares: SHA-256 of the key, hex. The key itself never leaves the client
/// except in hello, over TLS.
pub fn device_key_hash(key: &str) -> String {
    hex(ring::digest::digest(&ring::digest::SHA256, key.as_bytes()).as_ref())
}

/// The code both screens show for a key, four groups of four hex digits, so the person approving can tell their
/// device's request from another one. 64 bits of the hash: too many to grind a look-alike key for a code seen on screen.
pub fn device_code(key_hash: &str) -> String {
    let head = key_hash.get(..16).unwrap_or(key_hash).to_ascii_uppercase();
    head.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join("-")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
