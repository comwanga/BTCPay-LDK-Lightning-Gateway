# BTCPay / LDK operation compatibility matrix

Baseline: BTCPayServer.Lightning `98604231c4fdf032a435766a1c79c94e8ccb9487`
and LDK Server `0e4434d7083ae9926c73f26e7cd52f00bde44d37`.
“Mapped” means an upstream method exists, not that the gateway is implemented or
the behavior is proven compatible.

| Gateway operation | BTCPay contract | LDK Server evidence | Assessment / gap |
| --- | --- | --- | --- |
| Node info and network | `GetInfo` | `GetNodeInfo` returns identity/network/sync data | Mapped; define readiness thresholds and version pin |
| Balances | `GetBalance` | `GetBalances` | Mapped; normalize unavailable/claimable categories without false precision |
| Deposit address | `GetDepositAddress` | `OnchainReceive` | Mapped but outside initial Lightning core |
| Fixed BOLT11 invoice | `CreateInvoice` | `Bolt11Receive` | Mapped; verify units, expiry, description/hash semantics in contract tests |
| Amountless BOLT11 invoice | parameterized creation | `Bolt11Receive` request supports optional amount | Mapped, capability-qualified |
| Decode BOLT11 | no required interface method | `DecodeInvoice` | Gateway API extension; keep out of core adapter contract |
| Inbound lookup | `GetInvoice` | `GetPaymentDetails` by payment ID plus `ListPayments` | Partial: prove stable mapping from BTCPay invoice/payment hash to LDK payment ID and retention |
| Invoice listener | `Listen` / `WaitInvoice` | `SubscribeEvents` | Partial: best-effort only; polling reconciliation is mandatory |
| Cancel ordinary invoice | none | no cancel RPC | Unsupported; hold-invoice claim/fail RPCs are not ordinary cancellation |
| Send BOLT11 | `Pay` overloads | `Bolt11Send` | Mapped; fee/timeout semantics need tests and gateway idempotency |
| Amountless BOLT11 send | `PayInvoiceParams` | optional amount in `Bolt11SendRequest` | Mapped, validate amount requirement |
| Outgoing lookup | `GetPayment` | `GetPaymentDetails` / `ListPayments` | Partial: unknown-outcome recovery and retention must be proven |
| Payment timeout | `PayResult.Unknown` | send may outlive transport response | Semantic target exists; never convert to failed or redispatch automatically |
| Fee constraint | pay parameters | `Bolt11SendRequest` route parameters | Partial: exact max-fee equivalence requires mapping tests |
| Abandon payment | none | no RPC | Unsupported |
| Keysend | no required interface method | `SpontaneousSend` | LDK-supported extension; defer/capability-gate |
| List peers | no required list method | `ListPeers` | Gateway/plugin extension only |
| Connect peer | `ConnectTo` | `ConnectPeer` | Mapped; gateway SSRF/address policy required |
| Disconnect peer | none | `DisconnectPeer` | Gateway/plugin extension only |
| List channels | `ListChannels` | `ListChannels` | Mapped; normalize channel enums and capacity fields |
| Open channel | `OpenChannel` | `OpenChannel` | Mapped mutation; idempotency and limits required |
| Cooperative close | no required method | `CloseChannel` | Gateway/plugin extension only |
| Force close | no required method | `ForceCloseChannel` | Explicitly deferred pending separate safety approval |
| Channel configuration | none | `UpdateChannelConfig` | Gateway/plugin extension; capability-gate |
| Splicing | none | `SpliceIn`, `SpliceOut` | Present upstream but explicitly deferred |
| Liquidity snapshot | unsettled BTCPay proposal | balances/channels can supply components | Partial; no stable backend-neutral BTCPay contract |
| LSPS1 | none | no verified RPC/config | Unsupported |
| LSPS2 | none | JIT receive methods/config; service marked experimental | Experimental and deferred from core compatibility |
| API/capability version | none | build version is logged; no capability/version RPC | Blocker: maintain explicit tested-commit adapters |
| Idempotency key | none | no caller idempotency field | Gateway storage must provide it before mutations |

## Exact LDK RPC inventory

All methods belong to `LightningNode`. Only `SubscribeEvents` is streaming; all
others are unary.

