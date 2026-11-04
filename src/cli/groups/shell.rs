use anyhow::Result;
use clap::Args;
use tokio::io::{self, AsyncWriteExt};

use crate::cli::client::Client;

#[derive(Args, Debug, Clone, PartialEq, Eq)]
pub struct Cmd {
    /// Command to run as root; omit for an interactive shell
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    command: Vec<String>,
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    if cmd.command.is_empty() {
        interactive(client).await
    } else {
        let output = client.shell(&cmd.command.join(" ")).await?;
        print!("{output}");
        if !output.is_empty() && !output.ends_with('\n') {
            println!();
        }
        Ok(())
    }
}

async fn interactive(client: &zte_cpe_rs::g5ts::G5tsClient) -> Result<()> {
    let stream = client.shell_stream().await?;
    let (mut reader, mut writer) = stream.into_split();

    let input = tokio::spawn(async move {
        let mut stdin = io::stdin();
        let _ = io::copy(&mut stdin, &mut writer).await;
        let _ = writer.shutdown().await;
    });

    let mut stdout = io::stdout();
    io::copy(&mut reader, &mut stdout).await?;
    stdout.flush().await?;
    input.abort();
    Ok(())
}
