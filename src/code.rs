/// Only complete, single code blocks can be applied to the browser.
pub fn complete(response: &str) -> Result<String, String> {
    let mut open = false;
    let mut blocks = Vec::new();
    let mut code = String::new();
    for line in response.lines() {
        if line.trim_start().starts_with("```") {
            if open {
                blocks.push(code.trim().to_string());
                code.clear();
            }
            open = !open;
        } else if open {
            code.push_str(line);
            code.push('\n');
        }
    }
    if open {
        return Err("The response ended inside a code block. Nothing was applied.".into());
    }
    if blocks.len() != 1 || blocks[0].is_empty() {
        return Err("Expected exactly one complete, nonempty Strudel code block.".into());
    }
    Ok(blocks.remove(0))
}

/// Expose complete lines from the first code block while tokens arrive.
/// The browser only displays this draft; it is not evaluated until completion.
pub fn draft(response: &str) -> Option<String> {
    let mut open = false;
    let mut code = String::new();
    for line in response.split_inclusive('\n') {
        if !line.ends_with('\n') {
            break;
        }
        if line.trim_start().starts_with("```") {
            if open {
                return Some(code.trim_end().to_string());
            }
            open = true;
        } else if open {
            code.push_str(line);
        }
    }
    if open && !code.is_empty() {
        Some(code)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_applies_incomplete_or_ambiguous_responses() {
        assert!(complete("```js\ns('bd')").is_err());
        assert!(complete("```\n```\n").is_err());
        assert!(complete("```\ns('bd')\n```\n```\ns('hh')\n```").is_err());
        assert_eq!(
            complete("Here it is:\n```js\ns('bd')\n```\nEnjoy."),
            Ok("s('bd')".into())
        );
    }
    #[test]
    fn partial_lines_and_fences_stay_out_of_the_editor() {
        assert_eq!(draft("```js"), None);
        assert_eq!(
            draft("```js\n$: note('é3')\n.gain("),
            Some("$: note('é3')\n".into())
        );
        assert_eq!(
            draft("```js\ns('bd')\n```\nexplanation\n"),
            Some("s('bd')".into())
        );
    }
}
