use crate::{Error, Result};
use serde_json::{Map, Value};

const LOGIN_KEY: &str = "claudeAiOauth";

/// What Claude Code saves in the Keychain, or in a file on Windows: its Claude login next to logins for MCP servers. Only the
/// Claude login belongs to an account; MCP logins stay with the machine.
#[derive(Debug, Default)]
pub(crate) struct CredentialDocument(Map<String, Value>);

impl CredentialDocument {
    /// A missing entry reads as an empty document.
    pub fn parse(text: Option<&str>) -> Result<Self> {
        let Some(text) = text else {
            return Ok(Self::default());
        };
        match serde_json::from_str(text) {
            Ok(Value::Object(entries)) => Ok(Self(entries)),
            _ => Err(Error::format(
                "Claude Code's saved login",
                &"it is not a JSON object, so Yee-haw will not change it",
            )),
        }
    }

    pub fn login(&self) -> Option<&Value> {
        self.0.get(LOGIN_KEY)
    }

    pub fn replace_login(&mut self, login: Option<Value>) {
        match login {
            Some(login) => {
                self.0.insert(LOGIN_KEY.to_owned(), login);
            }
            None => {
                self.0.shift_remove(LOGIN_KEY);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn to_json(&self) -> String {
        Value::Object(self.0.clone()).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ENTRY: &str =
        r#"{"mcpOAuth":{"server":{"token":"m"}},"claudeAiOauth":{"accessToken":"a"}}"#;

    #[test]
    fn missing_entry_is_empty() {
        let document = CredentialDocument::parse(None).unwrap();
        assert!(document.is_empty());
        assert!(document.login().is_none());
    }

    #[test]
    fn login_is_read_from_its_key() {
        let document = CredentialDocument::parse(Some(ENTRY)).unwrap();
        assert_eq!(document.login().unwrap()["accessToken"], "a");
    }

    #[test]
    fn replacing_login_keeps_mcp_logins_and_order() {
        let mut document = CredentialDocument::parse(Some(ENTRY)).unwrap();
        document.replace_login(Some(json!({"accessToken": "b"})));
        assert_eq!(
            document.to_json(),
            r#"{"mcpOAuth":{"server":{"token":"m"}},"claudeAiOauth":{"accessToken":"b"}}"#
        );
    }

    #[test]
    fn removing_login_keeps_mcp_logins() {
        let mut document = CredentialDocument::parse(Some(ENTRY)).unwrap();
        document.replace_login(None);
        assert_eq!(
            document.to_json(),
            r#"{"mcpOAuth":{"server":{"token":"m"}}}"#
        );
    }

    #[test]
    fn removing_the_only_login_leaves_it_empty() {
        let mut document =
            CredentialDocument::parse(Some(r#"{"claudeAiOauth":{"accessToken":"a"}}"#)).unwrap();
        document.replace_login(None);
        assert!(document.is_empty());
    }

    #[test]
    fn unexpected_format_is_refused() {
        for text in ["not json", "[1,2]", "\"text\""] {
            assert!(CredentialDocument::parse(Some(text)).is_err(), "{text}");
        }
    }
}
