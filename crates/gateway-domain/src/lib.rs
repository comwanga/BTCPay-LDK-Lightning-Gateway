//! Transport-independent gateway primitives.
//!
//! This crate must not depend on protobuf, RPC, persistence, web frameworks, or
//! BTCPay-specific types.

use std::fmt;

mod capability;
mod channels;
mod error;
mod node;
mod operations;
mod payments;
mod primitives;

pub use capability::{Capability, CapabilityError, CapabilityId, CapabilitySet, CapabilityState};
pub use channels::{Channel, ChannelId, ChannelState, ChannelValidationError, Peer, PeerState};
pub use error::{ErrorCategory, GatewayError};
pub use node::{Balance, HealthState, NodeHealth, NodeInformation};
pub use operations::{
    IdempotencyKey, IdempotencyRecord, IdempotencyState, OperationKind, OperationMetadata,
    OperationValidationError, ReconciliationItem, ReconciliationReason,
};
pub use payments::{
    InboundPayment, Invoice, InvoiceStatus, InvoiceValidationError, OutgoingPayment, PaymentState,
    PaymentTransitionError,
};
pub use primitives::{
    Amount, Network, NetworkMismatch, NodeId, PaymentHash, PrimitiveError, SocketAddress,
};

/// A secret value whose formatting implementations are always redacted.
///
/// Access is deliberately explicit through [`SecretString::expose_secret`].
#[derive(Default)]
pub struct SecretString(String);

impl SecretString {
    /// Wraps a secret string.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Borrows the secret value for use at an authenticated boundary.
    #[must_use]
    pub fn expose_secret(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretString([REDACTED])")
    }
}

