use anyhow::{Result, bail};
use zte_cpe_rs::RouterClient;

use crate::cli::args::Model;

pub enum Client {
    Mf289f(zte_cpe_rs::mf289f::Mf289fClient),
    G5ts(zte_cpe_rs::g5ts::G5tsClient),
}

impl Client {
    pub fn new(
        model: Model,
        url: &str,
        ca: Option<&std::path::Path>,
        insecure: bool,
    ) -> Result<Self> {
        match model {
            Model::Mf289f => {
                if ca.is_some() || insecure {
                    bail!("--ca-cert and --insecure are only supported for G5TS");
                }
                Ok(Client::Mf289f(zte_cpe_rs::mf289f::Mf289fClient::new(url)?))
            }
            Model::G5ts => {
                use zte_cpe_rs::g5ts::G5tsClient;
                let client = if insecure {
                    eprintln!(
                        "WARNING: --insecure disables TLS certificate and hostname verification"
                    );
                    G5tsClient::insecure(url)?
                } else if let Some(ca) = ca {
                    G5tsClient::with_ca(url, ca)?
                } else {
                    G5tsClient::new(url)?
                };
                Ok(Client::G5ts(client))
            }
        }
    }

    pub fn router(&mut self) -> &mut (dyn RouterClient + Send + Sync) {
        match self {
            Client::Mf289f(c) => c,
            Client::G5ts(c) => c,
        }
    }

    pub fn model(&self) -> Model {
        match self {
            Client::Mf289f(_) => Model::Mf289f,
            Client::G5ts(_) => Model::G5ts,
        }
    }

    pub fn g5ts(&self) -> Result<&zte_cpe_rs::g5ts::G5tsClient> {
        match self {
            Client::G5ts(c) => Ok(c),
            _ => bail!("not supported on {}", self.model()),
        }
    }
}