| RPC | Request | Response |
| --- | --- | --- |
| `GetNodeInfo` | `GetNodeInfoRequest` | `GetNodeInfoResponse` |
| `GetBalances` | `GetBalancesRequest` | `GetBalancesResponse` |
| `OnchainReceive` | `OnchainReceiveRequest` | `OnchainReceiveResponse` |
| `OnchainSend` | `OnchainSendRequest` | `OnchainSendResponse` |
| `Bolt11Receive` | `Bolt11ReceiveRequest` | `Bolt11ReceiveResponse` |
| `Bolt11ReceiveForHash` | `Bolt11ReceiveForHashRequest` | `Bolt11ReceiveForHashResponse` |
| `Bolt11ClaimForHash` | `Bolt11ClaimForHashRequest` | `Bolt11ClaimForHashResponse` |
| `Bolt11FailForHash` | `Bolt11FailForHashRequest` | `Bolt11FailForHashResponse` |
| `Bolt11ReceiveViaJitChannel` | `Bolt11ReceiveViaJitChannelRequest` | `Bolt11ReceiveViaJitChannelResponse` |
| `Bolt11ReceiveVariableAmountViaJitChannel` | `Bolt11ReceiveVariableAmountViaJitChannelRequest` | `Bolt11ReceiveVariableAmountViaJitChannelResponse` |
| `Bolt11Send` | `Bolt11SendRequest` | `Bolt11SendResponse` |
| `Bolt12Receive` | `Bolt12ReceiveRequest` | `Bolt12ReceiveResponse` |
| `Bolt12Send` | `Bolt12SendRequest` | `Bolt12SendResponse` |
| `SpontaneousSend` | `SpontaneousSendRequest` | `SpontaneousSendResponse` |
| `OpenChannel` | `OpenChannelRequest` | `OpenChannelResponse` |
| `SpliceIn` | `SpliceInRequest` | `SpliceInResponse` |
| `SpliceOut` | `SpliceOutRequest` | `SpliceOutResponse` |
| `UpdateChannelConfig` | `UpdateChannelConfigRequest` | `UpdateChannelConfigResponse` |
| `CloseChannel` | `CloseChannelRequest` | `CloseChannelResponse` |
| `ForceCloseChannel` | `ForceCloseChannelRequest` | `ForceCloseChannelResponse` |
| `ListChannels` | `ListChannelsRequest` | `ListChannelsResponse` |
| `GetPaymentDetails` | `GetPaymentDetailsRequest` | `GetPaymentDetailsResponse` |
| `ListPayments` | `ListPaymentsRequest` | `ListPaymentsResponse` |
| `ListForwardedPayments` | `ListForwardedPaymentsRequest` | `ListForwardedPaymentsResponse` |
| `ConnectPeer` | `ConnectPeerRequest` | `ConnectPeerResponse` |
| `DisconnectPeer` | `DisconnectPeerRequest` | `DisconnectPeerResponse` |
| `ListPeers` | `ListPeersRequest` | `ListPeersResponse` |
| `SignMessage` | `SignMessageRequest` | `SignMessageResponse` |
| `VerifySignature` | `VerifySignatureRequest` | `VerifySignatureResponse` |
| `ExportPathfindingScores` | `ExportPathfindingScoresRequest` | `ExportPathfindingScoresResponse` |
| `UnifiedSend` | `UnifiedSendRequest` | `UnifiedSendResponse` |
| `DecodeInvoice` | `DecodeInvoiceRequest` | `DecodeInvoiceResponse` |
| `DecodeOffer` | `DecodeOfferRequest` | `DecodeOfferResponse` |
| `GraphListChannels` | `GraphListChannelsRequest` | `GraphListChannelsResponse` |
| `GraphGetChannel` | `GraphGetChannelRequest` | `GraphGetChannelResponse` |
| `GraphListNodes` | `GraphListNodesRequest` | `GraphListNodesResponse` |
| `GraphGetNode` | `GraphGetNodeRequest` | `GraphGetNodeResponse` |
| `SubscribeEvents` | `SubscribeEventsRequest` | stream `events.EventEnvelope` |

## Compatibility blockers before feature implementation

1. Establish a tested mapping and retention guarantee for inbound/outbound
   payment lookup by stable identifier.
2. Decide a supported LDK Server commit range and descriptor-change policy.
3. Add gateway caller authentication/authorization; LDK's single shared HMAC key
   cannot express BTCPay store permissions.
4. Prove listener disconnect/restart recovery with polling.
5. Resolve BTCPay maintainer direction for channel, liquidity, and wallet-plugin
   extension points.
