#!/bin/sh
# Debug-only stand-in for the tailscale CLI (SKYELAB_TAILSCALE_BIN): a running tailnet where this machine has two
# online devices of its own (plus an iPhone and an Android phone, which are never offered), so live checks never list or reach real machines. Only `status` answers.
[ "$1" = status ] || { echo "fake-tailscale: only status is faked" >&2; exit 1; }
cat <<'JSON'
{
  "BackendState": "Running",
  "Self": {"ID": "nSelfFAKE", "DNSName": "this-mac.example.ts.net.", "HostName": "this-mac", "UserID": 1001,
           "TailscaleIPs": ["100.64.0.1"], "OS": "macOS", "Online": true},
  "Peer": {
    "nodekey:1": {"ID": "nLaptopFAKE", "DNSName": "studio-laptop.tail1234.ts.net.", "HostName": "studio-laptop",
                  "UserID": 1001, "TailscaleIPs": ["100.64.0.2"], "OS": "macOS", "Online": true},
    "nodekey:2": {"ID": "nBuildFAKE", "DNSName": "build-server-west.tail1234.ts.net.", "HostName": "build-server-west",
                  "UserID": 1001, "TailscaleIPs": ["100.64.0.3"], "OS": "linux", "Online": true},
    "nodekey:3": {"ID": "nOffFAKE", "DNSName": "old-imac.tail1234.ts.net.", "HostName": "old-imac",
                  "UserID": 1001, "TailscaleIPs": ["100.64.0.4"], "OS": "macOS", "Online": false},
    "nodekey:4": {"ID": "nPhoneFAKE", "DNSName": "pocket-phone.tail1234.ts.net.", "HostName": "pocket-phone",
                  "UserID": 1001, "TailscaleIPs": ["100.64.0.5"], "OS": "iOS", "Online": true},
    "nodekey:5": {"ID": "nDroidFAKE", "DNSName": "android-tablet.tail1234.ts.net.", "HostName": "android-tablet",
                  "UserID": 1001, "TailscaleIPs": ["100.64.0.6"], "OS": "android", "Online": true}
  }
}
JSON
