use crate::{Error, Result};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::{Map, Value};

const API_KEY: &str = "OPENAI_API_KEY";
const PROFILE_CLAIM: &str = "https://api.openai.com/profile";

/// What Codex saves in `auth.json`. The whole document belongs to the account, so it is stored
/// and put back exactly as Codex wrote it; Yee-haw only looks inside to say whose it is.
#[derive(Debug)]
pub(super) struct LoginDocument {
    text: String,
    entries: Map<String, Value>,
}

impl LoginDocument {
    pub fn parse(text: String) -> Result<Self> {
        match serde_json::from_str(&text) {
            Ok(Value::Object(entries)) => Ok(Self { text, entries }),
            _ => Err(Error::format(
                "Codex's saved login",
                &"it is not a JSON object, so Yee-haw will not change it",
            )),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The email of the ChatGPT account, or what else Codex is signed in with.
    pub fn signed_in_as(&self) -> Option<String> {
        self.email()
            .or_else(|| {
                let has_key = self.entries.get(API_KEY).is_some_and(Value::is_string);
                has_key.then(|| "API key".to_owned())
            })
            .or_else(|| (!self.entries.is_empty()).then(|| "an unknown account".to_owned()))
    }

    /// The email is inside the ID token, a signed JSON object. The signature does not matter here:
    /// the email is only shown.
    fn email(&self) -> Option<String> {
        let token = self.entries.get("tokens")?.get("id_token")?.as_str()?;
        let payload = token.split('.').nth(1)?;
        let bytes = BASE64_URL_SAFE_NO_PAD
            .decode(payload.trim_end_matches('='))
            .ok()?;
        let claims: Value = serde_json::from_slice(&bytes).ok()?;
        claims
            .get("email")
            .or_else(|| claims.get(PROFILE_CLAIM)?.get("email"))?
            .as_str()
            .map(str::to_owned)
    }
}

/// A login as Codex saves it, for tests.
#[cfg(test)]
pub(crate) fn login_of(email: &str) -> String {
    let claims = serde_json::json!({ "email": email }).to_string();
    let token = format!("header.{}.signature", BASE64_URL_SAFE_NO_PAD.encode(claims));
    serde_json::to_string_pretty(&serde_json::json!({
        "auth_mode": "chatgpt",
        "OPENAI_API_KEY": null,
        "tokens": {"id_token": token, "refresh_token": format!("refresh-{email}")},
    }))
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn signed_in_as(document: &Value) -> Option<String> {
        LoginDocument::parse(document.to_string())
            .unwrap()
            .signed_in_as()
    }

    fn token(claims: &Value) -> String {
        format!("a.{}.c", BASE64_URL_SAFE_NO_PAD.encode(claims.to_string()))
    }

    #[test]
    fn the_email_comes_from_the_id_token() {
        let login = LoginDocument::parse(login_of("işık@example.com")).unwrap();
        assert_eq!(login.signed_in_as().as_deref(), Some("işık@example.com"));
    }

    #[test]
    fn the_email_can_be_in_the_profile_claim() {
        let claims = json!({(PROFILE_CLAIM): {"email": "a@example.com"}});
        let document = json!({"tokens": {"id_token": token(&claims)}});
        assert_eq!(signed_in_as(&document).as_deref(), Some("a@example.com"));
    }

    #[test]
    fn a_login_without_an_email_is_still_a_login() {
        assert_eq!(
            signed_in_as(&json!({"auth_mode": "apikey", "OPENAI_API_KEY": "sk-1"})).as_deref(),
            Some("API key")
        );
        for unreadable in [
            json!({"tokens": {"id_token": "not a token"}}),
            json!({"tokens": {"id_token": "a.!!!.c"}}),
            json!({"personal_access_token": "x", "OPENAI_API_KEY": null}),
        ] {
            assert_eq!(
                signed_in_as(&unreadable).as_deref(),
                Some("an unknown account")
            );
        }
        assert_eq!(signed_in_as(&json!({})), None);
    }

    #[test]
    fn the_text_is_kept_as_codex_wrote_it() {
        let text = "{\n  \"tokens\" : null, \"new_in_codex\": 1.50 }\n";
        assert_eq!(LoginDocument::parse(text.to_owned()).unwrap().text(), text);
    }

    #[test]
    fn unexpected_format_is_refused() {
        for text in ["", "not json", "[1,2]", "\"text\""] {
            assert!(LoginDocument::parse(text.to_owned()).is_err(), "{text}");
        }
    }
}
