//! Private, read-only adapter for the pinned LDK Server API.

use bitcoin_hashes::{Hash as _, HashEngine as _, hmac::HmacEngine, sha256};
use bytes::Bytes;
use gateway_domain::{
    Amount, Balance, Channel, ChannelId, ChannelState, ErrorCategory, GatewayError, InboundPayment,
    Network, NodeId, NodeInformation, OutgoingPayment, PaymentHash, PaymentState, Peer, PeerState,
    SecretString, SocketAddress,
};
use http_body_util::{BodyExt as _, Full};
use hyper::{Request as HttpRequest, StatusCode, Version, body::Body as _, header};
use hyper_rustls::HttpsConnector;
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::TokioExecutor,
};
use ldk_server_grpc::{
    api::{
        GetBalancesRequest, GetBalancesResponse, GetNodeInfoRequest, GetPaymentDetailsRequest,
        GetPaymentDetailsResponse, ListChannelsRequest, ListChannelsResponse, ListPeersRequest,
        ListPeersResponse,
    },
    endpoints::{
        GET_BALANCES_PATH, GET_NODE_INFO_PATH, GET_PAYMENT_DETAILS_PATH, GRPC_SERVICE_PREFIX,
        LIST_CHANNELS_PATH, LIST_PEERS_PATH,
    },
    grpc::{decode_grpc_body, encode_grpc_frame},
    types::{self, PaymentDirection, PaymentStatus},
};
use prost::Message;
use rustls::RootCertStore;
use std::{
    fmt,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Configuration for the authenticated read-only LDK connection.
pub struct LdkClientConfig {
    /// HTTPS endpoint, including the `https://` scheme.
    pub endpoint: String,
    /// Pinned server certificate in PEM encoding.
    pub server_certificate_pem: Vec<u8>,
    /// Shared LDK Server HMAC key.
    pub api_key: SecretString,
    /// Maximum duration of each read request.
    pub request_timeout: Duration,
    /// Network the gateway requires the backend to report.
    pub expected_network: Network,
}

impl fmt::Debug for LdkClientConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LdkClientConfig")
            .field("endpoint", &"[HTTPS AUTHORITY]")
            .field("server_certificate_pem", &"[REDACTED]")
            .field("api_key", &self.api_key)
            .field("request_timeout", &self.request_timeout)
            .field("expected_network", &self.expected_network)
            .finish()
    }
}

/// A normalized payment observation returned by the lookup API.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PaymentObservation {
    /// An inbound payment observation.
    Inbound(InboundPayment),
    /// An outgoing payment observation.
    Outgoing(OutgoingPayment),
}

/// Authenticated adapter exposing only the Phase 3 read surface.
#[derive(Clone)]
pub struct ReadOnlyLdkClient {
    inner: Client<HttpsConnector<HttpConnector>, Full<Bytes>>,
    base_url: String,
    api_key: Arc<SecretString>,
    timeout: Duration,
    expected_network: Network,
}