impl fmt::Display for SecretString {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Amount, Capability, CapabilityId, CapabilitySet, CapabilityState, ErrorCategory,
        GatewayError, IdempotencyKey, IdempotencyRecord, IdempotencyState, Invoice, InvoiceStatus,
        Network, NodeId, OperationKind, PaymentState, PrimitiveError, ReconciliationItem,
        ReconciliationReason, SecretString, SocketAddress,
    };

    #[test]
    fn display_is_redacted() {
        let secret = SecretString::new("gateway-api-key");
        assert_eq!(secret.to_string(), "[REDACTED]");
        assert!(!secret.to_string().contains(secret.expose_secret()));
    }

    #[test]
    fn debug_is_redacted() {
        let secret = SecretString::new("gateway-api-key");
        let rendered = format!("{secret:?}");
        assert_eq!(rendered, "SecretString([REDACTED])");
        assert!(!rendered.contains(secret.expose_secret()));

        let pretty = format!("{secret:#?}");
        assert!(!pretty.contains(secret.expose_secret()));
    }

    #[test]
    fn amount_arithmetic_never_wraps() {
        let two = Amount::try_from_msat(2);
        let three = Amount::try_from_msat(3);
        assert!(two.is_some());
        assert!(three.is_some());
        if let (Some(two), Some(three)) = (two, three) {
            assert_eq!(two.checked_add(three), Amount::try_from_msat(5));
        }
        assert_eq!(Amount::MAX.checked_add(Amount::MAX), None);
        assert_eq!(Amount::try_from_msat(Amount::MAX.msat() + 1), None);
        assert_eq!(Amount::checked_from_sat(u64::MAX), None);
    }

    #[test]
    fn network_mismatch_converts_to_normalized_error() {
        let mismatch = Network::Regtest
            .ensure_matches(Network::Signet)
            .err()
            .map(GatewayError::from);
        assert!(matches!(
            mismatch,
            Some(GatewayError {
                category: ErrorCategory::NetworkMismatch,
                ..
            })
        ));
    }

    #[test]
    fn rejects_invalid_public_keys_and_socket_addresses() {
        let mut invalid_curve_point = [0xff_u8; 33];
        invalid_curve_point[0] = 2;
        assert!(matches!(
            NodeId::from_bytes(&invalid_curve_point),
            Err(PrimitiveError::InvalidNodeId)
        ));
        assert!(SocketAddress::parse("example.com:9735").is_err());
        assert!(SocketAddress::parse("127.0.0.1:0").is_err());
    }

    #[test]
    fn rejects_invalid_invoice_boundaries() {
        let invoice = Invoice {
            id: "invoice-1".to_owned(),
            encoded: "lnbcrt-placeholder".to_owned(),
            payment_hash: None,
            amount: None,
            network: Network::Regtest,
            payee: None,
            created_at_ms: 10,
            expires_at_ms: 10,
            status: InvoiceStatus::Unpaid,
        };
        assert!(invoice.validate().is_err());
    }

    #[test]
    fn payment_transitions_are_conservative() {
        assert_eq!(
            PaymentState::Created.transition_to(PaymentState::Pending),
            Ok(PaymentState::Pending)
        );
        assert!(
            PaymentState::Succeeded
                .transition_to(PaymentState::Failed)
                .is_err()
        );
        assert_eq!(
            PaymentState::Succeeded.transition_to(PaymentState::RequiresReconciliation),
            Ok(PaymentState::RequiresReconciliation)
        );
        assert_eq!(
            PaymentState::RequiresReconciliation.transition_to(PaymentState::Succeeded),
            Ok(PaymentState::Succeeded)
        );
    }

    #[test]
    fn only_supported_capabilities_are_invokable() {
        let values = [
            Capability {
                id: CapabilityId::NodeInfo,
                state: CapabilityState::Supported,
                explanation: None,
                upstream_requirement: None,
            },
            Capability {
                id: CapabilityId::PaymentSend,
                state: CapabilityState::Experimental,
                explanation: None,
                upstream_requirement: None,
            },
            Capability {
                id: CapabilityId::ChannelOpen,
                state: CapabilityState::Unknown,
                explanation: None,
                upstream_requirement: None,
            },
        ];
        let result = CapabilitySet::new(values);
        assert!(result.is_ok());
        if let Ok(set) = result {
            assert!(set.can_invoke(CapabilityId::NodeInfo));
            assert!(!set.can_invoke(CapabilityId::PaymentSend));
            assert!(!set.can_invoke(CapabilityId::ChannelOpen));
        }
    }

    #[test]
    fn duplicate_capabilities_are_rejected() {
        let capability = Capability {
            id: CapabilityId::NodeInfo,
            state: CapabilityState::Supported,
            explanation: None,
            upstream_requirement: None,
        };
        let duplicate = Capability {
            state: CapabilityState::Unsupported,
            ..capability.clone()
        };
        assert!(CapabilitySet::new([capability, duplicate]).is_err());
    }

    #[test]
    fn idempotency_conflicts_are_detected() {
        let key = IdempotencyKey::new("checkout-42");
        assert!(key.is_ok());
        if let Ok(key) = key {
            let record = IdempotencyRecord {
                caller_id: "store-1".to_owned(),
                operation: OperationKind::SendPayment,
                key,
                request_digest: [1_u8; 32],
                state: IdempotencyState::Reserved,
                created_at_ms: 1,
                updated_at_ms: 1,
                result_reference: None,
            };
            assert!(record.ensure_same_request(&[1_u8; 32]).is_ok());
            assert!(record.ensure_same_request(&[2_u8; 32]).is_err());
        }
    }

    #[test]
    fn reconciliation_attempts_do_not_wrap() {
        let mut item = ReconciliationItem {
            id: "item-1".to_owned(),
            payment_hash: None,
            reason: ReconciliationReason::UnknownOutcome,
            attempts: u32::MAX,
            first_seen_at_ms: 1,
            next_attempt_at_ms: None,
            last_error: None,
        };
        assert!(item.record_attempt().is_err());
        assert_eq!(item.attempts, u32::MAX);
    }

    #[test]
    fn serde_round_trip_preserves_capabilities() {
        let set = CapabilitySet::new([Capability {
            id: CapabilityId::InvoiceCreate,
            state: CapabilityState::VersionRestricted,
            explanation: Some("requires a newer backend".to_owned()),
            upstream_requirement: Some("minimum compatible revision".to_owned()),
        }]);
        assert!(set.is_ok());
        if let Ok(set) = set {
            let encoded = serde_json::to_string(&set);
            assert!(encoded.is_ok());
            if let Ok(encoded) = encoded {
                let decoded = serde_json::from_str::<CapabilitySet>(&encoded);
                assert!(decoded.is_ok());
                if let Ok(decoded) = decoded {
                    assert_eq!(decoded, set);
                }
            }
        }
    }
}
