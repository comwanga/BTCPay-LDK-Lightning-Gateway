//! Secret-safe, read-only administrative diagnostics.

use clap::{Parser, Subcommand, ValueEnum};
use gateway_domain::{Amount, Network, OutgoingPayment, PaymentState, SecretString};
use gateway_ldk_client::{LdkClientConfig, PaymentObservation, ReadOnlyLdkClient};
use gateway_runtime::config::{BitcoinNetwork, GatewayConfig};
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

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
    /// Validate a TOML configuration without connecting to LDK Server.
    CheckConfig {
        /// Path to the TOML configuration file.
        #[arg(short, long)]
        config: PathBuf,
    },
    /// Run an authenticated, read-only diagnostic query.
    Diagnose {
        /// Path to a configuration containing file-backed LDK credentials.
        #[arg(short, long)]
        config: PathBuf,
        #[command(subcommand)]
        query: Diagnostic,
    },
}

#[derive(Debug, Subcommand)]
enum Diagnostic {
    /// Show network-validated node identity and balances.
    Status,
    /// List observed peers.
    Peers,
    /// List observed channels and capacities.
    Channels,
    /// Look up one payment without retrying or mutating it.
    Payment {
        /// Expected direction; a mismatch fails closed.
        #[arg(long)]
        direction: Direction,
        /// Upstream 32-byte payment ID encoded as 64 hexadecimal characters.
        #[arg(long)]
        id: String,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
enum Direction {
    Inbound,
    Outbound,
}

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse()).await {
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

async fn run(cli: Cli) -> Result<String, String> {
    match cli.command {
        Command::CheckConfig { config } => {
            load_config(&config)?;
            Ok("configuration is valid (experimental; no service was started)".to_owned())
        }
        Command::Diagnose { config, query } => {
            let config = load_config(&config)?;
            let client = build_client(config)?;
            diagnose(&client, query).await
        }
    }
}

fn load_config(path: &Path) -> Result<GatewayConfig, String> {
    let input = fs::read_to_string(path)
        .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
    GatewayConfig::from_toml(&input).map_err(|error| error.to_string())
}

fn build_client(config: GatewayConfig) -> Result<ReadOnlyLdkClient, String> {
    let ldk = config
        .ldk
        .ok_or_else(|| "configuration has no [ldk] diagnostic connection".to_owned())?;
    let certificate = fs::read(&ldk.server_certificate_file).map_err(|error| {
        format!(
            "failed to read LDK certificate file {}: {error}",
            ldk.server_certificate_file.display()
        )
    })?;
    let api_key = fs::read_to_string(&ldk.api_key_file).map_err(|error| {
        format!(
            "failed to read LDK API key file {}: {error}",
            ldk.api_key_file.display()
        )
    })?;
    let api_key = api_key.trim_end_matches(['\r', '\n']);
    if api_key.is_empty() {
        return Err("LDK API key file is empty".to_owned());
    }
    ReadOnlyLdkClient::new(&LdkClientConfig {
        endpoint: ldk.endpoint,
        server_certificate_pem: certificate,
        api_key: SecretString::new(api_key),
        request_timeout: Duration::from_millis(ldk.request_timeout_ms),
        expected_network: map_network(config.network),
    })
    .map_err(|error| error.to_string())
}

async fn diagnose(client: &ReadOnlyLdkClient, query: Diagnostic) -> Result<String, String> {
    match query {
        Diagnostic::Status => {
            // Node information is intentionally first: network mismatch prevents
            // any subsequent balance disclosure.
            let node = client
                .get_node_info()
                .await
                .map_err(|error| error.to_string())?;
            let balances = client
                .get_balances()
                .await
                .map_err(|error| error.to_string())?;
            let mut output = String::from("status: connected\n");
            let _ = writeln!(output, "network: {}", network_name(node.network));
            let _ = writeln!(output, "node_id: {}", hex(node.node_id.as_bytes()));
            let _ = writeln!(output, "alias: {}", optional_text(node.alias.as_deref()));
            let _ = writeln!(
                output,
                "backend_version: {}",
                optional_text(node.backend_version.as_deref())
            );
            let _ = writeln!(
                output,
                "block_height: {}",
                optional_number(node.block_height)
            );
            let _ = writeln!(
                output,
                "onchain_msat: {}",
                optional_amount(balances.onchain)
            );
            let _ = writeln!(
                output,
                "lightning_msat: {}",
                optional_amount(balances.lightning)
            );
            let _ = writeln!(
                output,
                "inbound_capacity_msat: {}",
                optional_amount(balances.inbound_capacity)
            );
            let _ = write!(
                output,
                "outbound_capacity_msat: {}",
                optional_amount(balances.outbound_capacity)
            );
            Ok(output)
        }
        Diagnostic::Peers => {
            let peers = client
                .list_peers()
                .await
                .map_err(|error| error.to_string())?;
            let mut output = format!("peer_count: {}", peers.len());
            for peer in peers {
                let _ = write!(
                    output,
                    "\npeer: node_id={} state={} address={}",
                    hex(peer.node_id.as_bytes()),
                    peer_state_name(peer.state),
                    peer.address
                        .map_or_else(|| "unavailable".to_owned(), |value| value.get().to_string())
                );
            }
            Ok(output)
        }
        Diagnostic::Channels => {
            let channels = client
                .list_channels()
                .await
                .map_err(|error| error.to_string())?;
            let mut output = format!("channel_count: {}", channels.len());
            for channel in channels {
                let _ = write!(
                    output,
                    "\nchannel: id={} counterparty={} state={} funding_msat={} inbound_msat={} outbound_msat={} public={}",
                    safe_text(channel.id.as_str()),
                    hex(channel.counterparty.as_bytes()),
                    channel_state_name(channel.state),
                    optional_amount(channel.funding_amount),
                    optional_amount(channel.inbound_capacity),
                    optional_amount(channel.outbound_capacity),
                    channel.is_public.map_or("unavailable", |value| if value {
                        "true"
                    } else {
                        "false"
                    })
                );
            }
            Ok(output)
        }
        Diagnostic::Payment { direction, id } => {
            let payment = client
                .get_payment_details(&id)
                .await
                .map_err(|error| error.to_string())?
                .ok_or_else(|| "payment was not found".to_owned())?;
            format_payment(payment, direction)
        }
    }
}

fn format_payment(payment: PaymentObservation, expected: Direction) -> Result<String, String> {
    match (payment, expected) {
        (PaymentObservation::Inbound(value), Direction::Inbound) => Ok(format!(
            "direction: inbound\npayment_hash: {}\namount_msat: {}\nstate: {}\nobserved_at_ms: {}",
            hex(value.payment_hash.as_bytes()),
            optional_amount(value.amount),
            payment_state_name(value.state),
            value.observed_at_ms
        )),
        (PaymentObservation::Outgoing(value), Direction::Outbound) => Ok(format_outgoing(&value)),
        _ => Err("payment direction does not match the requested direction".to_owned()),
    }
}

fn format_outgoing(value: &OutgoingPayment) -> String {
    format!(
        "direction: outbound\npayment_hash: {}\namount_msat: {}\nfee_paid_msat: {}\nstate: {}\nobserved_at_ms: {}",
        value
            .payment_hash
            .as_ref()
            .map_or_else(|| "unavailable".to_owned(), |hash| hex(hash.as_bytes())),
        optional_amount(value.amount),
        optional_amount(value.fee_paid),
        payment_state_name(value.state),
        value.observed_at_ms
    )
}

const fn map_network(value: BitcoinNetwork) -> Network {
    match value {
        BitcoinNetwork::Regtest => Network::Regtest,
        BitcoinNetwork::Signet => Network::Signet,
        BitcoinNetwork::Testnet => Network::Testnet,
        BitcoinNetwork::Mainnet => Network::Mainnet,
    }
}

const fn network_name(value: Network) -> &'static str {
    match value {
        Network::Mainnet => "mainnet",
        Network::Testnet => "testnet",
        Network::Signet => "signet",
        Network::Regtest => "regtest",
        _ => "unknown",
    }
}
const fn payment_state_name(value: PaymentState) -> &'static str {
    match value {
        PaymentState::Created => "created",
        PaymentState::Pending => "pending",
        PaymentState::InFlight => "in_flight",
        PaymentState::Succeeded => "succeeded",
        PaymentState::Failed => "failed",
        PaymentState::Abandoned => "abandoned",
        PaymentState::Expired => "expired",
        PaymentState::RequiresReconciliation => "requires_reconciliation",
        _ => "unknown",
    }
}
const fn peer_state_name(value: gateway_domain::PeerState) -> &'static str {
    match value {
        gateway_domain::PeerState::Connecting => "connecting",
        gateway_domain::PeerState::Connected => "connected",
        gateway_domain::PeerState::Disconnected => "disconnected",
        _ => "unknown",
    }
}
const fn channel_state_name(value: gateway_domain::ChannelState) -> &'static str {
    match value {
        gateway_domain::ChannelState::PendingOpen => "pending_open",
        gateway_domain::ChannelState::AwaitingConfirmations => "awaiting_confirmations",
        gateway_domain::ChannelState::Active => "active",
        gateway_domain::ChannelState::Inactive => "inactive",
        gateway_domain::ChannelState::Closing => "closing",
        gateway_domain::ChannelState::ForceClosing => "force_closing",
        gateway_domain::ChannelState::Closed => "closed",
        _ => "unknown",
    }
}
fn optional_amount(value: Option<Amount>) -> String {
    value.map_or_else(
        || "unavailable".to_owned(),
        |amount| amount.msat().to_string(),
    )
}
fn optional_number(value: Option<u32>) -> String {
    value.map_or_else(|| "unavailable".to_owned(), |number| number.to_string())
}
fn optional_text(value: Option<&str>) -> String {
    value.map_or_else(|| "unavailable".to_owned(), safe_text)
}
fn safe_text(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                '?'
            } else {
                character
            }
        })
        .take(256)
        .collect()
}
fn hex(value: &[u8]) -> String {
    let mut output = String::with_capacity(value.len() * 2);
    for byte in value {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{Cli, Command, Diagnostic, Direction, format_outgoing};
    use clap::Parser;
    use gateway_domain::{Amount, OutgoingPayment, PaymentState};

    #[test]
    fn parses_all_read_only_diagnostics() {
        for args in [
            vec!["gateway", "diagnose", "--config", "gateway.toml", "status"],
            vec!["gateway", "diagnose", "--config", "gateway.toml", "peers"],
            vec![
                "gateway",
                "diagnose",
                "--config",
                "gateway.toml",
                "channels",
            ],
        ] {
            assert!(Cli::try_parse_from(args).is_ok());
        }
        let parsed = Cli::try_parse_from([
            "gateway",
            "diagnose",
            "--config",
            "gateway.toml",
            "payment",
            "--direction",
            "inbound",
            "--id",
            "00",
        ]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Diagnose {
                    query: Diagnostic::Payment {
                        direction: Direction::Inbound,
                        ..
                    },
                    ..
                }
            })
        ));
    }

    #[test]
    fn exposes_no_mutation_verbs() {
        for verb in [
            "pay",
            "send-payment",
            "create-invoice",
            "open-channel",
            "connect-peer",
        ] {
            assert!(Cli::try_parse_from(["gateway", verb]).is_err());
        }
    }

    #[test]
    fn outgoing_output_omits_backend_failure_text() {
        let canary = "TOP-SECRET-HMAC-CANARY";
        let payment = OutgoingPayment {
            payment_hash: None,
            amount: Amount::try_from_msat(42),
            fee_paid: None,
            state: PaymentState::RequiresReconciliation,
            failure_message: Some(canary.to_owned()),
            observed_at_ms: 7,
        };
        let rendered = format_outgoing(&payment);
        assert!(!rendered.contains(canary));
        assert!(rendered.contains("requires_reconciliation"));
    }

    #[test]
    fn requires_config_from_a_file_not_secret_flags() {
        assert!(
            Cli::try_parse_from(["gateway", "diagnose", "status", "--api-key", "secret"]).is_err()
        );
    }
}
