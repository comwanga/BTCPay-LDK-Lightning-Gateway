# BTCPay upstream reconnaissance

Date: 2026-07-16. Scope: read-only Phase 0 research for the proposed LDK gateway. This is an implementation input, not an API compatibility guarantee.

## Provenance and pinning status

The authoritative repositories and HEADs later verified in the same review are:

- BTCPay Server: `856967c34811e91adfdb6f78958f267f37be8ed4`
- Lightning abstraction: `98604231c4fdf032a435766a1c79c94e8ccb9487`
- Plugin template: `ebc4d8891aa5de03cb54edceda566fe5b3110d46`
- Docker generator: `92c7eab8b1f69a84c6396d740b53876781b3870e`

## Lightning contract and backend surface

The common integration point is `ILightningClient`, constructed from an implementation-specific connection string by `ILightningClientFactory` / `LightningClientFactory`. The canonical repository should be inspected at `src/BTCPayServer.Lightning.Common/ILightningClient.cs` and its related models/factory (repository tree: <https://github.com/lnbank/BTCPayServer.Lightning>). The package documentation demonstrates `factory.Create(connectionString)` and `CreateInvoice(...)`: <https://www.nuget.org/packages/BTCPayServer.Lightning.LNBank/>.

Connection string families documented by the current package surface include:

- `type=clightning;server=unix://...` and `type=clightning;server=tcp://...`
- `type=lnd-rest;server=https://...;macaroon=...` or `macaroonfilepath=...`, with certificate path/thumbprint and `allowinsecure` options
- `type=charge;...`, `type=eclair;...`, `type=lnbank;...`, and `type=lndhub;...`

Source: <https://www.nuget.org/packages/BTCPayServer.Lightning.LNBank/>. The Docker project's currently documented bundled choices are narrower: `BTCPAYGEN_LIGHTNING` accepts `clightning`, `lnd`, or `phoenixd`: <https://github.com/btcpayserver/btcpayserver-docker#environment-variables>. These are two different compatibility claims: library adapters are not necessarily first-class bundled Docker nodes.

For an LDK gateway, the least invasive target is a new `type=...` factory adapter implementing the complete `ILightningClient` behavior, rather than modifications in invoice UI/business logic. A later pinned-source pass verified its 20 task methods and one-method invoice listener; see the ecosystem map.

### Listeners and result semantics

The adapter must match both request/response calls and long-running invoice/payment listeners. Do not infer “success” from a non-exceptional RPC response. Pin and inspect these symbols in the Lightning repository before coding: `ILightningClient`, `ILightningInvoiceListener`, `ILightningPaymentListener`, `PayResponse`, `PayResult`, `LightningInvoice`, `LightningPayment`, and `LightningInvoiceStatus`/`LightningPaymentStatus` (names should be confirmed against the pinned tree).

A later pinned-source pass verified `PayResult.Unknown` and no cursor/replay contract on `ILightningInvoiceListener`. Fee/route fields and backend-specific reconnect behavior remain later contract-test work. Treat unknown/timeouts as non-terminal and make settlement processing idempotent.

## BTCPay plugin model and loading

Official plugin guidance says plugins are in-process C# extensions and therefore share BTCPay Server's trust boundary. A plugin derives from `BaseBTCPayServerPlugin` and registers services/hooks in `Execute(IServiceCollection)`. UI extension points, `IPluginHookAction`, and `IPluginHookFilter` are supported; available hooks are discoverable from `ApplyAction`/`ApplyFilter` calls in core: <https://docs.btcpayserver.org/Development/Plugins/>.

The template is the authoritative scaffold: <https://github.com/btcpayserver/btcpayserver-plugin-template>. Before implementation, pin it and inspect its project reference/package version, manifest, `Plugin` class, build targets, packaging output, and CI matrix. Plugins can be installed from **Server Settings > Plugins > Available Plugins** and require a restart (documented example: <https://docs.btcpayserver.org/VendorPay/>). Do not assume hot reload or process isolation.

**Unsupported/unstable area:** plugin ABI compatibility follows BTCPay versions and template/package references; it is not a stable out-of-process protocol. The LDK daemon should therefore remain out of process, while the BTCPay plugin/adapter stays thin. A plugin crash or malicious plugin can affect the whole server.

## Authorization

Reuse BTCPay authentication schemes and policies rather than inventing a parallel session model. UI endpoints use cookie authentication (`AuthenticationSchemes.Cookie`); Greenfield APIs support API keys and basic authentication, with basic intended primarily for API-key creation. Store routes should use store-scoped policies. Official details: <https://docs.btcpayserver.org/Development/Plugins-Permissions/>.

For custom permissions, policy names must start `btcpay.`; plugin store/server/user policies conventionally start `btcpay.plugin.store`, `btcpay.plugin.server`, or `btcpay.plugin.user`. A `PolicyDefinition` creates scoped and unscoped ASP.NET authorization policies. `BuiltInPermissionScopeProvider` derives store scope from route values such as `appId`, `invoiceId`, `payReqId`, and `storeId`; extension is via `IPermissionScopeProvider` and `IPermissionHandler`: <https://docs.btcpayserver.org/Development/Plugins-Permissions/>.

Recommended boundary: store connection/settings and store-specific node operations require the corresponding store policy; daemon-wide credentials, diagnostics, and destructive lifecycle operations require server-admin scope. Never render macaroon/API-token/LDK seed material back to browsers or logs.

## Docker integration

The official deployment is generated rather than maintained by editing `Generated/docker-compose.generated.yml`; generated files are overwritten. Customizations belong in compose fragments, conventionally `*.custom.yml`, selected through `BTCPAYGEN_ADDITIONAL_FRAGMENTS`: <https://github.com/btcpayserver/btcpayserver-docker#how-can-i-customize-the-generated-docker-compose-file>.

The documented architecture includes BTCPay Server, NBXplorer, PostgreSQL, Bitcoin Core, and optionally CLN/LND/Phoenixd. Public defaults are HTTP 80, HTTPS 443, and Lightning peer port 9735 (9736 for Litecoin): <https://github.com/btcpayserver/btcpayserver-docker#introduction>. An LDK fragment should define explicit persistent volumes, internal RPC networking, health checks, restart ordering, and peer-port exposure. Do not expose the privileged adapter RPC publicly; place it on the compose network and authenticate it even there.

**Unverified gap:** exact fragment naming conventions, generator dependency declarations, image-variable wiring, health-check idioms, and current image tags must be copied from the commit-pinned Docker tree, not from memory. `BTCPAYGEN_LIGHTNING` adding a fourth bundled implementation likely requires generator code/definitions, whereas an optional plugin fragment may fit `BTCPAYGEN_ADDITIONAL_FRAGMENTS`; maintainers should select the supported route.

## Maintainer questions / gates

1. Should an LDK integration live upstream in `BTCPayServer.Lightning`, in a separately shipped BTCPay plugin, or both? Who owns factory type-name uniqueness and compatibility testing?
2. Which exact `ILightningClient` methods and listener semantics are mandatory for invoice checkout, refunds, pull payments, and node UI in the targeted BTCPay release?
3. Is a remote HTTP/gRPC transport acceptable, and what authentication/secret-storage mechanism is expected for a locally bundled daemon?
4. Must the backend support arbitrary BOLT11 payment, keysend, hold invoices, LNURL-related flows, offers/BOLT12, channel management, and wallet operations, or may unsupported capabilities be reported explicitly?
5. How should “unknown after timeout/restart” map into `PayResult`, and who reconciles a payment by hash after reconnect?
6. Is Docker inclusion desired as `BTCPAYGEN_LIGHTNING=ldk`, or initially as an opt-in custom/additional fragment? What architectures and release-signing/SBOM requirements apply?
7. What is the minimum supported BTCPay Server version and its exact commit/package matrix?

## Required pre-implementation verification

Clone/pin all four repositories; archive the hashes; compile the adapter against that exact solution; add contract tests for every enum/result mapping and listener reconnect case; exercise plugin loading/authorization against the pinned BTCPay build; generate Docker compose through the official generator; and validate mainnet/testnet/regtest connection-string parsing without logging secrets.
