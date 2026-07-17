use super::{LdkClientConfig, ReadOnlyLdkClient, is_approved_read_method};
use bitcoin_hashes::{Hash as _, HashEngine as _, hmac::HmacEngine, sha256};
use bytes::Bytes;
use futures_util::stream;
use gateway_domain::{ErrorCategory, Network, SecretString};
use http_body_util::{BodyExt as _, StreamBody, combinators::BoxBody};
use hyper::{
    Request, Response, StatusCode,
    body::{Frame, Incoming},
    service::service_fn,
};
use hyper_util::rt::{TokioExecutor, TokioIo};
use ldk_server_grpc::{
    api::GetNodeInfoResponse,
    endpoints::{GET_NODE_INFO_PATH, GRPC_SERVICE_PREFIX},
    grpc::encode_grpc_frame,
};
use prost::Message as _;
use rcgen::generate_simple_self_signed;
use rustls::{ServerConfig, pki_types::PrivatePkcs8KeyDer};
use std::{
    convert::Infallible,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{net::TcpListener, sync::Notify, task::JoinHandle};
use tokio_rustls::TlsAcceptor;

const API_KEY: &str = "phase-three-wire-test-key";
const NODE_ID: &str = "0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

#[derive(Default)]
struct Observations {
    accepted_paths: Vec<String>,
    rejected_paths: Vec<String>,
    verified_framed_body: bool,
}

struct FakeServer {
    authority: String,
    certificate_pem: Vec<u8>,
    observations: Arc<Mutex<Observations>>,
    request_started: Arc<Notify>,
    task: JoinHandle<()>,
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl FakeServer {
    async fn start(response_delay: Duration) -> Self {
        let certified = generate_simple_self_signed(vec!["127.0.0.1".to_owned()]);
        assert!(certified.is_ok());
        let Ok(certified) = certified else {
            unreachable!()
        };
        let certificate_pem = certified.cert.pem().into_bytes();
        let key = PrivatePkcs8KeyDer::from(certified.key_pair.serialize_der());
        let tls = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(vec![certified.cert.der().clone()], key.into());
        assert!(tls.is_ok());
        let Ok(mut tls) = tls else { unreachable!() };
        tls.alpn_protocols = vec![b"h2".to_vec()];
        let acceptor = TlsAcceptor::from(Arc::new(tls));
        let listener = TcpListener::bind("127.0.0.1:0").await;
        assert!(listener.is_ok());
        let Ok(listener) = listener else {
            unreachable!()
        };
        let address = listener.local_addr();
        assert!(address.is_ok());
        let authority = match address {
            Ok(value) => value.to_string(),
            Err(_) => unreachable!(),
        };
        let observations = Arc::new(Mutex::new(Observations::default()));
        let request_started = Arc::new(Notify::new());
        let task_observations = Arc::clone(&observations);
        let task_started = Arc::clone(&request_started);
        let task = tokio::spawn(async move {
            loop {
                let accepted = listener.accept().await;
                let Ok((stream, _)) = accepted else { break };
                let acceptor = acceptor.clone();
                let observations = Arc::clone(&task_observations);
                let request_started = Arc::clone(&task_started);
                tokio::spawn(async move {
                    let Ok(stream) = acceptor.accept(stream).await else {
                        return;
                    };
                    let service = service_fn(move |request| {
                        handle_request(
                            request,
                            Arc::clone(&observations),
                            Arc::clone(&request_started),
                            response_delay,
                        )
                    });
                    let _result = hyper::server::conn::http2::Builder::new(TokioExecutor::new())
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        Self {
            authority,
            certificate_pem,
            observations,
            request_started,
            task,
        }
    }

    fn client(
        &self,
        api_key: &str,
        certificate_pem: Vec<u8>,
        timeout: Duration,
    ) -> ReadOnlyLdkClient {
        self.client_for_network(api_key, certificate_pem, timeout, Network::Regtest)
    }

    fn client_for_network(
        &self,
        api_key: &str,
        certificate_pem: Vec<u8>,
        timeout: Duration,
        expected_network: Network,
    ) -> ReadOnlyLdkClient {
        let result = ReadOnlyLdkClient::new(&LdkClientConfig {
            endpoint: format!("https://{}", self.authority),
            server_certificate_pem: certificate_pem,
            api_key: SecretString::new(api_key),
            request_timeout: timeout,
            expected_network,
        });
        assert!(result.is_ok());
        match result {
            Ok(value) => value,
            Err(_) => unreachable!(),
        }
    }
}

async fn handle_request(
    request: Request<Incoming>,
    observations: Arc<Mutex<Observations>>,
    request_started: Arc<Notify>,
    response_delay: Duration,
) -> Result<Response<BoxBody<Bytes, Infallible>>, Infallible> {
    request_started.notify_waiters();
    let path = request.uri().path().to_owned();
    let method = path.strip_prefix(GRPC_SERVICE_PREFIX).unwrap_or("");
    if !is_approved_read_method(method) {
        if let Ok(mut state) = observations.lock() {
            state.rejected_paths.push(path);
        }
        return Ok(grpc_response(12, Bytes::new()));
    }
    let auth = request
        .headers()
        .get("x-auth")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = request.into_body().collect().await;
    let body = match body {
        Ok(value) => value.to_bytes(),
        Err(_) => return Ok(grpc_response(13, Bytes::new())),
    };
    let verified_framed_body = auth.as_deref().is_some_and(|header| {
        verify_auth(header, &body, API_KEY)
            && body.len() >= 5
            && !verify_auth(header, &body[5..], API_KEY)
    });
    if !verified_framed_body {
        return Ok(grpc_response(16, Bytes::new()));
    }
    if let Ok(mut state) = observations.lock() {
        state.accepted_paths.push(path.clone());
        state.verified_framed_body = true;
    }
    tokio::time::sleep(response_delay).await;
    if path == format!("{GRPC_SERVICE_PREFIX}{GET_NODE_INFO_PATH}") {
        let message = GetNodeInfoResponse {
            node_id: NODE_ID.to_owned(),
            network: 4,
            ..Default::default()
        };
        return Ok(grpc_response(
            0,
            encode_grpc_frame(&message.encode_to_vec()),
        ));
    }
    Ok(grpc_response(12, Bytes::new()))
}

fn verify_auth(header: &str, body: &[u8], api_key: &str) -> bool {
    let Some(auth) = header.strip_prefix("HMAC ") else {
        return false;
    };
    let Some((timestamp, provided)) = auth.split_once(':') else {
        return false;
    };
    let Ok(timestamp) = timestamp.parse::<u64>() else {
        return false;
    };
    let mut engine: HmacEngine<sha256::Hash> = HmacEngine::new(api_key.as_bytes());
    engine.input(&timestamp.to_be_bytes());
    engine.input(body);
    let expected = bitcoin_hashes::hmac::Hmac::<sha256::Hash>::from_engine(engine);
    expected.to_string() == provided
}

fn grpc_response(status: u32, body: Bytes) -> Response<BoxBody<Bytes, Infallible>> {
    let mut trailers = hyper::HeaderMap::new();
    let status_value = status.to_string().parse();
    assert!(status_value.is_ok());
    if let Ok(status_value) = status_value {
        trailers.insert("grpc-status", status_value);
    }
    let frames = stream::iter([
        Ok::<_, Infallible>(Frame::data(body)),
        Ok(Frame::trailers(trailers)),
    ]);
    let result = Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "application/grpc+proto")
        .body(StreamBody::new(frames).boxed());
    assert!(result.is_ok());
    match result {
        Ok(value) => value,
        Err(_) => unreachable!(),
    }
}

#[tokio::test]
async fn valid_certificate_and_body_bound_hmac_return_node_info() {
    let server = FakeServer::start(Duration::ZERO).await;
    let client = server.client(
        API_KEY,
        server.certificate_pem.clone(),
        Duration::from_secs(2),
    );
    let result = client.get_node_info().await;
    assert!(result.is_ok());
    if let Ok(node) = result {
        assert_eq!(node.network, Network::Regtest);
    }
    let state = server.observations.lock();
    assert!(state.is_ok());
    if let Ok(state) = state {
        assert!(state.verified_framed_body);
        assert_eq!(
            state.accepted_paths,
            vec![format!("{GRPC_SERVICE_PREFIX}{GET_NODE_INFO_PATH}")]
        );
        assert!(state.rejected_paths.is_empty());
    }
}

#[tokio::test]
async fn wrong_certificate_is_rejected_before_rpc() {
    let server = FakeServer::start(Duration::ZERO).await;
    let wrong = generate_simple_self_signed(vec!["127.0.0.1".to_owned()]);
    assert!(wrong.is_ok());
    let wrong_pem = match wrong {
        Ok(value) => value.cert.pem().into_bytes(),
        Err(_) => unreachable!(),
    };
    let client = server.client(API_KEY, wrong_pem, Duration::from_secs(2));
    let error = client.get_node_info().await;
    assert!(matches!(
        error,
        Err(ref value) if value.category == ErrorCategory::BackendUnavailable
    ));
    if let Ok(state) = server.observations.lock() {
        assert!(state.accepted_paths.is_empty());
    }
}

#[tokio::test]
async fn wrong_api_key_is_rejected_as_authentication_failure() {
    let server = FakeServer::start(Duration::ZERO).await;
    let client = server.client(
        "wrong-api-key",
        server.certificate_pem.clone(),
        Duration::from_secs(2),
    );
    let error = client.get_node_info().await;
    assert!(matches!(
        error,
        Err(ref value) if value.category == ErrorCategory::AuthenticationFailed
    ));
    if let Ok(state) = server.observations.lock() {
        assert!(state.accepted_paths.is_empty());
    }
}

#[tokio::test]
async fn wrong_network_is_rejected_after_authenticated_response() {
    let server = FakeServer::start(Duration::ZERO).await;
    let client = server.client_for_network(
        API_KEY,
        server.certificate_pem.clone(),
        Duration::from_secs(2),
        Network::Signet,
    );
    let error = client.get_node_info().await;
    assert!(matches!(
        error,
        Err(ref value) if value.category == ErrorCategory::NetworkMismatch
    ));
    if let Ok(state) = server.observations.lock() {
        assert!(state.verified_framed_body);
        assert_eq!(state.accepted_paths.len(), 1);
    }
}

#[tokio::test]
async fn timeout_cancels_a_pending_wire_request() {
    let server = FakeServer::start(Duration::from_secs(2)).await;
    let client = server.client(
        API_KEY,
        server.certificate_pem.clone(),
        Duration::from_millis(30),
    );
    let error = client.get_node_info().await;
    assert!(matches!(
        error,
        Err(ref value) if value.category == ErrorCategory::BackendUnavailable
    ));
}

#[tokio::test]
async fn dropping_the_call_future_cancels_the_client_task() {
    let server = FakeServer::start(Duration::from_secs(2)).await;
    let client = server.client(
        API_KEY,
        server.certificate_pem.clone(),
        Duration::from_secs(5),
    );
    let task = tokio::spawn(async move { client.get_node_info().await });
    server.request_started.notified().await;
    task.abort();
    let joined = task.await;
    assert!(joined.is_err());
    if let Err(error) = joined {
        assert!(error.is_cancelled());
    }
}
