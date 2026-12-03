//! Debug builds only: point named machines at loopback daemons, so two instances on one Mac can connect for a live
//! check (`SKYELAB_VERIFY_REMOTE_HOSTS` / `SKYELAB_VERIFY_REMOTE_CA`, read by the app). TLS, the exact-name check,
//! whois and device approval all still run. The module doesn't exist in a release build.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject as _;

/// Where each listed name is dialled, and the roots its certificate must chain to.
#[derive(Debug, Clone)]
pub struct VerifyRemote {
    hosts: HashMap<String, SocketAddr>,
    roots: Option<Arc<rustls::RootCertStore>>,
}

impl VerifyRemote {
    /// `hosts` is `name=ip:port[,name=ip:port...]` with loopback IPs only; `ca_pem` holds the CA certificates those
    /// names' servers chain to. `Ok(None)` when neither is set. Any malformed part is an error, never skipped.
    pub fn parse(hosts: Option<&str>, ca_pem: Option<&[u8]>) -> Result<Option<Self>, String> {
        let Some(hosts) = hosts else {
            return match ca_pem {
                Some(_) => {
                    Err("a remote CA applies only to listed hosts; set the hosts too".into())
                }
                None => Ok(None),
            };
        };
        let mut map = HashMap::new();
        for entry in hosts.split(',') {
            let (name, addr) = entry
                .trim()
                .split_once('=')
                .ok_or_else(|| format!("{entry:?} isn't name=ip:port"))?;
            // Spelled as `Client::connect` dials it: lowercase, one trailing dot dropped.
            let name = name.trim();
            let name = name.strip_suffix('.').unwrap_or(name).to_ascii_lowercase();
            if name.ends_with('.')
                || !matches!(
                    rustls::pki_types::ServerName::try_from(name.as_str()),
                    Ok(rustls::pki_types::ServerName::DnsName(_))
                )
            {
                return Err(format!("{name:?} isn't a DNS name"));
            }
            let addr: SocketAddr = addr
                .trim()
                .parse()
                .map_err(|e| format!("{addr:?} isn't ip:port: {e}"))?;
            if !addr.ip().to_canonical().is_loopback() || addr.port() == 0 {
                return Err(format!(
                    "{addr} must be a loopback address with a port (this hook never reaches another machine)"
                ));
            }
            if map.insert(name.clone(), addr).is_some() {
                return Err(format!("{name} is listed twice"));
            }
        }
        let roots = match ca_pem {
            None => None,
            Some(pem) => {
                let mut roots = rustls::RootCertStore::empty();
                for cert in CertificateDer::pem_slice_iter(pem) {
                    let cert = cert.map_err(|e| format!("bad CA PEM: {e}"))?;
                    roots
                        .add(cert)
                        .map_err(|e| format!("bad CA certificate: {e}"))?;
                }
                if roots.is_empty() {
                    return Err("the CA file holds no certificate".into());
                }
                Some(Arc::new(roots))
            }
        };
        Ok(Some(Self { hosts: map, roots }))
    }

    /// The address `host` (lowercase, no trailing dot) is dialled at, when listed.
    pub(crate) fn addr(&self, host: &str) -> Option<SocketAddr> {
        self.hosts.get(host).copied()
    }

    /// The roots for `host`: the CA's for a listed name, `None` (the usual roots) otherwise.
    pub(crate) fn roots(&self, host: &str) -> Option<Arc<rustls::RootCertStore>> {
        self.hosts.contains_key(host).then(|| self.roots.clone())?
    }
}

impl crate::Options {
    /// Debug builds only: dial and trust the listed names as `verify` says.
    pub fn verify_remote(mut self, verify: VerifyRemote) -> Self {
        self.verify_remote = Some(Arc::new(verify));
        self
    }
}

#[cfg(test)]
#[path = "verify_rig_test.rs"]
mod verify_rig_test;
