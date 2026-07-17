//! Minimal Phase 1 command-line entry point.

use clap::{Parser, Subcommand};
use gateway_runtime::config::GatewayConfig;
use std::{fs, path::PathBuf, process::ExitCode};

#[derive(Debug, Parser)]
#[command(
    name = "btcpay-ldk-gateway",
    version,
    about = "Experimental BTCPay LDK Gateway"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Validate a TOML configuration without starting a service.
    CheckConfig {
        /// Path to the TOML configuration file.
        #[arg(short, long)]
        config: PathBuf,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<&'static str, String> {
    match cli.command {
        Command::CheckConfig { config } => {
            let input = fs::read_to_string(&config)
                .map_err(|error| format!("failed to read {}: {error}", config.display()))?;
            GatewayConfig::from_toml(&input).map_err(|error| error.to_string())?;
            Ok("configuration is valid (experimental; no service was started)")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Cli, Command};
    use clap::Parser;

    #[test]
    fn parses_check_config() {
        let result = Cli::try_parse_from(["gateway", "check-config", "--config", "gateway.toml"]);
        assert!(result.is_ok());
        if let Ok(cli) = result {
            assert!(matches!(cli.command, Command::CheckConfig { .. }));
        }
    }

    #[test]
    fn requires_a_subcommand() {
        assert!(Cli::try_parse_from(["gateway"]).is_err());
    }
}
