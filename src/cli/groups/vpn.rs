use crate::cli::client::Client;
use anyhow::{Result, anyhow, bail};
use clap::{Args, Subcommand, ValueEnum};
use zte_cpe_rs::g5ts::vpn::{IpsecAdvanced, VpnClientSettings, VpnType};

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum VpnTypeArg {
    Pptp,
    L2tp,
    Gre,
    Ipsec,
}

impl From<VpnTypeArg> for VpnType {
    fn from(v: VpnTypeArg) -> Self {
        match v {
            VpnTypeArg::Pptp => VpnType::Pptp,
            VpnTypeArg::L2tp => VpnType::L2tp,
            VpnTypeArg::Gre => VpnType::Gre,
            VpnTypeArg::Ipsec => VpnType::Ipsec,
        }
    }
}

#[derive(Args, Debug, Clone, PartialEq, Eq, Default)]
pub struct SetArgs {
    /// Connect automatically
    #[arg(long, value_enum)]
    auto_start: Option<SwitchState>,
    /// Server address (PPTP PNS, L2TP LNS, GRE destination, IPsec gateway)
    #[arg(long)]
    server: Option<String>,
    /// PPTP / L2TP
    #[arg(long)]
    username: Option<String>,
    /// PPTP / L2TP password, IPsec pre-shared key
    #[arg(long)]
    secret: Option<String>,
    /// L2TP tunnel password
    #[arg(long)]
    tunnel_password: Option<String>,
    /// GRE layer: 2 or 3
    #[arg(long)]
    level: Option<String>,
    /// GRE layer 3 local tunnel address
    #[arg(long)]
    host: Option<String>,
    /// GRE layer 3 remote tunnel address
    #[arg(long)]
    remote: Option<String>,
    /// GRE layer 3 / IPsec remote private network
    #[arg(long)]
    remote_network: Option<String>,
    /// GRE layer 3 / IPsec remote private netmask
    #[arg(long)]
    remote_netmask: Option<String>,
    /// IPsec advanced settings (lifetime and proposals)
    #[arg(long, value_enum)]
    advanced: Option<SwitchState>,
    #[arg(long)]
    lifetime: Option<String>,
    #[arg(long)]
    key_exchange: Option<String>,
    #[arg(long)]
    cipher_p1: Option<String>,
    #[arg(long)]
    hash_p1: Option<String>,
    #[arg(long)]
    dh_p1: Option<String>,
    #[arg(long)]
    cipher_p2: Option<String>,
    #[arg(long)]
    hash_p2: Option<String>,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show the configuration and state of all tunnels
    Config {
        #[arg(long)]
        pretty: bool,
    },
    /// Connect a tunnel (default: the selected type)
    Connect {
        #[arg(value_enum)]
        vpn_type: Option<VpnTypeArg>,
    },
    /// Disconnect a tunnel (default: the selected type)
    Disconnect {
        #[arg(value_enum)]
        vpn_type: Option<VpnTypeArg>,
    },
    /// Change the settings of a tunnel type; unspecified options keep their current values
    Set {
        #[arg(value_enum)]
        vpn_type: VpnTypeArg,
        #[command(flatten)]
        args: Box<SetArgs>,
    },
}

fn set_opt(target: &mut String, value: Option<String>) {
    if let Some(v) = value {
        *target = v;
    }
}

