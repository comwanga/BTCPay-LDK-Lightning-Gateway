//! Versioned public wire contract for the `BTCPay` LDK Gateway.
//!
//! The protobuf source in `proto/gateway/v1` is authoritative and deliberately
//! independent of LDK Server's protobuf API. Rust messages are generated into
//! Cargo's `OUT_DIR` during a build and are not checked into source control.
//! This avoids stale generated files while the pinned `prost` version
//! and vendored `protoc` keep generation reproducible. Other language clients
//! should generate from the same tagged protobuf source.
//!
//! Phase 2 intentionally does not generate transport client/server code. The
//! service definition remains authoritative in the protobuf source and will be
//! wired only in its approved service phase.

/// Gateway API version 1.
#[allow(clippy::all, clippy::pedantic, missing_docs)]
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/gateway.v1.rs"));
}

#[cfg(test)]
mod tests {
    use super::v1::{GetNodeInfoResponse, Network};
    use prost::Message;

    #[test]
    fn protobuf_round_trip_preserves_known_enum() {
        let source = GetNodeInfoResponse {
            network: Network::Regtest.into(),
            node_id: vec![2; 33],
            alias: "test-node".to_owned(),
            api_version: "gateway.v1".to_owned(),
        };

        let result = GetNodeInfoResponse::decode(source.encode_to_vec().as_slice());
        assert!(result.is_ok());
        if let Ok(decoded) = result {
            assert_eq!(decoded, source);
            assert_eq!(decoded.network(), Network::Regtest);
        }
    }

    #[test]
    fn protobuf_round_trip_preserves_unknown_enum_number() {
        let source = GetNodeInfoResponse {
            network: 8_675_309,
            node_id: vec![],
            alias: String::new(),
            api_version: "gateway.v1".to_owned(),
        };

        let result = GetNodeInfoResponse::decode(source.encode_to_vec().as_slice());
        assert!(result.is_ok());
        if let Ok(decoded) = result {
            assert_eq!(decoded.network, 8_675_309);
            assert!(Network::try_from(decoded.network).is_err());
            assert_eq!(decoded.network(), Network::Unspecified);
        }
    }
}
