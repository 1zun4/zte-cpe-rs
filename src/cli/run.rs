use anyhow::{Context, Result};

use crate::cli::args::{Cli, Command};
use crate::cli::client::Client;
use crate::cli::output::{ok, print_json};

pub async fn run(mut cli: Cli) -> Result<()> {
    let mut client = Client::new(cli.model, &cli.url)?;

    let password = cli.read_password()?;
    client
        .router()
        .login(&password)
        .await
        .with_context(|| format!("failed to login to {} at {}", cli.model, cli.url))?;

    drop(password);

    let result = execute(&mut client, cli.command).await;
    let logout_result = client.router().logout().await;

    result?;
    logout_result.context("command completed, but logout failed")?;
    Ok(())
}

async fn execute(client: &mut Client, command: Command) -> Result<()> {
    match command {
        Command::Status { pretty } => print_json(&client.router().get_status().await?, pretty),
        Command::Version => {
            let (primary, secondary) = client.router().get_version().await?;
            println!("primary={primary}");
            println!("secondary={secondary}");
            Ok(())
        }
        Command::Connect => {
            client.router().connect_network().await?;
            ok()
        }
        Command::Disconnect => {
            client.router().disconnect_network().await?;
            ok()
        }
        Command::Reboot => {
            client.router().reboot().await?;
            ok()
        }
        Command::Sms(cmd) => crate::cli::sms::run(client.router(), cmd).await,
        Command::Group(cmd) => crate::cli::groups::run(client, cmd).await,
    }
}
