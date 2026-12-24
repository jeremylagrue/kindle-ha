//! On-screen language. Each app keeps all its texts in one `texts.rs` file, with one table per language; this
//! module only picks the language and fills placeholders.
//!
//! Language: `LANG_UI` env var, else the `lang` file in the app folder, else the `lang` file of the framework
//! folder (`/mnt/us/kindle-ha`), else English. Values: `en`, `fr`, `lt` (Lithuanian).
//! To add a language: add a variant here, then a table in each app's `texts.rs`.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lang {
    En,
    Fr,
    Lt,
}

/// Framework folder on a Kindle Touch, where a device-wide `lang` file can live.
pub const FRAMEWORK_DIR: &str = "/mnt/us/kindle-ha";

/// Language for an app whose settings live in `app_dir`.
pub fn lang(app_dir: &str) -> Lang {
    let v = crate::screen::setting("LANG_UI", app_dir, "lang").or_else(|| crate::screen::setting("LANG_UI", FRAMEWORK_DIR, "lang"));
    match v.as_deref() {
        Some(l) if l.starts_with("fr") => Lang::Fr,
        Some(l) if l.starts_with("lt") => Lang::Lt,
        _ => Lang::En,
    }
}

/// Replaces `{name}` placeholders: `fill("Sent to {speaker}", &[("speaker", "Roam")])`.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut s = template.to_string();
    for (k, v) in values {
        s = s.replace(&format!("{{{}}}", k), v);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_placeholders() {
        assert_eq!(fill("{a} and {b}", &[("a", "1"), ("b", "2")]), "1 and 2");
        assert_eq!(fill("no placeholder", &[("a", "1")]), "no placeholder");
    }
}
