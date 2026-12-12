use serde::{Deserialize, Serialize};

/// The picture on an account's poster: one of Yee-haw's western icons in one of its colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Avatar {
    pub icon: AvatarIcon,
    pub color: AvatarColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AvatarIcon {
    Hat,
    Boot,
    Cactus,
    Horseshoe,
    WagonWheel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AvatarColor {
    Orange,
    Turquoise,
    Brick,
    Sage,
    Denim,
    Mustard,
}

impl AvatarIcon {
    pub const ALL: [Self; 5] = [
        Self::Hat,
        Self::Boot,
        Self::Cactus,
        Self::Horseshoe,
        Self::WagonWheel,
    ];
}

impl AvatarColor {
    pub const ALL: [Self; 6] = [
        Self::Orange,
        Self::Turquoise,
        Self::Brick,
        Self::Sage,
        Self::Denim,
        Self::Mustard,
    ];
}

impl Avatar {
    /// Icons and colors cycle at different lengths, so the first 30 defaults all differ.
    pub fn nth(index: usize) -> Self {
        Self {
            icon: AvatarIcon::ALL[index % AvatarIcon::ALL.len()],
            color: AvatarColor::ALL[index % AvatarColor::ALL.len()],
        }
    }

    /// The first default no account wears yet; once all are worn, the first one again.
    pub fn first_unused(worn: &[Avatar]) -> Self {
        let combinations = AvatarIcon::ALL.len() * AvatarColor::ALL.len();
        (0..combinations)
            .map(Self::nth)
            .find(|avatar| !worn.contains(avatar))
            .unwrap_or_else(|| Self::nth(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_thirty_defaults_are_all_different() {
        let defaults: Vec<Avatar> = (0..30).map(Avatar::nth).collect();
        for (index, avatar) in defaults.iter().enumerate() {
            assert!(!defaults[..index].contains(avatar), "{avatar:?} repeats");
        }
    }

    #[test]
    fn first_unused_skips_worn_avatars() {
        assert_eq!(Avatar::first_unused(&[]), Avatar::nth(0));
        assert_eq!(
            Avatar::first_unused(&[Avatar::nth(0), Avatar::nth(2)]),
            Avatar::nth(1)
        );
    }

    #[test]
    fn names_are_kebab_case() {
        let avatar = Avatar {
            icon: AvatarIcon::WagonWheel,
            color: AvatarColor::Turquoise,
        };
        assert_eq!(
            serde_json::to_value(avatar).unwrap(),
            serde_json::json!({"icon": "wagon-wheel", "color": "turquoise"})
        );
    }
}
