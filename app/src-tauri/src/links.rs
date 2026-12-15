//! Pages outside Yee-haw that the About page links to. The window names a link and the
//! browser opens its fixed address, so the window cannot open any other address.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Link {
    /// Yee-haw's source code.
    Repository,
    /// The maker's website.
    Website,
    /// The maker's GitHub profile.
    Profile,
    /// The maker's Buy Me a Coffee page.
    Coffee,
}

impl Link {
    pub fn url(self) -> &'static str {
        match self {
            Self::Repository => "https://github.com/AtaOzeren/Yee-haw",
            Self::Website => "https://www.ataozeren.com/",
            Self::Profile => "https://github.com/AtaOzeren",
            Self::Coffee => "https://buymeacoffee.com/ataozeren",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn links_match_the_typescript_names() {
        let names = ["repository", "website", "profile", "coffee"];
        let links: Vec<Link> = names
            .iter()
            .map(|name| serde_json::from_value(json!(name)).unwrap())
            .collect();
        assert_eq!(
            links,
            [Link::Repository, Link::Website, Link::Profile, Link::Coffee]
        );
    }

    #[test]
    fn unknown_links_are_refused() {
        assert!(serde_json::from_value::<Link>(json!("https://example.com")).is_err());
    }

    #[test]
    fn every_link_is_a_secure_web_address() {
        for link in [Link::Repository, Link::Website, Link::Profile, Link::Coffee] {
            assert!(link.url().starts_with("https://"), "{link:?}");
        }
    }
}