impl ReadOnlyLdkClient {
    /// Builds a client after validating secure and bounded configuration.
    ///
    /// # Errors
    ///
    /// Returns a normalized validation error for an unsafe endpoint, missing
    /// credentials, invalid certificate, or out-of-range timeout.
    pub fn new(config: &LdkClientConfig) -> Result<Self, GatewayError> {
        let authority = parse_https_authority(&config.endpoint).ok_or_else(|| {
            GatewayError::new(
                ErrorCategory::InvalidArgument,
                "LDK endpoint must contain a valid HTTPS authority",
            )
        })?;
        if config.request_timeout.is_zero() || config.request_timeout > Duration::from_secs(120) {
            return Err(GatewayError::new(
                ErrorCategory::InvalidArgument,
                "LDK request timeout must be between 1ms and 120s",
            ));
        }
        if config.api_key.expose_secret().is_empty() || config.server_certificate_pem.is_empty() {
            return Err(GatewayError::new(
                ErrorCategory::InvalidArgument,
                "LDK authentication key and server certificate are required",
            ));
        }
        let mut certificates = std::io::Cursor::new(&config.server_certificate_pem);
        let mut roots = RootCertStore::empty();
        let parsed = rustls_pemfile::certs(&mut certificates)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| {
                GatewayError::new(
                    ErrorCategory::InvalidArgument,
                    "invalid LDK TLS configuration",
                )
            })?;
        if parsed.is_empty() || roots.add_parsable_certificates(parsed).0 == 0 {
            return Err(GatewayError::new(
                ErrorCategory::InvalidArgument,
                "invalid LDK TLS configuration",
            ));
        }
        let tls = rustls::ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_tls_config(tls)
            .https_only()
            .enable_http2()
            .build();
        let inner = Client::builder(TokioExecutor::new())
            .http2_only(true)
            .build(connector);
        Ok(Self {
            inner,
            base_url: format!("https://{authority}"),
            api_key: Arc::new(SecretString::new(config.api_key.expose_secret())),
            timeout: config.request_timeout,
            expected_network: config.expected_network,
        })
    }

    /// Retrieves and validates backend node information.
    ///
    /// # Errors
    ///
    /// Returns a normalized transport, validation, or network mismatch error.
    pub async fn get_node_info(&self) -> Result<NodeInformation, GatewayError> {
        let response = self
            .call(&GetNodeInfoRequest {}, GET_NODE_INFO_PATH)
            .await?;
        map_node_info(response, self.expected_network)
    }

    /// Retrieves normalized on-chain and Lightning balances.
    ///
    /// # Errors
    ///
    /// Returns a normalized transport, validation, or network mismatch error.
    pub async fn get_balances(&self) -> Result<Balance, GatewayError> {
        self.get_node_info().await?;
        let response: GetBalancesResponse =
            self.call(&GetBalancesRequest {}, GET_BALANCES_PATH).await?;
        Ok(Balance {
            onchain: Some(amount_from_sat(response.spendable_onchain_balance_sats)?),
            lightning: Some(amount_from_sat(response.total_lightning_balance_sats)?),
            inbound_capacity: None,
            outbound_capacity: None,
            observed_at_ms: now_ms(),
        })
    }

    /// Lists normalized peers.
    ///
    /// # Errors
    ///
    /// Returns a normalized transport, validation, or network mismatch error.
    pub async fn list_peers(&self) -> Result<Vec<Peer>, GatewayError> {
        self.get_node_info().await?;
        let response: ListPeersResponse = self.call(&ListPeersRequest {}, LIST_PEERS_PATH).await?;
        response.peers.iter().map(map_peer).collect()
    }

    /// Lists normalized channels.
    ///
    /// # Errors
    ///
    /// Returns a normalized transport, validation, or network mismatch error.
    pub async fn list_channels(&self) -> Result<Vec<Channel>, GatewayError> {
        self.get_node_info().await?;
        let response: ListChannelsResponse = self
            .call(&ListChannelsRequest {}, LIST_CHANNELS_PATH)
            .await?;
        response.channels.into_iter().map(map_channel).collect()
    }

    /// Retrieves a normalized payment by the upstream hex payment ID.
    ///
    /// # Errors
    ///
    /// Returns a normalized validation, transport, mapping, or network mismatch
    /// error.
    pub async fn get_payment_details(
        &self,
        payment_id: &str,
    ) -> Result<Option<PaymentObservation>, GatewayError> {
        if payment_id.len() != 64 || decode_hex(payment_id).is_err() {
            return Err(GatewayError::new(
                ErrorCategory::InvalidArgument,
                "invalid payment ID",
            ));
        }
        self.get_node_info().await?;
        let response: GetPaymentDetailsResponse = self
            .call(
                &GetPaymentDetailsRequest {
                    payment_id: payment_id.to_owned(),
                },
                GET_PAYMENT_DETAILS_PATH,
            )
            .await?;
        response.payment.as_ref().map(map_payment).transpose()
    }

    async fn call<Request, Response>(
        &self,
        request: &Request,
        method: &str,
    ) -> Result<Response, GatewayError>
    where
        Request: Message,
        Response: Message + Default,
    {
        tokio::time::timeout(self.timeout, self.grpc_unary(request, method))
            .await
            .map_err(|_| {
                GatewayError::new(
                    ErrorCategory::BackendUnavailable,
                    "LDK read request timed out",
                )
            })?
            .map_err(map_transport_error)
    }

    async fn grpc_unary<Request, Response>(
        &self,
        request: &Request,
        method: &str,
    ) -> Result<Response, TransportError>
    where
        Request: Message,
        Response: Message + Default,
    {
        if !is_approved_read_method(method) {
            return Err(TransportError::InvalidArgument);
        }
        let body = encode_grpc_frame(&request.encode_to_vec()).to_vec();
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| TransportError::Internal)?
            .as_secs();
        let auth_header = compute_auth_header(self.api_key.expose_secret(), timestamp, &body);
        let request = HttpRequest::post(format!(
            "{}{}{}",
            self.base_url, GRPC_SERVICE_PREFIX, method
        ))
        .version(Version::HTTP_2)
        .header(header::CONTENT_TYPE, "application/grpc+proto")
        .header(header::CONTENT_LENGTH, body.len())
        .header("grpc-timeout", format!("{}m", self.timeout.as_millis()))
        .header(header::TE, "trailers")
        .header("x-auth", auth_header)
        .body(Full::new(Bytes::from(body)))
        .map_err(|_| TransportError::InvalidArgument)?;
        let response = self
            .inner
            .request(request)
            .await
            .map_err(|_| TransportError::Unavailable)?;
        if response.version() != Version::HTTP_2 || response.status() != StatusCode::OK {
            return Err(TransportError::Unavailable);
        }
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .ok_or(TransportError::Internal)?;
        if !content_type.starts_with("application/grpc") {
            return Err(TransportError::Internal);
        }
        let initial_status = response.headers().get("grpc-status").cloned();
        let (payload, trailers) = read_bounded_response(response.into_body()).await?;
        let status = trailers
            .as_ref()
            .and_then(|headers| headers.get("grpc-status"))
            .or(initial_status.as_ref())
            .ok_or(TransportError::Internal)?;
        map_grpc_status(status)?;
        let message = decode_grpc_body(&payload).map_err(|_| TransportError::Internal)?;
        Response::decode(message).map_err(|_| TransportError::Internal)
    }
}

