//! What cargo says of a build. `pace` takes this file as its own.

use std::path::PathBuf;

/// The binary that cargo's messages, in JSON, say it made.
pub fn executable(messages: &str) -> Option<PathBuf> {
    let (_, from) = messages.split_once(r#""executable":""#)?;
    let mut path = String::new();
    let mut chars = from.chars();
    loop {
        match chars.next()? {
            '"' => return Some(path.into()),
            // A path has a quote or a backslash to escape, and nothing else worth the trouble.
            '\\' => path.push(chars.next()?),
            c => path.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_binary_is_where_cargo_says() {
        let messages = r#"{"executable":null}
{"reason":"compiler-artifact","executable":"C:\\a \"b\"\\d.exe","fresh":true}"#;
        assert_eq!(executable(messages), Some(PathBuf::from(r#"C:\a "b"\d.exe"#)));
        assert_eq!(executable("{}"), None);
    }
}
