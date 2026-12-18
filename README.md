# zte-cpe-rs

A Rust library for interacting with ZTE devices, such as the GigaCube ZTE MF289F and ZTE G5TS.

## Supported Devices

- ZTE G5TS
- GigaCube ZTE MF289F

## Firmware downloads

ZTE's OMA-DM service can provide firmware without physical access to a device. See [Firmware downloads](docs/firmware-downloads.md).

## Features
| Feature | MF289F | G5TS |
| --- | --- | --- |
| Device reboot | Yes | Yes |
| Get status info | Yes | Yes |
| Get device info | No | Yes |
| Get network/signal information | No | Yes |
| Get SIM card info | No | Yes |
| Connect and disconnect network | Yes | Yes |
| Set connection mode | Yes | Yes |
| Set bearer preference | Yes | Yes |
| Set LTE band lock | Yes | Yes |
| Set DNS mode | Yes | No |
| Configure UPnP | Yes | Yes |
| Configure DMZ | Yes | Yes |
| Get APN profiles | No | Yes |
| Modify an APN profile | No | Yes |
| Get DHCP settings | No | Yes |
| Set DHCP settings | No | Yes |
| Get MTU/MSS settings | No | Yes |
| Set MTU/MSS settings | No | Yes |
| Read, send and delete SMS | No | Yes |
| Get and set SMS settings | No | Yes |
| Get connected devices | No | Yes |
| Mobile data usage and monthly limit | No | Yes |
| Operator scan and manual selection | No | Yes |
| 5G band lock and 5G cell lock | No | Yes |
| Antenna selection (internal/external) | No | Yes |
| Signal quality measurement | No | Yes |
| SIM PIN/PUK management | No | Yes |
| Add and delete APN profiles | No | Yes |
| Wi-Fi: SSID, password, channel, guest network, WPS | No | Yes |
| Port forwarding and port mapping | No | Yes |
| MAC/IP/port and URL filters | No | Yes |
| NAT, ALG and remote access | No | Yes |
| Static DHCP leases and MAC/IP binding | No | Yes |
| Parental control | No | Yes |
| QoS | No | Yes |
| Dynamic DNS | No | Yes |
| VPN client (PPTP, L2TP, IPsec, GRE) | No | Yes |
| Ping and traceroute | No | Yes |
| System log and watchdog | No | Yes |
| Mesh and LED night mode | No | Yes |
| System time and SNTP | No | Yes |
| Firmware update (FOTA) | No | Yes |
| Configuration backup and restore | No | Yes |
| Power off, factory reset, reboot schedule | No | Yes |
| TR-069, Wi-Fi sleep schedule, thermal policy | No | Yes |
| VoIP (SIP account) | No | Yes |
| Root shell over LAN | No | Yes |
| Persistent adb root access | No | Yes |

## Installation

Install the CLI system-wide with Cargo:

```sh
cargo install zte-cpe-rs --features cli --locked
```

Or add this to your `Cargo.toml` to use the library:

```toml
[dependencies]
zte-cpe-rs = "2.0.0"
```

## Usage

CLI:

```sh
zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD status
zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD status --pretty
zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD sms list
zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD sms send -m "Hello" +491701234567
zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD data stats --pretty
zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD shell "cat /proc/version"
zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD shell
```

### G5TS HTTPS certificate verification

The G5TS client verifies the certificate chain and hostname by default.
For routers with a privately issued certificate or a self-signed certificate,
obtain and verify the certificate independently before trusting it. The URL
must match the certificate's hostname or IP subject alternative name.

Supply a trusted PEM CA certificate (or verified self-signed router certificate)
with `--ca-cert`. It replaces the TLS backend's default trust store for the
G5TS connection.

```sh
zte-cpe-rs --model g5ts --url https://192.168.0.1 --ca-cert router.pem --password YOURPASSWORD status
```

For diagnostics, `-k` (or `--insecure`) explicitly disables certificate and
hostname verification. This makes the connection vulnerable to interception.
The option applies to one invocation and emits a warning on stderr. It cannot
be combined with `--ca-cert`. G5TS connections require HTTPS in either mode.
The MF289F client retains its existing connection behavior.

Library users can use `G5tsClient::new(url)`, `G5tsClient::with_ca(url, path)`
or, if verification must explicitly be disabled, `G5tsClient::insecure(url)`.

`shell` runs a command as root over the LAN, or opens an interactive root shell when no command is given. The first call installs a transport in the firewall include that serves `/bin/sh` on TCP 31337.

```sh
$ zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD shell id
uid=0(root) gid=0(root)

$ zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD shell uname -a
Linux OpenWrt 5.4.154 #1 SMP PREEMPT aarch64 GNU/Linux
```

Omit the command for an interactive shell:

```console
$ zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD shell
BusyBox v1.34.1 built-in shell (ash)
/ # cat /proc/uptime
1234.56 9876.54
/ # exit
```

`adb enable` persists a root adb daemon on TCP 5555 (survives reboot); `adb disable` restores the loopback default.

```sh
$ zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD adb enable
ok
$ zte-cpe-rs --model g5ts --url https://192.168.0.1 --password YOURPASSWORD adb status --pretty
{
  "port": 5555,
  "listening": true
}
$ adb connect 192.168.0.1:5555 && adb shell id
uid=0(root) gid=0(root)
```

`zte-cpe-rs --help` lists all commands. Most groups are G5TS only.

Code:

```rust
use anyhow::Result;
use zte_cpe_rs::{RouterClient, SmsFilter, SmsTag, g5ts::G5tsClient};

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = G5tsClient::new("https://192.168.0.1")?;
    router.login("YOURPASSWORD").await?;

    let net = router.net_info().await?;
    println!("{:?} via {:?}", net.network_type, net.network_provider);

    let usage = router.traffic_stats().await?;
    println!("{} bytes used this month", usage.month_total_bytes());

    let unread = router
        .sms_messages(SmsFilter { tag: Some(SmsTag::Unread), ..Default::default() })
        .await?;
    for sms in &unread {
        println!("{}: {}", sms.number, sms.content);
    }
    router.mark_sms_read(&unread.iter().map(|m| m.id).collect::<Vec<_>>()).await?;

    // Lock LTE to bands 1, 3 and 20
    router.set_lte_bands(&[1, 3, 20]).await?;

    router.logout().await?;
    Ok(())
}
```

## Acknowledgements

This project was inspired by and uses code from:

- [ZTE-MC-Home-assistant](https://github.com/Kajkac/ZTE-MC-Home-assistant/blob/master/python_scripts/zte_tool.py)
- [zte-cpe](https://github.com/SpeckyYT/zte-cpe)
- [zte-v3.0b.min.txt](https://miononno.it/files/zte-v3.0b.min.txt)
- [mariusangelmann](https://github.com/mariusangelmann)

## License

This project is licensed under the GNU GENERAL PUBLIC LICENSE.