fn parse_https_authority(endpoint: &str) -> Option<http::uri::Authority> {
    let uri = endpoint.parse::<http::Uri>().ok()?;
    if uri.scheme_str() != Some("https") || uri.path_and_query()?.as_str() != "/" {
        return None;
    }
    let authority = uri.authority()?;
    let has_port = authority.as_str().strip_prefix('[').map_or_else(
        || authority.as_str().contains(':'),
        |value| value.contains("]:"),
    );
    if authority.as_str().len() > 255
        || authority.host().is_empty()
        || authority.as_str().contains('@')
        || (has_port && authority.port_u16().is_none())
    {
        return None;
    }
    Some(authority.clone())
}

fn is_approved_read_method(method: &str) -> bool {
    matches!(
        method,
        GET_NODE_INFO_PATH
            | GET_BALANCES_PATH
            | LIST_PEERS_PATH
            | LIST_CHANNELS_PATH
            | GET_PAYMENT_DETAILS_PATH
    )
}

fn compute_auth_header(api_key: &str, timestamp: u64, body: &[u8]) -> String {
    let mut engine: HmacEngine<sha256::Hash> = HmacEngine::new(api_key.as_bytes());
    engine.input(&timestamp.to_be_bytes());
    engine.input(body);
    let signature = bitcoin_hashes::hmac::Hmac::<sha256::Hash>::from_engine(engine);
    format!("HMAC {timestamp}:{signature}")
}

#[derive(Clone, Copy, Debug)]
enum TransportError {
    Authentication,
    InvalidArgument,
    NotReady,
    Unsupported,
    Unavailable,
    Internal,
}

async fn read_bounded_response(
    mut body: hyper::body::Incoming,
) -> Result<(Vec<u8>, Option<hyper::HeaderMap>), TransportError> {
    const MAX_RESPONSE_BYTES: usize = 10 * 1024 * 1024;
    if body
        .size_hint()
        .exact()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err(TransportError::Internal);
    }
    let mut payload = Vec::new();
    let mut trailers = None;
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|_| TransportError::Unavailable)?;
        if frame.is_trailers() {
            trailers = frame.into_trailers().ok();
            continue;
        }
        let Ok(chunk) = frame.into_data() else {
            continue;
        };
        let next_len = payload
            .len()
            .checked_add(chunk.len())
            .ok_or(TransportError::Internal)?;
        if next_len > MAX_RESPONSE_BYTES {
            return Err(TransportError::Internal);
        }
        payload.extend_from_slice(&chunk);
    }
    Ok((payload, trailers))
}

