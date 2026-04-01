use crate::auth::AuthConfig;
use crate::errors::KawooshError;
use crate::http::HttpClient;
use crate::keychain::SecretStore;

#[derive(Debug, serde::Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
}

/// Obtain an OAuth2 access token. Tries in order:
/// 1. Cached access token from keychain
/// 2. Refresh token exchange
/// 3. Client credentials grant
pub async fn obtain_token(
    config: &AuthConfig,
    store: &dyn SecretStore,
    client: &HttpClient,
) -> Result<String, KawooshError> {
    let (token_url, client_id, scopes, grant_type, client_secret_ref, token_ref, refresh_token_ref) =
        match config {
            AuthConfig::OAuth2 {
                token_url,
                client_id,
                scopes,
                grant_type,
                client_secret_ref,
                token_ref,
                refresh_token_ref,
            } => (
                token_url,
                client_id,
                scopes,
                grant_type,
                client_secret_ref,
                token_ref,
                refresh_token_ref,
            ),
            _ => {
                return Err(KawooshError::InvalidRequest(
                    "obtain_token called with non-OAuth2 config".to_string(),
                ))
            }
        };

    // 1. Check for cached access token
    if let Some(token) = store.get(token_ref)? {
        if !token.is_empty() {
            return Ok(token);
        }
    }

    // 2. Try refresh token
    if let Some(refresh_token) = store.get(refresh_token_ref)? {
        if !refresh_token.is_empty() {
            let result = exchange_token(
                client,
                token_url,
                &[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", &refresh_token),
                    ("client_id", client_id),
                ],
            )
            .await;

            if let Ok(token_resp) = result {
                store.set(token_ref, &token_resp.access_token)?;
                if let Some(new_refresh) = &token_resp.refresh_token {
                    store.set(refresh_token_ref, new_refresh)?;
                }
                return Ok(token_resp.access_token);
            }
        }
    }

    // 3. Full grant
    let client_secret = store.get(client_secret_ref)?.ok_or_else(|| {
        KawooshError::SecretNotFound(client_secret_ref.clone())
    })?;

    let scope_str = scopes.join(" ");
    let mut params: Vec<(&str, &str)> = vec![
        ("grant_type", grant_type),
        ("client_id", client_id),
        ("client_secret", &client_secret),
    ];
    if !scope_str.is_empty() {
        params.push(("scope", &scope_str));
    }

    let token_resp = exchange_token(client, token_url, &params).await?;

    store.set(token_ref, &token_resp.access_token)?;
    if let Some(refresh) = &token_resp.refresh_token {
        store.set(refresh_token_ref, refresh)?;
    }

    Ok(token_resp.access_token)
}

async fn exchange_token(
    client: &HttpClient,
    token_url: &str,
    params: &[(&str, &str)],
) -> Result<TokenResponse, KawooshError> {
    let response = client
        .raw_client()
        .post(token_url)
        .form(params)
        .send()
        .await
        .map_err(|e| {
            KawooshError::HttpError(format!(
                "OAuth2 token request failed: {}",
                e
            ))
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response
            .text()
            .await
            .unwrap_or_else(|_| "unknown".to_string());
        return Err(KawooshError::HttpError(format!(
            "OAuth2 token request returned {}: {}",
            status, body
        )));
    }

    let token_resp: TokenResponse =
        response.json().await.map_err(|e| {
            KawooshError::HttpError(format!(
                "Failed to parse token response: {}",
                e
            ))
        })?;

    Ok(token_resp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::AuthConfig;
    use crate::keychain::InMemorySecretStore;
    use serde_json::json;
    use std::collections::HashMap;
    use wiremock::matchers::{body_string_contains, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn oauth2_config(token_url: &str) -> AuthConfig {
        AuthConfig::OAuth2 {
            token_url: token_url.to_string(),
            client_id: "my-client".to_string(),
            scopes: vec!["read".to_string(), "write".to_string()],
            grant_type: "client_credentials".to_string(),
            client_secret_ref: "kawoosh:test:secret".to_string(),
            token_ref: "kawoosh:test:token".to_string(),
            refresh_token_ref: "kawoosh:test:refresh".to_string(),
        }
    }

    #[tokio::test]
    async fn test_client_credentials_grant() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/token"))
            .and(body_string_contains("grant_type=client_credentials"))
            .and(body_string_contains("client_id=my-client"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({
                    "access_token": "new-access-token",
                    "token_type": "bearer",
                    "expires_in": 3600,
                    "refresh_token": "new-refresh-token"
                })),
            )
            .mount(&server)
            .await;

        let config = oauth2_config(&format!("{}/token", server.uri()));
        let store = InMemorySecretStore::new(HashMap::from([(
            "kawoosh:test:secret".to_string(),
            "my-secret".to_string(),
        )]));

        let client = HttpClient::new();
        let token = obtain_token(&config, &store, &client).await.unwrap();
        assert_eq!(token, "new-access-token");

        assert_eq!(
            store.get("kawoosh:test:token").unwrap(),
            Some("new-access-token".to_string())
        );
        assert_eq!(
            store.get("kawoosh:test:refresh").unwrap(),
            Some("new-refresh-token".to_string())
        );
    }

    #[tokio::test]
    async fn test_cached_token_returned() {
        let store = InMemorySecretStore::new(HashMap::from([
            ("kawoosh:test:token".to_string(), "cached-token".to_string()),
            ("kawoosh:test:secret".to_string(), "secret".to_string()),
        ]));

        let config = oauth2_config("http://should-not-be-called/token");
        let client = HttpClient::new();
        let token = obtain_token(&config, &store, &client).await.unwrap();
        assert_eq!(token, "cached-token");
    }

    #[tokio::test]
    async fn test_refresh_token_flow() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/token"))
            .and(body_string_contains("grant_type=refresh_token"))
            .and(body_string_contains("refresh_token=my-refresh"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({
                    "access_token": "refreshed-token",
                    "token_type": "bearer",
                    "expires_in": 3600,
                    "refresh_token": "new-refresh"
                })),
            )
            .mount(&server)
            .await;

        let config = oauth2_config(&format!("{}/token", server.uri()));
        let store = InMemorySecretStore::new(HashMap::from([
            ("kawoosh:test:refresh".to_string(), "my-refresh".to_string()),
            ("kawoosh:test:secret".to_string(), "secret".to_string()),
        ]));

        let client = HttpClient::new();
        let token = obtain_token(&config, &store, &client).await.unwrap();
        assert_eq!(token, "refreshed-token");

        assert_eq!(
            store.get("kawoosh:test:token").unwrap(),
            Some("refreshed-token".to_string())
        );
        assert_eq!(
            store.get("kawoosh:test:refresh").unwrap(),
            Some("new-refresh".to_string())
        );
    }

    #[tokio::test]
    async fn test_missing_client_secret_errors() {
        let store = InMemorySecretStore::new(HashMap::new());
        let config = oauth2_config("http://localhost/token");
        let client = HttpClient::new();
        let result = obtain_token(&config, &store, &client).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("kawoosh:test:secret"));
    }
}
