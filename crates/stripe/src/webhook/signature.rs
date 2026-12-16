use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::StripeError;

type HmacSha256 = Hmac<Sha256>;

/// Default Stripe webhook timestamp replay tolerance (5 minutes).
pub const DEFAULT_TIMESTAMP_TOLERANCE_SECS: i64 = 300;

/// Verifies a Stripe `Stripe-Signature` header using HMAC-SHA256 and constant-time comparison.
///
/// Rejects signatures whose `t=` timestamp is outside `tolerance_secs` from the current UTC time.
/// Supports multiple `v1=` signatures in the header for zero-downtime secret rotation.
pub fn verify_webhook_signature(
    secret: &str,
    signature_header: &str,
    payload: &[u8],
    tolerance_secs: i64,
) -> Result<(), StripeError> {
    if secret.trim().is_empty() {
        return Err(StripeError::InvalidSignature(
            "webhook secret must not be empty".to_owned(),
        ));
    }

    let (timestamp, signatures) = parse_signature_header(signature_header)?;

    let now = Utc::now().timestamp();
    if (now - timestamp).abs() > tolerance_secs {
        return Err(StripeError::InvalidSignature(format!(
            "webhook timestamp {timestamp} outside allowed tolerance ({tolerance_secs}s)"
        )));
    }

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|err| StripeError::InvalidSignature(format!("invalid hmac key: {err}")))?;
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(payload);

    for sig_hex in signatures {
        let Ok(sig_bytes) = hex::decode(sig_hex) else {
            continue;
        };
        // Cloning initialized MAC state to run constant-time verify_slice against each v1 candidate.
        if mac.clone().verify_slice(&sig_bytes).is_ok() {
            return Ok(());
        }
    }

    Err(StripeError::InvalidSignature(
        "no matching v1 signature".to_owned(),
    ))
}

/// Computes a valid Stripe `Stripe-Signature` header (`t=<timestamp>,v1=<hex>`) for `payload`.
///
/// Intended for generating signed fixtures in tests and local examples.
pub fn sign_webhook_payload(
    secret: &str,
    timestamp: i64,
    payload: &[u8],
) -> Result<String, StripeError> {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|err| StripeError::InvalidSignature(format!("invalid hmac key: {err}")))?;
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(payload);
    let digest = hex::encode(mac.finalize().into_bytes());
    Ok(format!("t={timestamp},v1={digest}"))
}

fn parse_signature_header(header: &str) -> Result<(i64, Vec<&str>), StripeError> {
    let mut timestamp: Option<i64> = None;
    let mut v1_signatures: Vec<&str> = Vec::new();

    for part in header.split(',') {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        match key.trim() {
            "t" => {
                let parsed = value.trim().parse::<i64>().map_err(|_| {
                    StripeError::InvalidSignature(
                        "invalid timestamp in Stripe-Signature".to_owned(),
                    )
                })?;
                timestamp = Some(parsed);
            }
            "v1" => {
                let trimmed = value.trim();
                if !trimmed.is_empty() {
                    v1_signatures.push(trimmed);
                }
            }
            _ => {}
        }
    }

    let Some(ts) = timestamp else {
        return Err(StripeError::InvalidSignature(
            "missing timestamp 't' in Stripe-Signature".to_owned(),
        ));
    };
    if v1_signatures.is_empty() {
        return Err(StripeError::InvalidSignature(
            "missing 'v1' signature in Stripe-Signature".to_owned(),
        ));
    }

    Ok((ts, v1_signatures))
}