fn map_grpc_status(value: &hyper::header::HeaderValue) -> Result<(), TransportError> {
    let status = value
        .to_str()
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .ok_or(TransportError::Internal)?;
    match status {
        0 => Ok(()),
        3 => Err(TransportError::InvalidArgument),
        4 | 14 => Err(TransportError::Unavailable),
        9 => Err(TransportError::NotReady),
        12 => Err(TransportError::Unsupported),
        16 => Err(TransportError::Authentication),
        _ => Err(TransportError::Internal),
    }
}

fn map_node_info(
    value: ldk_server_grpc::api::GetNodeInfoResponse,
    expected: Network,
) -> Result<NodeInformation, GatewayError> {
    let network = map_network(value.network)?;
    expected
        .ensure_matches(network)
        .map_err(GatewayError::from)?;
    Ok(NodeInformation {
        node_id: NodeId::from_bytes(&decode_hex(&value.node_id)?).map_err(invalid_backend)?,
        network,
        alias: value.node_alias,
        backend_version: None,
        block_height: value.current_best_block.map(|block| block.height),
    })
}

fn map_network(value: i32) -> Result<Network, GatewayError> {
    match types::Network::from_i32(value) {
        Some(types::Network::Bitcoin) => Ok(Network::Mainnet),
        Some(types::Network::Testnet) => Ok(Network::Testnet),
        Some(types::Network::Signet) => Ok(Network::Signet),
        Some(types::Network::Regtest) => Ok(Network::Regtest),
        Some(types::Network::Testnet4) | None => {
            Err(invalid_backend("unsupported backend network"))
        }
    }
}

fn map_peer(value: &types::Peer) -> Result<Peer, GatewayError> {
    Ok(Peer {
        node_id: NodeId::from_bytes(&decode_hex(&value.node_id)?).map_err(invalid_backend)?,
        address: SocketAddress::parse(&value.address).ok(),
        state: if value.is_connected {
            PeerState::Connected
        } else {
            PeerState::Disconnected
        },
        observed_at_ms: now_ms(),
    })
}

fn map_channel(value: types::Channel) -> Result<Channel, GatewayError> {
    Ok(Channel {
        id: ChannelId::new(value.channel_id).map_err(invalid_backend)?,
        counterparty: NodeId::from_bytes(&decode_hex(&value.counterparty_node_id)?)
            .map_err(invalid_backend)?,
        state: if value.is_channel_ready {
            ChannelState::Active
        } else {
            ChannelState::Unknown
        },
        funding_amount: Some(amount_from_sat(value.channel_value_sats)?),
        inbound_capacity: Amount::try_from_msat(value.inbound_capacity_msat),
        outbound_capacity: Amount::try_from_msat(value.outbound_capacity_msat),
        is_public: Some(value.is_announced),
        observed_at_ms: now_ms(),
    })
}

fn map_payment(value: &types::Payment) -> Result<PaymentObservation, GatewayError> {
    let payment_hash = value
        .kind
        .as_ref()
        .and_then(|kind| kind.kind.as_ref())
        .and_then(|kind| match kind {
            types::payment_kind::Kind::Bolt11(bolt11) => Some(bolt11.hash.as_str()),
            _ => None,
        })
        .map(|hash| {
            decode_hex(hash)
                .and_then(|bytes| PaymentHash::from_bytes(&bytes).map_err(invalid_backend))
        })
        .transpose()?;
    let amount = value.amount_msat.map(amount_from_msat).transpose()?;
    let state = match PaymentStatus::from_i32(value.status) {
        Some(PaymentStatus::Pending) => PaymentState::Pending,
        Some(PaymentStatus::Succeeded) => PaymentState::Succeeded,
        Some(PaymentStatus::Failed) => PaymentState::Failed,
        None => PaymentState::RequiresReconciliation,
    };
    let observed_at_ms = value.latest_update_timestamp.saturating_mul(1_000);
    match PaymentDirection::from_i32(value.direction) {
        Some(PaymentDirection::Inbound) => Ok(PaymentObservation::Inbound(InboundPayment {
            payment_hash: payment_hash
                .ok_or_else(|| invalid_backend("inbound payment has no BOLT11 hash"))?,
            invoice_id: None,
            amount,
            state,
            observed_at_ms,
        })),
        Some(PaymentDirection::Outbound) => Ok(PaymentObservation::Outgoing(OutgoingPayment {
            payment_hash,
            amount,
            fee_paid: value.fee_paid_msat.map(amount_from_msat).transpose()?,
            state,
            failure_message: None,
            observed_at_ms,
        })),
        None => Err(invalid_backend("unknown payment direction")),
    }
}

