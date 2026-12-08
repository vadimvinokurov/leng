use serde::{Deserialize, Serialize};

pub const SYSTEM_PROMPT: &str = "You translate fragments of IT-related English text (chats with colleagues, commit messages, code comments) into Russian. Translate only the given fragment. Reply with the translation only.";

#[derive(Debug)]
pub enum LlmError {
    Http(String),
    Status(u16),
    BadResponse(String),
}

impl std::fmt::Display for LlmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Http(e) => write!(f, "LLM request failed: {e}"),
            Self::Status(code) => write!(f, "LLM returned status {code}"),
            Self::BadResponse(e) => write!(f, "LLM response malformed: {e}"),
        }
    }
}

#[derive(Clone)]
pub struct TranslateProvider {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
    model: String,
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: [ChatMessage<'a>; 2],
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'static str,
    content: &'a str,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: [ChatChoice; 1],
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatReply,
}

#[derive(Deserialize)]
struct ChatReply {
    content: String,
}

impl TranslateProvider {
    pub fn new(base_url: String, api_key: String, model: String) -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("reqwest client builds");
        Self {
            client,
            base_url,
            api_key,
            model,
        }
    }

    pub async fn translate(&self, text: &str) -> Result<String, LlmError> {
        let url = format!(
            "{}/v1/chat/completions",
            self.base_url.trim_end_matches('/')
        );
        let mut request = self.client.post(url).json(&ChatRequest {
            model: &self.model,
            messages: [
                ChatMessage {
                    role: "system",
                    content: SYSTEM_PROMPT,
                },
                ChatMessage {
                    role: "user",
                    content: text,
                },
            ],
        });
        if !self.api_key.is_empty() {
            request = request.bearer_auth(&self.api_key);
        }
        let response = request
            .send()
            .await
            .map_err(|e| LlmError::Http(e.to_string()))?;
        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|e| LlmError::Http(e.to_string()))?;
        if !status.is_success() {
            return Err(LlmError::Status(status.as_u16()));
        }
        let parsed: ChatResponse =
            serde_json::from_str(&body).map_err(|e| LlmError::BadResponse(e.to_string()))?;
        Ok(parsed.choices.into_iter().next().unwrap().message.content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_partial_json, header, method, path};
    use wiremock::{MockServer, ResponseTemplate};

    fn provider(base_url: &str, api_key: &str) -> TranslateProvider {
        TranslateProvider::new(base_url.into(), api_key.into(), "gpt-oss:20b".into())
    }

    fn ok_body() -> String {
        serde_json::json!({
            "choices": [
                { "message": { "role": "assistant", "content": "накладные расходы" } }
            ]
        })
        .to_string()
    }

    #[tokio::test]
    async fn successful_translation() {
        let server = MockServer::start().await;
        wiremock::Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(ok_body()))
            .mount(&server)
            .await;
        let text = provider(&server.uri(), "")
            .translate("overhead")
            .await
            .unwrap();
        assert_eq!(text, "накладные расходы");
    }

    #[tokio::test]
    async fn request_carries_only_fragment_and_prompt() {
        let no_auth_server = MockServer::start().await;
        wiremock::Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(ok_body()))
            .mount(&no_auth_server)
            .await;
        let _ = provider(&no_auth_server.uri(), "")
            .translate("backoff")
            .await
            .unwrap();
        let req = &no_auth_server.received_requests().await.unwrap()[0];
        let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
        assert_eq!(body["model"], "gpt-oss:20b");
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][0]["content"], SYSTEM_PROMPT);
        assert_eq!(body["messages"][1]["role"], "user");
        assert_eq!(body["messages"][1]["content"], "backoff");
        assert!(req.headers.get("authorization").is_none());

        let auth_server = MockServer::start().await;
        wiremock::Mock::given(method("POST"))
            .and(header("authorization", "Bearer sk-x"))
            .respond_with(ResponseTemplate::new(200).set_body_string(ok_body()))
            .expect(1)
            .mount(&auth_server)
            .await;
        let _ = provider(&auth_server.uri(), "sk-x")
            .translate("backoff")
            .await
            .unwrap();
        assert_eq!(auth_server.received_requests().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn http_error_maps_to_status_error() {
        let server = MockServer::start().await;
        wiremock::Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let err = provider(&server.uri(), "")
            .translate("any")
            .await
            .unwrap_err();
        assert!(matches!(err, LlmError::Status(500)));
    }

    #[tokio::test]
    async fn malformed_json_maps_to_bad_response() {
        let server = MockServer::start().await;
        wiremock::Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string("oops"))
            .mount(&server)
            .await;
        let err = provider(&server.uri(), "")
            .translate("any")
            .await
            .unwrap_err();
        assert!(matches!(err, LlmError::BadResponse(_)));
    }
}
