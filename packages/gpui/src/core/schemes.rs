//! Color schemes read from JSON at run time (docs/color-scheme.md 1.3, 2.2, 3.3 and 3.4).
//!
//! A file is read the way @lievre/tokens/scheme's `readScheme` reads it, with the same lines:
//! shape errors refuse it; colors left out are filled from the default and named in a warning;
//! names lievre does not know are ignored with a warning. Then the contrast rules
//! (contrast-rules.json, and the pairs of lievre-gpui's proposed tokens) must all pass. A scheme
//! that is refused is not used: the app keeps the default and prints one line to stderr, and
//! nothing stops.
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::core::color::Color;
use crate::core::rules::{self, PROPOSED_RULES};
use crate::core::theme;
use crate::tokens::{self, COLOR_NAMES, DEFAULT_VALUES, PROPOSED_NAMES, Scheme};

/// The override for the app's setting (`LIEVRE_SCHEME=slate`), a name or a path.
pub const ENV: &str = "LIEVRE_SCHEME";

const MODES: [&str; 2] = ["paper", "ink"];

/// A scheme that can be used, and what was filled or ignored to get it.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub scheme: Scheme,
    pub warnings: Vec<String>,
}

/// `配色 slate を使わない：paper on-accent / accent 4.04 < 4.5 ほか 3 件`, the same line as
/// @lievre/tokens/scheme's `refusal`.
pub fn refusal(name: &str, reasons: &[String]) -> String {
    let first = reasons.first().map(String::as_str).unwrap_or("");
    let more = if reasons.len() > 1 {
        format!(" ほか {} 件", reasons.len() - 1)
    } else {
        String::new()
    };
    format!("配色 {name} を使わない：{first}{more}")
}

fn alias(value: &str) -> Option<&str> {
    let name = value.strip_prefix("var(--lv-")?.strip_suffix(')')?;
    let ok = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    ok.then_some(name)
}

/// `#rrggbb`, and `#rrggbbaa` when `alpha`.
fn hex(value: &str, alpha: bool) -> bool {
    let Some(digits) = value.strip_prefix('#') else {
        return false;
    };
    (digits.len() == 6 || (alpha && digits.len() == 8))
        && digits.bytes().all(|b| b.is_ascii_hexdigit())
}

fn parse_hex(value: &str) -> Color {
    let digits = &value[1..];
    let rgb = u32::from_str_radix(&digits[..6], 16).unwrap_or(0);
    let a = if digits.len() == 8 {
        u32::from_str_radix(&digits[6..], 16).unwrap_or(255)
    } else {
        255
    };
    Color::rgba(rgb << 8 | a)
}

fn shown(value: Option<&Value>) -> String {
    value.map_or_else(|| String::from("なし"), Value::to_string)
}

fn is_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Only overlay may be translucent: the rules measure the six opaque digits of a text color.
fn translucent_ok(name: &str) -> bool {
    name == "overlay"
}

