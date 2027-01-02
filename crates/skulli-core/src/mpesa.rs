use crate::clock::eat_now;
use crate::error::{CoreError, CoreResult};
use crate::settings::get_setting;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chrono::{DateTime, FixedOffset};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MpesaConfig {
    pub enabled: bool,
    pub env: String, // "sandbox" | "production"
    pub shortcode: String,
    pub account_ref_prefix: String,
    pub callback_url: String,
    pub has_credentials: bool,
    pub base_url: String,
}

#[derive(Debug, Clone)]
pub struct MpesaSecrets {
    pub consumer_key: String,
    pub consumer_secret: String,
    pub passkey: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StkPushRequest {
    pub phone: String,
    pub amount_kes: i64,
    pub account_ref: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StkPushResponse {
    pub merchant_request_id: String,
    pub checkout_request_id: String,
    pub response_code: String,
    pub response_description: String,
    pub customer_message: String,
    pub phone_normalized: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StkQueryResponse {
    pub response_code: String,
    pub response_description: String,
    pub result_code: String,
    pub result_desc: String,
    pub checkout_request_id: String,
}

/// Normalize Kenyan mobile numbers to 12-digit MSISDN (`2547xxxxxxxx` or `2541xxxxxxxx`).
pub fn normalize_kenyan_phone(raw: &str) -> CoreResult<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();

    if cleaned.len() == 12 && (cleaned.starts_with("2547") || cleaned.starts_with("2541")) {
        return Ok(cleaned);
    }
    if cleaned.len() == 10 && (cleaned.starts_with("07") || cleaned.starts_with("01")) {
        return Ok(format!("254{}", &cleaned[1..]));
    }
    if cleaned.len() == 9 && (cleaned.starts_with('7') || cleaned.starts_with('1')) {
        return Ok(format!("254{cleaned}"));
    }

    Err(CoreError::Validation(
        "Invalid Kenyan phone number. Use 07XXXXXXXX, 01XXXXXXXX, or +2547XXXXXXXX.".into(),
    ))
}

/// Format a datetime as Daraja timestamp `YYYYMMDDHHMMSS` in East Africa Time.
pub fn daraja_timestamp_eat(dt: DateTime<FixedOffset>) -> String {
    dt.format("%Y%m%d%H%M%S").to_string()
}

pub fn daraja_timestamp_now_eat() -> String {
    daraja_timestamp_eat(eat_now())
}

/// Compute Daraja STK password: `Base64(shortcode + passkey + timestamp)`.
pub fn daraja_password(shortcode: &str, passkey: &str, timestamp: &str) -> String {
    BASE64.encode(format!("{shortcode}{passkey}{timestamp}").as_bytes())
}

pub fn get_mpesa_config(conn: &Connection, has_credentials: bool) -> CoreResult<MpesaConfig> {
    let enabled = get_setting(conn, "mpesa_enabled")?
        .map(|v| v == "true" || v == "Yes" || v == "1")
        .unwrap_or(false);
    let env = get_setting(conn, "mpesa_env")?
        .map(|v| if v.eq_ignore_ascii_case("production") { "production" } else { "sandbox" }.to_string())
        .unwrap_or_else(|| "sandbox".to_string());
    let shortcode = get_setting(conn, "mpesa_shortcode")?.unwrap_or_default();
    let account_ref_prefix = get_setting(conn, "mpesa_account_ref_prefix")?
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "SKULLI".to_string());
    let callback_url = get_setting(conn, "mpesa_callback_url")?.unwrap_or_default();
    let base_url = if env == "production" {
        "https://api.safaricom.co.ke"
    } else {
        "https://sandbox.safaricom.co.ke"
    }
    .to_string();

    Ok(MpesaConfig {
        enabled,
        env,
        shortcode,
        account_ref_prefix,
        callback_url,
        has_credentials,
        base_url,
    })
}

fn fetch_oauth_token(client: &reqwest::blocking::Client, config: &MpesaConfig, secrets: &MpesaSecrets) -> CoreResult<String> {
    let url = format!("{}/oauth/v1/generate?grant_type=client_credentials", config.base_url);
    let resp = client
        .get(&url)
        .basic_auth(&secrets.consumer_key, Some(&secrets.consumer_secret))
        .send()
        .map_err(|e| CoreError::Validation(format!("Could not reach Safaricom Daraja OAuth (check internet connection): {e}")))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(CoreError::Validation(format!(
            "Daraja OAuth failed ({status}): {text}"
        )));
    }
    let body: Value = resp
        .json()
        .map_err(|e| CoreError::Validation(format!("Invalid Daraja OAuth JSON: {e}")))?;
    body.get("access_token")
        .and_then(Value::as_str)
        .map(|s| s.to_string())
        .ok_or_else(|| CoreError::Validation("Daraja OAuth response missing access_token".into()))
}