fn apply(settings: &mut VpnClientSettings, a: SetArgs) -> Result<()> {
    let ty = settings.vpn_type();
    let reject = |given: bool, name: &str| -> Result<()> {
        if given {
            bail!("--{name} does not apply to {ty}");
        }
        Ok(())
    };
    let auto = a.auto_start.map(SwitchState::is_on);
    let gre_only = a.level.is_some() || a.host.is_some() || a.remote.is_some();
    match settings {
        VpnClientSettings::Pptp(s) => {
            reject(a.tunnel_password.is_some(), "tunnel-password")?;
            reject(gre_only, "level/--host/--remote")?;
            reject(
                a.remote_network.is_some() || a.remote_netmask.is_some(),
                "remote-network/--remote-netmask",
            )?;
            s.auto_start = auto.unwrap_or(s.auto_start);
            set_opt(&mut s.server_address, a.server);
            set_opt(&mut s.username, a.username);
            set_opt(&mut s.password, a.secret);
        }
        VpnClientSettings::L2tp(s) => {
            reject(gre_only, "level/--host/--remote")?;
            reject(
                a.remote_network.is_some() || a.remote_netmask.is_some(),
                "remote-network/--remote-netmask",
            )?;
            s.auto_start = auto.unwrap_or(s.auto_start);
            set_opt(&mut s.server_address, a.server);
            set_opt(&mut s.username, a.username);
            set_opt(&mut s.password, a.secret);
            set_opt(&mut s.tunnel_password, a.tunnel_password);
        }
        VpnClientSettings::Gre(s) => {
            reject(
                a.username.is_some() || a.secret.is_some(),
                "username/--secret",
            )?;
            reject(a.tunnel_password.is_some(), "tunnel-password")?;
            s.auto_start = auto.unwrap_or(s.auto_start);
            set_opt(&mut s.server_address, a.server);
            set_opt(&mut s.level, a.level);
            set_opt(&mut s.host, a.host);
            set_opt(&mut s.remote, a.remote);
            set_opt(&mut s.remote_ip, a.remote_network);
            set_opt(&mut s.remote_mask, a.remote_netmask);
            if s.level != "2" && s.level != "3" {
                bail!("GRE --level must be 2 or 3");
            }
        }
        VpnClientSettings::Ipsec(s) => {
            reject(a.username.is_some(), "username")?;
            reject(a.tunnel_password.is_some(), "tunnel-password")?;
            reject(gre_only, "level/--host/--remote")?;
            s.auto_start = auto.unwrap_or(s.auto_start);
            set_opt(&mut s.server_address, a.server);
            set_opt(&mut s.password, a.secret);
            set_opt(&mut s.remote_address, a.remote_network);
            set_opt(&mut s.remote_netmask, a.remote_netmask);
            let any_adv = [
                &a.lifetime,
                &a.key_exchange,
                &a.cipher_p1,
                &a.hash_p1,
                &a.dh_p1,
                &a.cipher_p2,
                &a.hash_p2,
            ]
            .iter()
            .any(|v| v.is_some());
            match a.advanced {
                Some(SwitchState::Off) => s.advanced = None,
                Some(SwitchState::On) => {
                    s.advanced.get_or_insert_with(IpsecAdvanced::default);
                }
                None if any_adv => {
                    s.advanced.get_or_insert_with(IpsecAdvanced::default);
                }
                None => {}
            }
            if let Some(adv) = s.advanced.as_mut() {
                set_opt(&mut adv.lifetime, a.lifetime);
                set_opt(&mut adv.key_exchange, a.key_exchange);
                set_opt(&mut adv.cipher_p1, a.cipher_p1);
                set_opt(&mut adv.hash_p1, a.hash_p1);
                set_opt(&mut adv.dh_p1, a.dh_p1);
                set_opt(&mut adv.cipher_p2, a.cipher_p2);
                set_opt(&mut adv.hash_p2, a.hash_p2);
            } else if any_adv {
                bail!("IPsec proposal options need --advanced on");
            }
            return Ok(());
        }
    }
    reject(a.advanced.is_some(), "advanced")?;
    reject(
        a.lifetime.is_some() || a.key_exchange.is_some(),
        "lifetime/--key-exchange",
    )?;
    reject(
        a.cipher_p1.is_some()
            || a.hash_p1.is_some()
            || a.dh_p1.is_some()
            || a.cipher_p2.is_some()
            || a.hash_p2.is_some(),
        "cipher/hash/dh",
    )?;
    Ok(())
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    let selected = |t: Option<VpnTypeArg>| async move {
        match t {
            Some(t) => Ok(t.into()),
            None => client
                .vpn_config()
                .await?
                .current_type()
                .ok_or_else(|| anyhow!("no VPN type selected; pass one")),
        }
    };
    match cmd {
        Cmd::Config { pretty } => print_json(&client.vpn_config().await?, pretty),
        Cmd::Connect { vpn_type } => {
            client.vpn_connect(selected(vpn_type).await?).await?;
            ok()
        }
        Cmd::Disconnect { vpn_type } => {
            client.vpn_disconnect(selected(vpn_type).await?).await?;
            ok()
        }
        Cmd::Set { vpn_type, args } => {
            let config = client.vpn_config().await?;
            let mut settings = VpnClientSettings::from_config(&config, vpn_type.into());
            apply(&mut settings, *args)?;
            client.set_vpn_client(&settings).await?;
            ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zte_cpe_rs::g5ts::vpn::{GreSettings, PptpSettings};

    #[test]
    fn apply_args() {
        let mut s = VpnClientSettings::Pptp(PptpSettings::default());
        apply(
            &mut s,
            SetArgs {
                server: Some("vpn".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(matches!(&s, VpnClientSettings::Pptp(p) if p.server_address == "vpn"));
        assert!(
            apply(
                &mut s,
                SetArgs {
                    lifetime: Some("1".into()),
                    ..Default::default()
                }
            )
            .is_err()
        );

        let mut g = VpnClientSettings::Gre(GreSettings::default());
        assert!(apply(&mut g, SetArgs::default()).is_err());
        apply(
            &mut g,
            SetArgs {
                level: Some("2".into()),
                ..Default::default()
            },
        )
        .unwrap();
    }
}
