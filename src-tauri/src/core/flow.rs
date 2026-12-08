use super::diary::Diary;
use super::llm::TranslateProvider;
use super::translate::{TranslateError, Translation, translate_fragment};

/// Platform-independent access to the selected text: implemented in platform/.
pub trait SelectionSource {
    fn capture(&self) -> Option<String>;
}

#[derive(Debug)]
pub enum FlowOutcome {
    Ignored,
    Translated(Translation),
    Failed(TranslateError, String),
}

/// Daily reading flow: capture → diary-first → LLM. An empty or whitespace-only
/// selection is a silent exit: the HUD is not shown, the LLM is not called.
pub async fn run_translation_flow(
    selection_source: &dyn SelectionSource,
    text_override: Option<&str>,
    diary: &Diary,
    provider: &TranslateProvider,
) -> FlowOutcome {
    let captured = match text_override {
        Some(text) => Some(text.to_string()),
        None => selection_source.capture(),
    };
    let Some(text) = captured else {
        return FlowOutcome::Ignored;
    };
    if text.trim().is_empty() {
        return FlowOutcome::Ignored;
    }
    match translate_fragment(&text, diary, provider).await {
        Ok(translation) => FlowOutcome::Translated(translation),
        Err(e) => FlowOutcome::Failed(e, text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::llm::LlmError;
    use wiremock::matchers::method;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    struct Fixed(Option<String>);

    impl SelectionSource for Fixed {
        fn capture(&self) -> Option<String> {
            self.0.clone()
        }
    }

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
    async fn no_selection_is_ignored() {
        let server = MockServer::start().await;
        let diary = Diary::open_in_memory().unwrap();
        let outcome =
            run_translation_flow(&Fixed(None), None, &diary, &provider(&server.uri())).await;
        assert!(matches!(outcome, FlowOutcome::Ignored));
        assert!(server.received_requests().await.unwrap().is_empty());
        assert!(diary.latest_for("anything").unwrap().is_none());
    }

    #[tokio::test]
    async fn blank_selection_is_ignored() {
        let server = MockServer::start().await;
        let diary = Diary::open_in_memory().unwrap();
        let outcome = run_translation_flow(
            &Fixed(Some("   \n".into())),
            None,
            &diary,
            &provider(&server.uri()),
        )
        .await;
        assert!(matches!(outcome, FlowOutcome::Ignored));
        assert!(server.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn selection_translated_and_recorded() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string(ok_body("накладные расходы")))
            .mount(&server)
            .await;
        let diary = Diary::open_in_memory().unwrap();
        let outcome = run_translation_flow(
            &Fixed(Some("  overhead \n".into())),
            None,
            &diary,
            &provider(&server.uri()),
        )
        .await;
        match outcome {
            FlowOutcome::Translated(t) => {
                assert_eq!(t.source, "overhead");
                assert_eq!(t.text, "накладные расходы");
                assert!(!t.from_diary);
            }
            _ => panic!("expected Translated"),
        }
        assert_eq!(
            diary.latest_for("overhead").unwrap().unwrap().translation,
            "накладные расходы"
        );
    }

    #[tokio::test]
    async fn text_override_skips_capture() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string(ok_body("снова")))
            .mount(&server)
            .await;
        let diary = Diary::open_in_memory().unwrap();
        // SelectionSource would return None — the override must bypass it
        let outcome = run_translation_flow(
            &Fixed(None),
            Some("cache"),
            &diary,
            &provider(&server.uri()),
        )
        .await;
        matches!(outcome, FlowOutcome::Translated(_));
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn llm_failure_propagates() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let diary = Diary::open_in_memory().unwrap();
        let outcome = run_translation_flow(
            &Fixed(Some("overhead".into())),
            None,
            &diary,
            &provider(&server.uri()),
        )
        .await;
        match outcome {
            FlowOutcome::Failed(TranslateError::Llm(LlmError::Status(500)), captured) => {
                assert_eq!(captured, "overhead")
            }
            _ => panic!("expected Failed(Status(500), source)"),
        }
        assert!(diary.latest_for("overhead").unwrap().is_none());
    }
}