/// Reads a scheme's parsed JSON: the shape, then filling. `Err` holds the shape errors.
pub fn read_value(json: &Value) -> Result<Read, Vec<String>> {
    let Some(top) = json.as_object() else {
        return Err(vec![String::from("配色の JSON が表でない")]);
    };
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let name = top
        .get("name")
        .and_then(Value::as_str)
        .filter(|n| is_name(n));
    if name.is_none() {
        errors.push(format!(
            "name {} は英小文字と - の名前でない",
            shown(top.get("name"))
        ));
    }
    if top.get("lievre").and_then(Value::as_f64) != Some(1.0) {
        errors.push(format!("lievre {} は 1 でない", shown(top.get("lievre"))));
    }
    let title = top.get("title");
    if title.is_some_and(|t| !t.is_string()) {
        errors.push(format!("title {} は文字列でない", shown(title)));
    }
    // The name as written, for the warnings (JSON.stringify-free, like `${json.name}`).
    let label = match top.get("name") {
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => String::from("undefined"),
    };

    let mut filled: Vec<&str> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut palettes = [tokens::LIEVRE.paper, tokens::LIEVRE.ink];
    for (m, mode) in MODES.iter().enumerate() {
        let given = match top.get(*mode) {
            None => {
                errors.push(format!("{mode} がない"));
                continue;
            }
            Some(Value::Object(map)) => map,
            Some(_) => {
                errors.push(format!("{mode} が表でない"));
                continue;
            }
        };
        for key in given.keys() {
            if !COLOR_NAMES.contains(&key.as_str()) && !unknown.contains(key) {
                unknown.push(key.clone());
            }
        }
        // Every known name gets a value: the scheme's, or the default's when it is left out.
        let mut set: Vec<(&str, Option<String>)> = Vec::new();
        for &name in COLOR_NAMES {
            let Some(value) = given.get(name) else {
                if !PROPOSED_NAMES.contains(&name) && !filled.contains(&name) {
                    filled.push(name);
                }
                let default = DEFAULT_VALUES[m]
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, v)| String::from(*v));
                set.push((name, default));
                continue;
            };
            let Some(value) = value.as_str() else {
                errors.push(format!(
                    "{mode} {name} の値 {} は文字列でない",
                    shown(Some(value))
                ));
                set.push((name, None));
                continue;
            };
            match alias(value) {
                Some(target) if !COLOR_NAMES.contains(&target) => errors.push(format!(
                    "{mode} {name} の別名の先 {target} は lievre のトークンにない"
                )),
                None if !hex(value, translucent_ok(name)) => errors.push(format!(
                    "{mode} {name} の値 {value} は {}・var(--lv-…) のどれでもない",
                    if translucent_ok(name) {
                        "#rrggbb・#rrggbbaa"
                    } else {
                        "#rrggbb"
                    }
                )),
                _ => {}
            }
            set.push((name, Some(String::from(value))));
        }
        let get = |name: &str| -> Option<&str> {
            set.iter()
                .find(|(n, _)| *n == name)
                .and_then(|(_, v)| v.as_deref())
        };
        // Where each alias ends: a loop, or a solid color that ends on a translucent one (text
        // pointing at overlay), is an error.
        let mut ends: Vec<(&str, String)> = Vec::new();
        for &name in COLOR_NAMES {
            let Some(value) = get(name) else { continue };
            let Some(first) = alias(value).filter(|t| COLOR_NAMES.contains(t)) else {
                if hex(value, true) {
                    ends.push((name, String::from(value)));
                }
                continue;
            };
            let mut chain = vec![name];
            let mut end = value.to_string();
            let mut next = Some(first.to_string());
            while let Some(target) = next {
                if chain.contains(&target.as_str()) || !COLOR_NAMES.contains(&target.as_str()) {
                    break;
                }
                let target = COLOR_NAMES.iter().find(|n| **n == target).copied().unwrap();
                chain.push(target);
                end = get(target).unwrap_or("").to_string();
                next = alias(&end).map(String::from);
            }
            if let Some(last) = alias(&end).filter(|l| chain.contains(l)) {
                errors.push(format!(
                    "{mode} {} → {last} が輪になっている",
                    chain.join(" → ")
                ));
                continue;
            }
            // An alias to a bad value or an unknown name is already an error at that name.
            if !hex(&end, true) {
                continue;
            }
            if !translucent_ok(name) && !hex(&end, false) {
                errors.push(format!(
                    "{mode} {name} の別名の先 {first} は透明度つきの {end}。透明度つきは overlay だけ"
                ));
                continue;
            }
            ends.push((name, end));
        }
        for (name, end) in ends {
            palettes[m].set(name, parse_hex(&end));
        }
    }
    if !filled.is_empty() {
        filled.sort_by_key(|n| COLOR_NAMES.iter().position(|c| c == n));
        warnings.push(format!(
            "配色 {label}：{} を既定で補った",
            filled.join("・")
        ));
    }
    if !unknown.is_empty() {
        unknown.sort();
        warnings.push(format!(
            "配色 {label}：{} は知らない名前",
            unknown.join("・")
        ));
    }
    if !errors.is_empty() {
        let mut seen = Vec::new();
        errors.retain(|e| {
            let fresh = !seen.contains(e);
            seen.push(e.clone());
            fresh
        });
        return Err(errors);
    }
    let name = String::from(name.unwrap_or_default());
    let scheme = Scheme {
        title: title
            .and_then(Value::as_str)
            .map_or_else(|| name.clone(), String::from)
            .into(),
        name: name.into(),
        paper: palettes[0],
        ink: palettes[1],
    };
    Ok(Read { scheme, warnings })
}

/// The failed pairs of a scheme that has the right shape: contrast-rules.json, then the pairs
/// of the proposed tokens.
pub fn contrast_failures(scheme: &Scheme) -> Vec<String> {
    let mut out = rules::failures(scheme);
    out.extend(
        rules::measure_with(scheme, PROPOSED_RULES)
            .iter()
            .filter(|m| !m.pass())
            .map(rules::Measured::line),
    );
    out
}

