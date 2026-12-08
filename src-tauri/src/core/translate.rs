use super::llm::{LlmError, TranslateProvider};
use crate::core::diary::Diary;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Translation {
    pub source: String,
    pub text: String,
    pub from_diary: bool,
}

#[derive(Debug)]
pub enum TranslateError {
    Llm(LlmError),
    Empty,
}

impl std::fmt::Display for TranslateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Llm(e) => write!(f, "{e}"),
            Self::Empty => write!(f, "no selected text"),
        }
    }
}

pub async fn translate_fragment(
    text: &str,
    diary: &Diary,
    provider: &TranslateProvider,
) -> Result<Translation, TranslateError> {
    let source = text.trim().to_string();
    if let Some(entry) = diary.latest_for(&source).map_err(as_llm)? {
        return Ok(Translation {
            source,
            text: entry.translation,
            from_diary: true,
        });
    }
    let text = provider
        .translate(&source)
        .await
        .map_err(TranslateError::Llm)?;
    diary.insert(&source, &text, "llm").map_err(as_llm)?;
    Ok(Translation {
        source,
        text,
        from_diary: false,
    })
}

pub async fn retranslate_fragment(
    text: &str,
    diary: &Diary,
    provider: &TranslateProvider,
) -> Result<Translation, TranslateError> {
    let source = text.trim().to_string();
    if source.is_empty() {
        return Err(TranslateError::Empty);
    }
    let text = provider
        .translate(&source)
        .await
        .map_err(TranslateError::Llm)?;
    match diary.latest_for(&source).map_err(as_llm)? {
        Some(entry) => {
            diary.update_translation(entry.id, &text).map_err(as_llm)?;
        }
        None => {
            diary.insert(&source, &text, "llm").map_err(as_llm)?;
        }
    }
    Ok(Translation {
        source,
        text,
        from_diary: false,
    })
}

fn as_llm(e: rusqlite::Error) -> TranslateError {
    TranslateError::Llm(LlmError::Http(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::method;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn provider(uri: &str) -> TranslateProvider {
        TranslateProvider::new(uri.into(), String::new(), "gpt-oss:20b".into())
    }

    fn ok_body(text: &str) -> String {
        serde_json::json!({
            "choices": [{ "message": { "role": "assistant", "content": text } }]
        })
        .to_string()
    }

    #[tokio::test]
    async fn diary_hit_never_calls_llm() {
        let server = MockServer::start().await;
        let diary = Diary::open_in_memory().unwrap();
        diary.insert("overhead", "из дневника", "llm").unwrap();
        let t = translate_fragment("overhead", &diary, &provider(&server.uri()))
            .await
            .unwrap();
        assert_eq!(t.text, "из дневника");
        assert!(t.from_diary);
        assert!(server.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn diary_miss_calls_llm_and_records() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string(ok_body("задержка")))
            .mount(&server)
            .await;
        let diary = Diary::open_in_memory().unwrap();
        let t = translate_fragment("backoff", &diary, &provider(&server.uri()))
            .await
            .unwrap();
        assert_eq!(t.text, "задержка");
        assert!(!t.from_diary);
        assert_eq!(
            diary.latest_for("backoff").unwrap().unwrap().translation,
            "задержка"
        );
    }

    #[tokio::test]
    async fn diary_hit_returns_exact_stored_translation() {
        let diary = Diary::open_in_memory().unwrap();
        diary.insert("cache", "кэш записанный", "llm").unwrap();
        let t = translate_fragment("cache", &diary, &provider("http://localhost:1"))
            .await
            .unwrap();
        assert_eq!(t.text, "кэш записанный");
        assert!(t.from_diary);
    }

    #[tokio::test]
    async fn retranslate_calls_llm_even_when_diary_has_entry() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string(ok_body("свежий")))
            .mount(&server)
            .await;
        let diary = Diary::open_in_memory().unwrap();
        diary.insert("cache", "старый", "llm").unwrap();
        let t = retranslate_fragment("cache", &diary, &provider(&server.uri()))
            .await
            .unwrap();
        assert_eq!(t.text, "свежий");
        assert!(!t.from_diary);
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn retranslate_empty_text_is_noop() {
        let server = MockServer::start().await;
        let diary = Diary::open_in_memory().unwrap();
        let result = retranslate_fragment("   ", &diary, &provider(&server.uri())).await;
        assert!(result.is_err());
        assert!(server.received_requests().await.unwrap().is_empty());
        assert!(diary.latest_for("").unwrap().is_none());
    }

    #[tokio::test]
    async fn retranslate_updates_last_row_not_append() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string(ok_body("обновлённый")))
            .mount(&server)
            .await;
        let diary = Diary::open_in_memory().unwrap();
        let id = diary.insert("cache", "старый", "llm").unwrap();
        retranslate_fragment("cache", &diary, &provider(&server.uri()))
            .await
            .unwrap();
        let entry = diary.latest_for("cache").unwrap().unwrap();
        assert_eq!(entry.id, id);
        assert_eq!(entry.translation, "обновлённый");
    }
}
