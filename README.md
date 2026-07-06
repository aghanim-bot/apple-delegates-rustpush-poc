# Apple MobileMe Delegate PoC (rustpush)

A small Rust proof-of-concept that uses [`OpenBubbles/rustpush`](https://github.com/OpenBubbles/rustpush) to authenticate to an Apple account via GSA/IDMS and request only the `com.apple.mobileme` login delegate.

The default output is JSON with token values redacted. Pass `--show-secrets` only if you explicitly want the raw delegate tokens printed.

## Important notes

- Use only with Apple accounts/devices you own or are authorized to test.
- The PoC does **not** store your Apple password. It hashes the password in memory the same way rustpush's test client does.
- By default, this MobileMe-only PoC uses a fake iOS-shaped config and omits `X-Mme-Nas-Qualify` validation data. If Apple rejects that path for your account, set `RUSTPUSH_RELAY_CODE` to use a registration relay and send validation data.
- `relay-config.plist`, `anisette_cache/`, and any command output may contain sensitive account/device material and are gitignored.
- This repo vendors rustpush because the upstream project is not published to crates.io and currently references private/missing FairPlay cert assets. The vendored placeholder FairPlay files are enough to compile this PoC because it does not call rustpush activation code.

## Requirements

- Rust stable
- `protoc` on `PATH` (or set `PROTOC=/path/to/protoc`)
- Anisette v3 access; by default rustpush uses `https://ani.sidestore.io`.
- Optional: a rustpush-compatible registration relay code if you want to include NAS validation data.

## Run

MobileMe-only, no relay / no `X-Mme-Nas-Qualify`:

```bash
cargo run
```

Non-interactive-ish:

```bash
export APPLE_ID='you@example.com'
export APPLE_PASSWORD='app-or-account-password'
export APPLE_2FA_CODE='123456'
cargo run -- --show-secrets
```

With registration relay validation data:

```bash
export RUSTPUSH_RELAY_CODE='XXXX-XXXX-XXXX-XXXX'
cargo run -- --show-secrets
```

Optional env vars:

| Variable | Purpose |
| --- | --- |
| `RUSTPUSH_RELAY_HOST` | Registration relay base URL. Defaults to `https://registration-relay.beeper.com` when `RUSTPUSH_RELAY_CODE` is set. |
| `RUSTPUSH_RELAY_CODE` | Registration relay pairing/code token. If unset and no cached relay config exists, the PoC uses fake iOS metadata and omits NAS validation. |
| `RUSTPUSH_BEEPER_TOKEN` | Optional relay access token header. |
| `RUSTPUSH_RELAY_CONFIG` | Path to cached relay plist. Defaults to `relay-config.plist`. |
| `APPLE_ID` | Apple ID username. Prompted if unset. |
| `APPLE_PASSWORD` | Apple password. Prompted without echo if unset. |
| `APPLE_2FA_CODE` | 2FA code. Prompted if rustpush asks for one. |
| `APPLE_SERIAL` | Fake serial for no-relay mode. Defaults to `F2LZN0FAKE00`. |
| `APPLE_UDID` | UDID used in relay mode MobileMe delegate requests. Defaults to the sample value used in rustpush's test harness. |
| `APPLE_PROTOCOL_VERSION` | Overrides rustpush protocol version in relay mode. Defaults to `1660`. |

## Output shape

```json
[
  {
    "service": "com.apple.mobileme",
    "present": true,
    "details": {
      "token_names": ["mmeAuthToken", "cloudKitToken", "..."],
      "tokens": "<redacted; rerun with --show-secrets>",
      "config_keys": ["..."]
    }
  }
]
```

## Verification performed

This repo was checked with:

```bash
PROTOC=/opt/data/tools/protoc/bin/protoc cargo check
cargo fmt --check
```
