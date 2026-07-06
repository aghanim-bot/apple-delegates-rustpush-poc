use anyhow::{anyhow, Context, Result};
use rustpush::{
    default_provider, login_apple_delegates, APSState, AppleAccount, LoginDelegate, OSConfig,
    RelayConfig,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    env,
    io::{self, Write},
    path::PathBuf,
    str::FromStr,
};
use uuid::Uuid;

#[derive(Serialize)]
struct DelegateSummary {
    service: &'static str,
    present: bool,
    details: serde_json::Value,
}

fn read_line_prompt(prompt: &str) -> Result<String> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().to_string())
}

fn env_or_prompt(name: &str, prompt: &str) -> Result<String> {
    match env::var(name) {
        Ok(v) if !v.trim().is_empty() => Ok(v),
        _ => read_line_prompt(prompt),
    }
}

async fn load_or_create_relay_config(path: &PathBuf) -> Result<RelayConfig> {
    if path.exists() {
        return plist::from_file(path).with_context(|| format!("reading {}", path.display()));
    }

    let host = env::var("RUSTPUSH_RELAY_HOST")
        .unwrap_or_else(|_| "https://registration-relay.beeper.com".to_string());
    let code = env_or_prompt("RUSTPUSH_RELAY_CODE", "Registration relay code: ")?;
    let token = env::var("RUSTPUSH_BEEPER_TOKEN")
        .ok()
        .filter(|v| !v.trim().is_empty());

    let version = RelayConfig::get_versions(&host, &code, &token)
        .await
        .context("fetching relay version/device info")?;

    let config = RelayConfig {
        version,
        icloud_ua: env::var("APPLE_ICLOUD_UA").unwrap_or_else(|_| {
            "com.apple.iCloudHelper/282 CFNetwork/1408.0.4 Darwin/22.5.0".to_string()
        }),
        aoskit_version: env::var("APPLE_AOSKIT_VERSION")
            .unwrap_or_else(|_| "com.apple.AOSKit/282 (com.apple.accountsd/113)".to_string()),
        dev_uuid: Uuid::new_v4().to_string(),
        protocol_version: env::var("APPLE_PROTOCOL_VERSION")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1660),
        host,
        code,
        beeper_token: token,
        // Rustpush's MobileMe delegate path requires a UDID.
        udid: Some(env::var("APPLE_UDID").unwrap_or_else(|_| {
            "55A1CFBF5BB56AD1159BD2CB7D6FF546E48EAAE4BF16188A07B1FB9C83138CA2".to_string()
        })),
    };

    plist::to_file_xml(path, &config).with_context(|| format!("writing {}", path.display()))?;
    Ok(config)
}

fn password_hash(password: &str) -> Vec<u8> {
    Sha256::digest(password.trim().as_bytes()).to_vec()
}

#[tokio::main(worker_threads = 1)]
async fn main() -> Result<()> {
    pretty_env_logger::try_init().ok();

    let args: Vec<String> = env::args().collect();
    let show_secrets = args.iter().any(|a| a == "--show-secrets");
    let config_path = env::var("RUSTPUSH_RELAY_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("relay-config.plist"));

    let config = load_or_create_relay_config(&config_path).await?;
    let aps_state = APSState::default();
    let client_info = config.get_gsa_config(&aps_state, false);
    let anisette = default_provider(client_info.clone(), PathBuf::from_str("anisette_cache")?);

    let apple_id = env_or_prompt("APPLE_ID", "Apple ID: ")?;
    let password = match env::var("APPLE_PASSWORD") {
        Ok(v) if !v.is_empty() => v,
        _ => rpassword::prompt_password("Password: ")?,
    };
    let hash = password_hash(&password);

    let account = AppleAccount::login_with_anisette(
        || (apple_id.clone(), hash.clone()),
        || env::var("APPLE_2FA_CODE").unwrap_or_else(|_| read_line_prompt("2FA code: ").unwrap()),
        client_info,
        anisette,
    )
    .await
    .context("Apple login failed")?;

    if account.get_pet().is_none() {
        return Err(anyhow!("login completed but no PET token was returned"));
    }

    let delegates = login_apple_delegates(
        &account,
        None,
        &config,
        &[LoginDelegate::IDS, LoginDelegate::MobileMe],
    )
    .await
    .context("delegate login failed")?;

    let mut out = Vec::new();
    out.push(DelegateSummary {
        service: "com.apple.private.ids",
        present: delegates.ids.is_some(),
        details: match delegates.ids {
            Some(ids) if show_secrets => serde_json::json!({
                "profile_id": ids.profile_id,
                "auth_token": ids.auth_token,
            }),
            Some(ids) => serde_json::json!({
                "profile_id": ids.profile_id,
                "auth_token": "<redacted; rerun with --show-secrets>",
            }),
            None => serde_json::json!({}),
        },
    });

    out.push(DelegateSummary {
        service: "com.apple.mobileme",
        present: delegates.mobileme.is_some(),
        details: match delegates.mobileme {
            Some(mme) => {
                let token_names: Vec<_> = mme.tokens.keys().cloned().collect();
                if show_secrets {
                    serde_json::json!({
                        "token_names": token_names,
                        "tokens": mme.tokens,
                        "config_keys": mme.config.keys().cloned().collect::<Vec<_>>(),
                    })
                } else {
                    serde_json::json!({
                        "token_names": token_names,
                        "tokens": "<redacted; rerun with --show-secrets>",
                        "config_keys": mme.config.keys().cloned().collect::<Vec<_>>(),
                    })
                }
            }
            None => serde_json::json!({}),
        },
    });

    println!("{}", serde_json::to_string_pretty(&out)?);
    Ok(())
}