/// Reads and checks a scheme file's text. `Err` holds the reasons it is not used.
pub fn read_str(text: &str) -> Result<Read, Vec<String>> {
    let json: Value =
        serde_json::from_str(text).map_err(|e| vec![format!("JSON として読めない（{e}）")])?;
    let read = read_value(&json)?;
    let failures = contrast_failures(&read.scheme);
    if failures.is_empty() {
        Ok(read)
    } else {
        Err(failures)
    }
}

/// Reads and checks a scheme file.
pub fn read_file(path: &Path) -> Result<Read, Vec<String>> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| vec![format!("{} を読めない（{e}）", path.display())])?;
    read_str(&text)
}

/// A value names a file when it has a `/` or ends in `.json`; otherwise it is a scheme's name.
pub fn is_path(value: &str) -> bool {
    value.contains('/') || value.ends_with(".json")
}

/// Where a scheme's name is looked for, in order (docs/color-scheme.md 3.4):
/// `$XDG_CONFIG_HOME/lievre/schemes/<name>.json` (`~/.config` when unset), then each of
/// `$XDG_DATA_DIRS` (`/usr/local/share:/usr/share` when unset). The built-in schemes come last.
pub fn search_paths(name: &str, env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let set = |key: &str| env(key).filter(|v| !v.is_empty());
    // The XDG spec ignores a relative path.
    let absolute = |v: &String| Path::new(v).is_absolute();
    let mut dirs = Vec::new();
    match (set("XDG_CONFIG_HOME").filter(absolute), set("HOME")) {
        (Some(config), _) => dirs.push(PathBuf::from(config)),
        (None, Some(home)) => dirs.push(Path::new(&home).join(".config")),
        (None, None) => {}
    }
    let data = set("XDG_DATA_DIRS").unwrap_or_else(|| String::from("/usr/local/share:/usr/share"));
    dirs.extend(
        data.split(':')
            .filter(|d| Path::new(d).is_absolute())
            .map(PathBuf::from),
    );
    dirs.into_iter()
        .map(|dir| {
            dir.join("lievre")
                .join("schemes")
                .join(format!("{name}.json"))
        })
        .collect()
}

/// A scheme by name or path, read and checked. `Err` is the one line to print.
pub fn load_with(asked: &str, env: &dyn Fn(&str) -> Option<String>) -> Result<Read, String> {
    let refuse = |reasons: Vec<String>| refusal(asked, &reasons);
    if is_path(asked) {
        return read_file(Path::new(asked)).map_err(refuse);
    }
    if is_name(asked) {
        if let Some(path) = search_paths(asked, env).into_iter().find(|p| p.is_file()) {
            return read_file(&path).map_err(refuse);
        }
        if let Some(scheme) = theme::scheme(asked) {
            return Ok(Read {
                scheme,
                warnings: Vec::new(),
            });
        }
    }
    Err(refuse(vec![format!(
        "見つからない（{} などを探した）",
        search_paths(asked, env)
            .first()
            .map_or_else(String::new, |p| p.display().to_string())
    )]))
}

/// A scheme by name or path, from the real environment.
pub fn load(asked: &str) -> Result<Read, String> {
    load_with(asked, &|key| std::env::var(key).ok())
}

/// The scheme to draw with: `LIEVRE_SCHEME`, else the app's setting (`[lievre] scheme`), else
/// `lievre`. Warnings and a refusal go to `report` one line each, and a refused scheme falls back
/// to the default.
pub fn choose_with(
    setting: Option<&str>,
    env: &dyn Fn(&str) -> Option<String>,
    report: &mut dyn FnMut(String),
) -> Scheme {
    let asked = env(ENV)
        .filter(|v| !v.is_empty())
        .or_else(|| setting.filter(|v| !v.is_empty()).map(String::from));
    let Some(asked) = asked else {
        return tokens::LIEVRE;
    };
    match load_with(&asked, env) {
        Ok(read) => {
            for warning in read.warnings {
                report(warning);
            }
            read.scheme
        }
        Err(line) => {
            report(line);
            tokens::LIEVRE
        }
    }
}