fn validate_ready(config: &MpesaConfig, secrets: &MpesaSecrets) -> CoreResult<()> {
    if !config.enabled {
        return Err(CoreError::Validation(
            "M-Pesa Daraja is disabled. Enable it in Settings → Kenya & M-Pesa Daraja.".into(),
        ));
    }
    if config.shortcode.trim().is_empty() {
        return Err(CoreError::Validation(
            "M-Pesa PayBill/Till shortcode is not configured in Settings.".into(),
        ));
    }
    if secrets.consumer_key.trim().is_empty()
        || secrets.consumer_secret.trim().is_empty()
        || secrets.passkey.trim().is_empty()
    {
        return Err(CoreError::Validation(
            "M-Pesa API credentials (Consumer Key, Consumer Secret, Passkey) are missing. Save them in Settings.".into(),
        ));
    }
    Ok(())
}

pub fn initiate_stk_push(
    config: &MpesaConfig,
    secrets: &MpesaSecrets,
    req: StkPushRequest,
) -> CoreResult<StkPushResponse> {
    validate_ready(config, secrets)?;
    if req.amount_kes <= 0 {
        return Err(CoreError::Validation(
            "M-Pesa STK Push amount must be at least KES 1".into(),
        ));
    }
    let phone = normalize_kenyan_phone(&req.phone)?;
    let callback_url = if config.callback_url.trim().is_empty() {
        "https://example.invalid/mpesa/callback".to_string()
    } else {
        config.callback_url.trim().to_string()
    };

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| CoreError::Validation(format!("HTTP client error: {e}")))?;

    let token = fetch_oauth_token(&client, config, secrets)?;
    let timestamp = daraja_timestamp_now_eat();
    let password = daraja_password(config.shortcode.trim(), secrets.passkey.trim(), &timestamp);

    let payload = json!({
        "BusinessShortCode": config.shortcode.trim(),
        "Password": password,
        "Timestamp": timestamp,
        "TransactionType": "CustomerPayBillOnline",
        "Amount": req.amount_kes,
        "PartyA": phone,
        "PartyB": config.shortcode.trim(),
        "PhoneNumber": phone,
        "CallBackURL": callback_url,
        "AccountReference": req.account_ref.chars().take(12).collect::<String>(),
        "TransactionDesc": req.description.chars().take(13).collect::<String>(),
    });

    let url = format!("{}/mpesa/stkpush/v1/processrequest", config.base_url);
    let resp = client
        .post(&url)
        .bearer_auth(&token)
        .json(&payload)
        .send()
        .map_err(|e| CoreError::Validation(format!("M-Pesa STK Push request failed: {e}")))?;

    let body: Value = resp
        .json()
        .map_err(|e| CoreError::Validation(format!("Invalid STK Push response JSON: {e}")))?;

    let response_code = body
        .get("ResponseCode")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if response_code != "0" {
        let msg = body
            .get("errorMessage")
            .or_else(|| body.get("ResponseDescription"))
            .and_then(Value::as_str)
            .unwrap_or("STK Push rejected by Safaricom");
        return Err(CoreError::Validation(format!("M-Pesa error: {msg}")));
    }

    Ok(StkPushResponse {
        merchant_request_id: body.get("MerchantRequestID").and_then(Value::as_str).unwrap_or("").to_string(),
        checkout_request_id: body.get("CheckoutRequestID").and_then(Value::as_str).unwrap_or("").to_string(),
        response_code,
        response_description: body.get("ResponseDescription").and_then(Value::as_str).unwrap_or("").to_string(),
        customer_message: body.get("CustomerMessage").and_then(Value::as_str).unwrap_or("").to_string(),
        phone_normalized: phone,
    })
}

pub fn query_stk_push(
    config: &MpesaConfig,
    secrets: &MpesaSecrets,
    checkout_request_id: &str,
) -> CoreResult<StkQueryResponse> {
    validate_ready(config, secrets)?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| CoreError::Validation(format!("HTTP client error: {e}")))?;

    let token = fetch_oauth_token(&client, config, secrets)?;
    let timestamp = daraja_timestamp_now_eat();
    let password = daraja_password(config.shortcode.trim(), secrets.passkey.trim(), &timestamp);

    let payload = json!({
        "BusinessShortCode": config.shortcode.trim(),
        "Password": password,
        "Timestamp": timestamp,
        "CheckoutRequestID": checkout_request_id,
    });

    let url = format!("{}/mpesa/stkpushquery/v1/query", config.base_url);
    let resp = client
        .post(&url)
        .bearer_auth(&token)
        .json(&payload)
        .send()
        .map_err(|e| CoreError::Validation(format!("M-Pesa STK Query failed: {e}")))?;

    let body: Value = resp
        .json()
        .map_err(|e| CoreError::Validation(format!("Invalid STK Query response JSON: {e}")))?;

    Ok(StkQueryResponse {
        response_code: body.get("ResponseCode").and_then(Value::as_str).unwrap_or("").to_string(),
        response_description: body.get("ResponseDescription").and_then(Value::as_str).unwrap_or("").to_string(),
        result_code: body.get("ResultCode").and_then(|v| {
            v.as_str().map(|s| s.to_string()).or_else(|| v.as_i64().map(|n| n.to_string()))
        }).unwrap_or_default(),
        result_desc: body.get("ResultDesc").and_then(Value::as_str).unwrap_or("").to_string(),
        checkout_request_id: checkout_request_id.to_string(),
    })
}
