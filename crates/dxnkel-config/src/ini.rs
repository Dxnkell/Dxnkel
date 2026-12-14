//! `settings.ini` read and written as the runtime reads it
//! (`larp_hle::settings`): `key = value` lines, `;` and `#` comments (also
//! after a value), `[section]` headers that change nothing, and for each
//! key the last valid line wins. A value is one of the setting's choices
//! (any letter case), the number a choice stands for, or `default`.

use std::collections::BTreeMap;

use crate::{DEFAULT, Spec, find, schema};

/// A setting's value from the file, by its canonical choice text, or
/// [`DEFAULT`].
pub type Values = BTreeMap<&'static str, &'static str>;

/// Something in the file the runtime ignores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    /// A line that is not blank, a comment, a section or `key = value`.
    NotAnEntry { line: usize },
    /// A key no setting has.
    UnknownKey { line: usize, key: String },
    /// A value that is none of the setting's choices.
    InvalidValue {
        line: usize,
        key: &'static str,
        value: String,
    },
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Issue::NotAnEntry { line } => {
                write!(f, "line {line}: not a `key = value` line, ignored")
            }
            Issue::UnknownKey { line, key } => {
                write!(f, "line {line}: unknown setting `{key}`, ignored")
            }
            Issue::InvalidValue { line, key, value } => {
                let choices = find(key).map(|s| s.choices.join(", ")).unwrap_or_default();
                write!(
                    f,
                    "line {line}: `{value}` is not a value of `{key}` (default, {choices}), ignored"
                )
            }
        }
    }
}

/// What a file sets and what in it is ignored.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parsed {
    pub values: Values,
    pub issues: Vec<Issue>,
}

/// The canonical text of `value` for `spec`: a choice's own spelling or
/// [`DEFAULT`]; `None` when it is not a value of the setting.
pub fn canonical(spec: &Spec, value: &str) -> Option<&'static str> {
    if value.eq_ignore_ascii_case(DEFAULT) {
        return Some(DEFAULT);
    }
    if let Some(&text) = spec.choices.iter().find(|c| c.eq_ignore_ascii_case(value)) {
        return Some(text);
    }
    let number = value.parse::<f64>().ok().filter(|n| n.is_finite())?;
    let i = spec.values.iter().position(|v| (v - number).abs() < 1e-4)?;
    Some(spec.choices[i])
}

/// Reads a settings file's text.
pub fn parse(text: &str) -> Parsed {
    let specs = schema();
    let mut parsed = Parsed::default();
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let t = raw.trim();
        if t.is_empty() || t.starts_with([';', '#', '[']) {
            continue;
        }
        let Some((key, value)) = t.split_once('=') else {
            parsed.issues.push(Issue::NotAnEntry { line });
            continue;
        };
        let key = key.trim();
        let value = value.split([';', '#']).next().unwrap_or("").trim();
        let Some(spec) = specs.iter().find(|s| s.key == key) else {
            parsed.issues.push(Issue::UnknownKey {
                line,
                key: key.to_owned(),
            });
            continue;
        };
        match canonical(spec, value) {
            Some(text) => {
                parsed.values.insert(spec.key, text);
            }
            None => parsed.issues.push(Issue::InvalidValue {
                line,
                key: spec.key,
                value: value.to_owned(),
            }),
        }
    }
    parsed
}

/// A settings file holding `values`, one line each in the schema's order.
/// Settings left at [`DEFAULT`] are written too, so the file says so.
pub fn render(values: &Values) -> String {
    schema()
        .iter()
        .filter_map(|s| values.get(s.key).map(|v| format!("{} = {v}\n", s.key)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(pairs: &[(&'static str, &'static str)]) -> Values {
        pairs.iter().copied().collect()
    }

    #[test]
    fn reads_an_existing_settings_file() {
        // The shape the runtime and the launchers write: a header comment,
        // a section, trailing comments, a number for a choice and a key
        // given twice.
        let text = "; DXNKEL settings\r\n\
                    [picture]\r\n\
                    frame_rate = 40 ; cap\r\n\
                    frame_rate = 60 # active\r\n\
                    upscaler = DLSS\r\n\
                    upscaler_mode = 0.5\r\n\
                    reflex = default\r\n\
                    \r\n";
        let parsed = parse(text);
        assert_eq!(parsed.issues, []);
        assert_eq!(
            parsed.values,
            values(&[
                ("frame_rate", "60"),
                ("upscaler", "dlss"),
                ("upscaler_mode", "performance"),
                ("reflex", DEFAULT),
            ])
        );
    }

    #[test]
    fn the_last_valid_line_wins() {
        let parsed = parse("frame_rate = 30\nframe_rate = 75\n");
        assert_eq!(parsed.values, values(&[("frame_rate", "30")]));
        assert_eq!(
            parsed.issues,
            [Issue::InvalidValue {
                line: 2,
                key: "frame_rate",
                value: "75".into()
            }]
        );
    }

    #[test]
    fn reports_what_the_runtime_ignores() {
        let parsed =
            parse("no equals sign\nwarp_speed = 9\nupscaler = magic\nupscaler_mode = NaN\n");
        assert_eq!(
            parsed.issues,
            [
                Issue::NotAnEntry { line: 1 },
                Issue::UnknownKey {
                    line: 2,
                    key: "warp_speed".into()
                },
                Issue::InvalidValue {
                    line: 3,
                    key: "upscaler",
                    value: "magic".into()
                },
                Issue::InvalidValue {
                    line: 4,
                    key: "upscaler_mode",
                    value: "NaN".into()
                },
            ]
        );
        assert!(parsed.values.is_empty());
        assert_eq!(
            parsed.issues[2].to_string(),
            "line 3: `magic` is not a value of `upscaler` (default, off, dlss, fsr, xess), ignored"
        );
    }

    #[test]
    fn an_empty_value_is_invalid_not_default() {
        let parsed = parse("reflex =\n");
        assert_eq!(
            parsed.issues,
            [Issue::InvalidValue {
                line: 1,
                key: "reflex",
                value: String::new()
            }]
        );
    }

    #[test]
    fn every_choice_and_its_number_read_back() {
        for spec in schema() {
            for (text, value) in spec.choices.iter().zip(&spec.values) {
                assert_eq!(canonical(&spec, text), Some(*text), "{}", spec.key);
                assert_eq!(
                    canonical(&spec, &text.to_uppercase()),
                    Some(*text),
                    "{}",
                    spec.key
                );
                assert_eq!(
                    canonical(&spec, &value.to_string()),
                    Some(*text),
                    "{} {value}",
                    spec.key
                );
            }
            assert_eq!(canonical(&spec, "Default"), Some(DEFAULT));
        }
    }

    #[test]
    fn written_files_read_back_unchanged() {
        // One value per setting, cycling through the choices, plus default.
        let all = schema();
        for round in 0..3 {
            let written: Values = all
                .iter()
                .map(|s| {
                    let i = round % (s.choices.len() + 1);
                    (
                        s.key,
                        if i == s.choices.len() {
                            DEFAULT
                        } else {
                            s.choices[i]
                        },
                    )
                })
                .collect();
            let text = render(&written);
            let parsed = parse(&text);
            assert_eq!(parsed.issues, [], "round {round}");
            assert_eq!(parsed.values, written, "round {round}");
        }
    }

    #[test]
    fn render_keeps_the_schema_order() {
        let text = render(&values(&[("reflex", "on"), ("frame_rate", "120")]));
        assert_eq!(text, "frame_rate = 120\nreflex = on\n");
    }
}