fn amount_from_sat(value: u64) -> Result<Amount, GatewayError> {
    Amount::checked_from_sat(value).ok_or_else(|| invalid_backend("backend amount exceeds bounds"))
}
fn amount_from_msat(value: u64) -> Result<Amount, GatewayError> {
    Amount::try_from_msat(value).ok_or_else(|| invalid_backend("backend amount exceeds bounds"))
}
fn invalid_backend(error: impl fmt::Display) -> GatewayError {
    GatewayError::new(
        ErrorCategory::Internal,
        format!("invalid LDK response: {error}"),
    )
}
fn map_transport_error(error: TransportError) -> GatewayError {
    let category = match error {
        TransportError::Authentication => ErrorCategory::AuthenticationFailed,
        TransportError::InvalidArgument => ErrorCategory::InvalidArgument,
        TransportError::NotReady => ErrorCategory::BackendNotReady,
        TransportError::Unsupported => ErrorCategory::UnsupportedCapability,
        TransportError::Unavailable => ErrorCategory::BackendUnavailable,
        TransportError::Internal => ErrorCategory::Internal,
    };
    GatewayError::new(category, "LDK read request failed")
}
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |value| {
            u64::try_from(value.as_millis()).unwrap_or(u64::MAX)
        })
}
fn decode_hex(value: &str) -> Result<Vec<u8>, GatewayError> {
    if value.len() % 2 != 0 {
        return Err(invalid_backend("invalid hex length"));
    }
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let text = std::str::from_utf8(pair).map_err(invalid_backend)?;
            u8::from_str_radix(text, 16).map_err(invalid_backend)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{LdkClientConfig, compute_auth_header, is_approved_read_method, map_network};
    use gateway_domain::{Network, SecretString};
    use ldk_server_grpc::endpoints::{
        BOLT11_SEND_PATH, CONNECT_PEER_PATH, FORCE_CLOSE_CHANNEL_PATH, GET_BALANCES_PATH,
        GET_NODE_INFO_PATH, GET_PAYMENT_DETAILS_PATH, LIST_CHANNELS_PATH, LIST_PEERS_PATH,
        OPEN_CHANNEL_PATH,
    };
    use std::time::Duration;

    #[test]
    fn config_debug_redacts_credentials() {
        let config = LdkClientConfig {
            endpoint: "https://sentinel@127.0.0.1:3536".to_owned(),
            server_certificate_pem: b"secret-cert".to_vec(),
            api_key: SecretString::new("secret-key"),
            request_timeout: Duration::from_secs(5),
            expected_network: Network::Regtest,
        };
        let rendered = format!("{config:?}");
        assert!(!rendered.contains("secret-cert"));
        assert!(!rendered.contains("secret-key"));
        assert!(!rendered.contains("sentinel"));
    }

    #[test]
    fn network_mapping_fails_closed() {
        assert_eq!(map_network(4), Ok(Network::Regtest));
        assert!(map_network(2).is_err());
        assert!(map_network(999).is_err());
    }

    #[test]
    fn authentication_header_matches_pinned_byte_contract() {
        let header = compute_auth_header("test", 1, &[0, 0, 0, 0, 0]);
        assert_eq!(
            header,
            "HMAC 1:38732ff9342fad7a182a8aa4ea6569959cb3ec0b87a7c403b2938365b45d6278"
        );
    }

    #[test]
    fn transport_allow_list_contains_only_phase_three_reads() {
        for path in [
            GET_NODE_INFO_PATH,
            GET_BALANCES_PATH,
            LIST_PEERS_PATH,
            LIST_CHANNELS_PATH,
            GET_PAYMENT_DETAILS_PATH,
        ] {
            assert!(is_approved_read_method(path));
        }
        for path in [
            BOLT11_SEND_PATH,
            CONNECT_PEER_PATH,
            OPEN_CHANNEL_PATH,
            FORCE_CLOSE_CHANNEL_PATH,
        ] {
            assert!(!is_approved_read_method(path));
        }
    }
}

#[cfg(test)]
mod wire_tests;
