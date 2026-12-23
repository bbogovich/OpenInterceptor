//! # The original's news file (`Text/news1.txt`)
//!
//! Plain ASCII text, one article after another:
//!
//! ```text
//! ; a comment line starts with a semicolon
//! @LAUNCH_1
//! @headline=First ship leaves the yard
//! @text=The article, on one line or running on over several.
//! ```
//!
//! An article begins with `@NAME` alone on its line, then has its `@headline=` and `@text=`.
//! The research topics' one-line descriptions (`Text/short1.txt`) are written the same way.
//! The engine reads the file from the player's own copy at run time (`imports:` in a pack's
//! `text/` files), as it does the language file ([`super::langfile`]); its words are never
//! copied into a pack.

/// The articles as `(key, text)` pairs in file order: `NAME.headline` and `NAME.text`.
pub fn parse(bytes: &[u8]) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(bytes);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut name = String::new();
    // Whether the lines that follow go on with the last value.
    let mut open = false;
    for line in text.lines().map(str::trim).filter(|l| !l.starts_with(';')) {
        if let Some(rest) = line.strip_prefix('@') {
            match rest.split_once('=') {
                Some((field, value)) => {
                    open = !name.is_empty() && matches!(field.trim(), "headline" | "text");
                    if open {
                        out.push((format!("{name}.{}", field.trim()), value.trim().to_string()));
                    }
                }
                None => {
                    // (One name in the original's short1.txt ends in a stray comma.)
                    name = rest.trim().trim_end_matches(',').to_string();
                    open = false;
                }
            }
        } else if open && !line.is_empty() {
            // `last_mut` is there: `open` is only set after a push.
            if let Some((_, value)) = out.last_mut() {
                if !value.is_empty() {
                    value.push(' ');
                }
                value.push_str(line);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn articles_have_a_headline_and_a_text() {
        let src = b";comment @NOT\r\n@A_1\r\n@headline=Ship leaves\r\n@text=It left.\r\nIt is gone.\r\n\r\n@B-2,\r\n@other=x\r\nlost\r\n@text=\r\nLater\r\n";
        let got = parse(src);
        let want = [("A_1.headline", "Ship leaves"), ("A_1.text", "It left. It is gone."), ("B-2.text", "Later")];
        assert_eq!(got, want.map(|(k, v)| (k.to_string(), v.to_string())));
        assert!(parse(b"@headline=nobody's\n").is_empty(), "a field before any name belongs to no article");
    }
}
