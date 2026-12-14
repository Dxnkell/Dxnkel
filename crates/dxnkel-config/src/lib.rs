//! One settings schema for every part of DXNKEL.
//!
//! The authoritative definitions are [`larp_game::settings::SETTINGS`]: the
//! runtime applies them and the Windows launcher's backend lists them. This
//! crate adds nothing to the runtime. It gives the tools and launchers:
//!
//! - [`schema`]: the definitions as plain data.
//! - [`ini`]: reading, validating and writing `settings.ini` the way the
//!   runtime reads it, with the problems found in it.
//! - [`generate`]: the TypeScript and Python definitions the launchers
//!   import, produced from the schema at build time (`cargo run -p
//!   dxnkel-config -- generate`). A test fails when a committed copy is
//!   stale, so a setting is added or changed in one place only.

pub mod generate;
pub mod ini;

use larp_game::settings::{Page, SETTINGS, Setting, When};

/// When a change to a setting reaches the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applies {
    /// While the game runs.
    Now,
    /// While the game runs, at its next frame reset.
    Reset,
    /// At the next start.
    Start,
}

impl Applies {
    pub const fn name(self) -> &'static str {
        match self {
            Applies::Now => "now",
            Applies::Reset => "reset",
            Applies::Start => "start",
        }
    }
}

/// One setting as the launchers and tools see it.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    /// The key in `settings.ini`.
    pub key: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    /// The environment variable that overrides the file, if any.
    pub env: Option<&'static str>,
    /// The values offered, as written in the file.
    pub choices: Vec<&'static str>,
    /// The number each choice stands for; the file may hold the number.
    pub values: Vec<f64>,
    /// What `default` means where the layer decides it; `None` where it is
    /// the game's own value.
    pub default_detail: Option<&'static str>,
    /// Read by the game, effect on PC not established.
    pub advanced: bool,
    /// Given at the launch only (its environment variable), not in the file.
    pub launch_only: bool,
    /// In the file only, not offered by the launchers.
    pub ini_only: bool,
    pub applies: Applies,
}

/// The value meaning "the game's or the layer's own".
pub const DEFAULT: &str = "default";

fn spec(s: &Setting) -> Spec {
    Spec {
        key: s.key,
        label: s.label,
        about: s.about,
        env: s.env,
        choices: s.choices.iter().map(|c| c.text).collect(),
        values: s.choices.iter().map(|c| c.value).collect(),
        default_detail: s.target.layer_default(),
        advanced: s.page == Page::Untested,
        launch_only: s.at_launch(),
        ini_only: s.ini_only(),
        applies: match s.when {
            When::Now => Applies::Now,
            When::Reset => Applies::Reset,
            When::Start(_) => Applies::Start,
        },
    }
}

/// Every setting, in the schema's order.
pub fn schema() -> Vec<Spec> {
    SETTINGS.iter().map(spec).collect()
}

/// The setting with this key.
pub fn find(key: &str) -> Option<Spec> {
    SETTINGS.iter().find(|s| s.key == key).map(spec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn schema_follows_the_runtime_table() {
        let all = schema();
        assert_eq!(all.len(), SETTINGS.len());
        for (spec, setting) in all.iter().zip(SETTINGS) {
            assert_eq!(spec.key, setting.key);
            assert_eq!(spec.choices.len(), setting.choices.len());
        }
    }

    #[test]
    fn keys_and_variables_are_unique() {
        let mut keys = HashSet::new();
        let mut envs = HashSet::new();
        for spec in schema() {
            assert!(keys.insert(spec.key), "{} twice", spec.key);
            let mut chars = spec.key.chars();
            assert!(
                chars.next().is_some_and(|c| c.is_ascii_lowercase()),
                "{}",
                spec.key
            );
            assert!(
                chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{}",
                spec.key
            );
            if let Some(env) = spec.env {
                assert!(envs.insert(env), "{env} twice");
                assert!(env.starts_with("LARP_"), "{env}");
            }
        }
    }

    #[test]
    fn choices_are_unambiguous_in_the_file() {
        for spec in schema() {
            assert!(!spec.choices.is_empty(), "{}", spec.key);
            let mut texts = HashSet::new();
            for text in &spec.choices {
                assert!(!text.eq_ignore_ascii_case(DEFAULT), "{}: {text}", spec.key);
                assert!(
                    !text.contains([';', '#', '\n', '=']),
                    "{}: {text}",
                    spec.key
                );
                assert!(
                    texts.insert(text.to_ascii_lowercase()),
                    "{}: {text} twice",
                    spec.key
                );
            }
            for (i, a) in spec.values.iter().enumerate() {
                for b in &spec.values[i + 1..] {
                    assert!((a - b).abs() >= 1e-4, "{}: two choices share {a}", spec.key);
                }
            }
        }
    }

    #[test]
    fn launch_only_settings_have_a_variable() {
        for spec in schema().into_iter().filter(|s| s.launch_only) {
            assert!(spec.env.is_some(), "{}", spec.key);
        }
    }

    #[test]
    fn existing_defaults_are_kept() {
        let get = |key| find(key).unwrap_or_else(|| panic!("{key}"));
        assert_eq!(get("upscaler_mode").default_detail, Some("performance"));
        assert_eq!(get("frame_generation").default_detail, Some("off"));
        assert_eq!(get("reflex").default_detail, Some("on"));
        assert_eq!(get("display_mode").default_detail, Some("borderless"));
        assert_eq!(get("frame_rate").default_detail, None);
        assert_eq!(
            get("frame_rate").choices,
            ["20", "30", "40", "60", "90", "120"]
        );
        assert_eq!(get("frame_rate").env, Some("LARP_FRAME_RATE"));
        assert!(find("no_such_setting").is_none());
    }
}
