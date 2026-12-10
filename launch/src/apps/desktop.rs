//! Desktop entry parsing, per the freedesktop Desktop Entry spec: the `[Desktop Entry]`
//! group, localized keys, string escapes and the Exec quoting rules.

use std::collections::HashMap;

/// Keys of the `[Desktop Entry]` group, values unescaped. Localized keys keep their
/// `[locale]` suffix: `Name[ru]`.
pub struct Entry(HashMap<String, String>);

impl Entry {
    pub fn parse(text: &str) -> Self {
        let mut keys = HashMap::new();
        let mut in_main = false;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') {
                in_main = line == "[Desktop Entry]";
                continue;
            }
            if !in_main {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                // The first occurrence wins, like in GLib.
                keys.entry(k.trim().to_owned())
                    .or_insert_with(|| unescape(v.trim()));
            }
        }
        Self(keys)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    /// `key[ll_CC]`, `key[ll]`, then `key`, for the locales in preference order.
    pub fn localized(&self, key: &str, locales: &[String]) -> Option<&str> {
        locales
            .iter()
            .find_map(|l| self.get(&format!("{key}[{l}]")))
            .or_else(|| self.get(key))
    }

    pub fn bool(&self, key: &str) -> bool {
        self.get(key) == Some("true")
    }

    /// A `;`-separated list (`OnlyShowIn`, `Keywords`), empty items dropped.
    pub fn list(&self, value: Option<&str>) -> Vec<String> {
        value.map_or_else(Vec::new, |v| {
            v.split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect()
        })
    }
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            // `\;` stays escaped so list splitting can tell it apart; nothing else uses it.
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Locales to try for `[locale]` keys, from LC_ALL / LC_MESSAGES / LANG:
/// `ru_RU.UTF-8@x` → `ru_RU@x`, `ru_RU`, `ru@x`, `ru`.
pub fn locales() -> Vec<String> {
    let raw = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default();
    locales_of(&raw)
}

fn locales_of(raw: &str) -> Vec<String> {
    let (rest, modifier) = raw
        .split_once('@')
        .map_or((raw, None), |(r, m)| (r, Some(m)));
    let rest = rest.split('.').next().unwrap_or("");
    let lang = rest.split('_').next().unwrap_or("");
    if lang.is_empty() || lang == "C" || lang == "POSIX" {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut add = |s: String| {
        if !out.contains(&s) {
            out.push(s);
        }
    };
    if let Some(m) = modifier {
        add(format!("{rest}@{m}"));
    }
    add(rest.to_owned());
    if let Some(m) = modifier {
        add(format!("{lang}@{m}"));
    }
    add(lang.to_owned());
    out
}

/// Splits an Exec value into argv and expands field codes. File/URL codes expand to
/// nothing (nothing is being opened); `%i` → `--icon <icon>`, `%c` → name, `%k` → path.
pub fn exec_argv(exec: &str, icon: Option<&str>, name: &str, path: &str) -> Option<Vec<String>> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut in_arg = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                in_arg = true;
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            e @ ('"' | '`' | '$' | '\\') => cur.push(e),
                            other => {
                                cur.push('\\');
                                cur.push(other);
                            }
                        },
                        // Field codes are not allowed in quotes, but GLib still turns %% into %.
                        '%' if chars.peek() == Some(&'%') => {
                            chars.next();
                            cur.push('%');
                        }
                        other => cur.push(other),
                    }
                }
            }
            ' ' | '\t' => {
                if in_arg {
                    args.push(std::mem::take(&mut cur));
                    in_arg = false;
                }
            }
            // A code that expands to nothing does not start an argument by itself.
            '%' => match chars.next() {
                Some('%') => {
                    in_arg = true;
                    cur.push('%');
                }
                Some('c') => {
                    in_arg = true;
                    cur.push_str(name);
                }
                Some('k') => {
                    in_arg = true;
                    cur.push_str(path);
                }
                Some('i') => {
                    if let Some(icon) = icon.filter(|i| !i.is_empty()) {
                        if !cur.is_empty() {
                            args.push(std::mem::take(&mut cur));
                        }
                        args.push("--icon".into());
                        cur.push_str(icon);
                        in_arg = true;
                    }
                }
                // %f %F %u %U and the deprecated %d %D %n %N %v %m: nothing to pass.
                Some(_) | None => {}
            },
            other => {
                in_arg = true;
                cur.push(other);
            }
        }
    }
    if in_arg {
        args.push(cur);
    }
    (!args.is_empty()).then_some(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localized_and_groups() {
        let e = Entry::parse(
            "# c\n[Desktop Entry]\nName=Files\nName[ru]=Файлы\nName=dup\nKeywords=a;b\\;c;;\n[Desktop Action new]\nName=New\n",
        );
        assert_eq!(
            e.localized("Name", &locales_of("ru_RU.UTF-8")),
            Some("Файлы")
        );
        assert_eq!(
            e.localized("Name", &locales_of("de_DE.UTF-8")),
            Some("Files")
        );
        assert_eq!(e.list(e.get("Keywords")), ["a", "b\\", "c"]);
    }

    #[test]
    fn locale_fallbacks() {
        assert_eq!(
            locales_of("sr_RS.UTF-8@latin"),
            ["sr_RS@latin", "sr_RS", "sr@latin", "sr"]
        );
        assert!(locales_of("C.UTF-8").is_empty());
        assert!(locales_of("").is_empty());
    }

    #[test]
    fn exec_quoting_and_codes() {
        let a = |s| exec_argv(s, Some("zen"), "Zen", "/a/zen.desktop").unwrap();
        assert_eq!(
            a("zen-browser --name zen %u"),
            ["zen-browser", "--name", "zen"]
        );
        assert_eq!(
            a(r#""/opt/my app/run" --x="a b" %F"#),
            ["/opt/my app/run", "--x=a b"]
        );
        assert_eq!(
            a(r#"sh -c "echo \"\$HOME\" 100%%""#),
            ["sh", "-c", "echo \"$HOME\" 100%"]
        );
        assert_eq!(
            a("app %i --title %c %k"),
            ["app", "--icon", "zen", "--title", "Zen", "/a/zen.desktop"]
        );
        assert_eq!(
            exec_argv("app %i", None, "", ""),
            Some(vec!["app".to_string()])
        );
        assert_eq!(exec_argv(r#"app "unterminated"#, None, "", ""), None);
        assert_eq!(exec_argv("  %U ", None, "", ""), None);
    }

    #[test]
    fn string_escapes() {
        let e = Entry::parse("[Desktop Entry]\nComment=a\\sb\\\\c\n");
        assert_eq!(e.get("Comment"), Some("a b\\c"));
    }
}