/// `choose_with` on the real environment, reporting to stderr.
pub fn choose(setting: Option<&str>) -> Scheme {
    choose_with(setting, &|key| std::env::var(key).ok(), &mut |line| {
        eprintln!("{line}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::contrast_samples;

    fn no_env(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn reads_the_samples_like_the_typescript_check() {
        // packages/tokens/fixtures/shape/expected.json, which test/scheme.test.mjs also reads.
        for (file, text, errors, warnings) in contrast_samples::SHAPES {
            let json: Value = serde_json::from_str(text).unwrap();
            let (got_errors, got_warnings) = match read_value(&json) {
                Ok(read) => (Vec::new(), read.warnings),
                Err(errors) => (errors, Vec::new()),
            };
            assert_eq!(got_errors, *errors, "{file}");
            if errors.is_empty() {
                assert_eq!(got_warnings, *warnings, "{file}");
            }
        }
    }

    /// slate.json as written; the crate's source is packages/gpui alone under Nix, so it comes
    /// through tokens.rs.
    fn slate_json() -> &'static str {
        contrast_samples::SCHEME_FILES
            .iter()
            .find(|(file, _)| *file == "slate.json")
            .expect("schemes/slate.json")
            .1
    }

    #[test]
    fn a_built_in_scheme_written_as_json_reads_back_the_same() {
        // What `pnpm run tokens` compiled in, and what reading the same file at run time gives.
        for (file, text) in contrast_samples::SCHEME_FILES {
            let read = read_str(text).unwrap_or_else(|e| panic!("{file}: {e:?}"));
            let built_in = tokens::SCHEMES.iter().find(|s| s.name == read.scheme.name);
            assert_eq!(Some(&read.scheme), built_in, "{file}");
        }
        assert!(read_str(slate_json()).unwrap().warnings.is_empty());
    }

    #[test]
    fn a_failing_scheme_is_refused_in_one_line() {
        let mut json: Value = serde_json::from_str(slate_json()).unwrap();
        json["paper"]["accent"] = Value::from("#4f7fc8");
        let reasons = read_str(&json.to_string()).unwrap_err();
        assert_eq!(
            refusal("slate", &reasons),
            "配色 slate を使わない：paper focus / selected 2.92 < 3 ほか 3 件"
        );
    }

    #[test]
    fn looks_in_the_config_then_the_data_dirs() {
        let env = |key: &str| match key {
            "HOME" => Some(String::from("/home/a")),
            "XDG_CONFIG_HOME" => Some(String::from("relative/config")),
            "XDG_DATA_DIRS" => Some(String::from("/nix/profile/share::share:/usr/share")),
            _ => None,
        };
        assert_eq!(
            search_paths("slate", &env),
            [
                "/home/a/.config/lievre/schemes/slate.json",
                "/nix/profile/share/lievre/schemes/slate.json",
                "/usr/share/lievre/schemes/slate.json",
            ]
            .map(PathBuf::from)
        );
        let config = |key: &str| (key == "XDG_CONFIG_HOME").then(|| String::from("/c"));
        assert_eq!(
            search_paths("x", &config)[0],
            PathBuf::from("/c/lievre/schemes/x.json")
        );
    }

    #[test]
    fn a_file_in_the_config_comes_before_the_built_in() {
        let dir = std::env::temp_dir().join(format!("lievre-schemes-{}", std::process::id()));
        let schemes = dir.join("lievre").join("schemes");
        std::fs::create_dir_all(&schemes).unwrap();
        let mut json: Value = serde_json::from_str(slate_json()).unwrap();
        json["title"] = Value::from("手元の slate");
        std::fs::write(schemes.join("slate.json"), json.to_string()).unwrap();
        let config = dir.to_string_lossy().into_owned();
        let env = move |key: &str| (key == "XDG_CONFIG_HOME").then(|| config.clone());
        let read = load_with("slate", &env).unwrap();
        assert_eq!(read.scheme.title, "手元の slate");
        // A path is read as a file, wherever it is.
        let path = schemes.join("slate.json");
        let read = load_with(&path.to_string_lossy(), &no_env).unwrap();
        assert_eq!(read.scheme.title, "手元の slate");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_override_wins_and_a_refused_scheme_falls_back() {
        let mut lines = Vec::new();
        let env = |key: &str| (key == ENV).then(|| String::from("slate"));
        let scheme = choose_with(Some("lievre"), &env, &mut |l| lines.push(l));
        assert_eq!(scheme.name, "slate");
        let scheme = choose_with(Some("slate"), &no_env, &mut |l| lines.push(l));
        assert_eq!(scheme.name, "slate");
        assert_eq!(
            choose_with(None, &no_env, &mut |l| lines.push(l)),
            tokens::LIEVRE
        );
        assert_eq!(
            choose_with(Some(""), &no_env, &mut |l| lines.push(l)),
            tokens::LIEVRE
        );
        assert!(lines.is_empty());
        let missing = choose_with(Some("no-such"), &no_env, &mut |l| lines.push(l));
        assert_eq!(missing, tokens::LIEVRE);
        assert_eq!(lines.len(), 1);
        assert!(
            lines[0].starts_with("配色 no-such を使わない：見つからない"),
            "{}",
            lines[0]
        );
    }
}
