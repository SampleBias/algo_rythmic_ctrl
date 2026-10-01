use colored::Colorize;

#[derive(Debug)]
pub struct ValidationResult {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl ValidationResult {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn print_report(&self) {
        for e in &self.errors {
            eprintln!("  {} {}", "ERR".red().bold(), e);
        }
        for w in &self.warnings {
            eprintln!("  {} {}", "WARN".yellow().bold(), w);
        }
    }
}

const KNOWN_FUNCTIONS: &[&str] = &[
    // Sound & pitch
    "note",
    "n",
    "s",
    "sound",
    "bank",
    "freq",
    "midinote",
    "gain",
    "velocity",
    "amp",
    "pan",
    "orbit",
    "channel",
    // Filters & effects
    "lpf",
    "hpf",
    "bpf",
    "cutoff",
    "resonance",
    "vowel",
    "lpenv",
    "lps",
    "lpd",
    "delay",
    "delaytime",
    "delayfeedback",
    "room",
    "size",
    "roomsize",
    "speed",
    "begin",
    "end",
    "loop",
    "loopAt",
    "loopBegin",
    "loopEnd",
    "cut",
    "attack",
    "decay",
    "sustain",
    "release",
    "adsr",
    "crush",
    "coarse",
    "shape",
    "distort",
    "fm",
    // Time & rhythm
    "fast",
    "slow",
    "rev",
    "reverse",
    "palindrome",
    "hurry",
    "ply",
    "iter",
    "chunk",
    "chunksOf",
    "press",
    "pressBy",
    // Pattern transforms
    "every",
    "when",
    "while",
    "firstOf",
    "lastOf",
    "jux",
    "juxBy",
    "sometimes",
    "often",
    "rarely",
    "almostNever",
    "almostAlways",
    "sometimesBy",
    "stack",
    "cat",
    "seq",
    "sequence",
    "fastcat",
    "slowcat",
    "randcat",
    "timecat",
    "stepcat",
    "arrange",
    "polymeter",
    "polymeterSteps",
    "struct",
    "mask",
    "euclid",
    "euclidLegato",
    "off",
    "add",
    "sub",
    "mul",
    "div",
    "mod",
    "range",
    "striate",
    "chop",
    "slice",
    "splice",
    "fit",
    "degradeBy",
    "degrade",
    "undegrade",
    "superimpose",
    "layer",
    "inhabit",
    "legato",
    "clip",
    "color",
    "cpm",
    "samples",
    "scale",
    "scaleTranspose",
    "transpose",
    // Visualization
    "pianoroll",
    "scope",
    "meter",
    "_pianoroll",
    "_scope",
    "_meter",
    // Misc
    "repeat",
    "ribbon",
    "setcps",
    "cps",
    "setcpm",
    "setCpm",
    "silence",
    "run",
    "binary",
    "binaryN",
    "squiz",
    "waveloss",
    "stut",
    "echo",
    "log",
    "register",
    // Sidechain / duck
    "duck",
    "duckdepth",
    "duckattack",
    // Samples
    "loopAt",
];

pub fn check(code: &str) -> ValidationResult {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let cleaned = strip_comments(code);

    check_balanced_delimiters(&cleaned, &mut errors);
    check_string_quotes(&cleaned, &mut errors);
    check_chaining(&cleaned, &mut warnings);
    check_known_functions(&cleaned, &mut warnings);
    check_mini_notation(&cleaned, &mut errors);
    check_repl_compat(&cleaned, &mut errors);

    ValidationResult { errors, warnings }
}

/// Strip `//` line comments outside of strings so they don't interfere with checks.
fn strip_comments(code: &str) -> String {
    let mut result = String::with_capacity(code.len());
    for line in code.lines() {
        let cleaned = strip_line_comment(line);
        result.push_str(cleaned);
        result.push('\n');
    }
    result
}

fn strip_line_comment(line: &str) -> &str {
    let mut in_string = false;
    let mut string_char = '"';
    let mut prev = '\0';
    let bytes = line.as_bytes();

    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if in_string {
            if ch == string_char && prev != '\\' {
                in_string = false;
            }
        } else if ch == '"' || ch == '\'' {
            in_string = true;
            string_char = ch;
        } else if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return &line[..i];
        }
        prev = ch;
        i += 1;
    }
    line
}

fn check_balanced_delimiters(code: &str, errors: &mut Vec<String>) {
    let mut parens = 0i32;
    let mut brackets = 0i32;
    let mut braces = 0i32;
    let mut in_string = false;
    let mut string_char = '"';
    let mut prev = '\0';

    for ch in code.chars() {
        if in_string {
            if ch == string_char && prev != '\\' {
                in_string = false;
            }
            prev = ch;
            continue;
        }

        match ch {
            '"' | '\'' => {
                in_string = true;
                string_char = ch;
            }
            '(' => parens += 1,
            ')' => parens -= 1,
            '[' => brackets += 1,
            ']' => brackets -= 1,
            '{' => braces += 1,
            '}' => braces -= 1,
            _ => {}
        }

        if parens < 0 {
            errors.push("Extra closing parenthesis ')'".into());
            parens = 0;
        }
        if brackets < 0 {
            errors.push("Extra closing bracket ']'".into());
            brackets = 0;
        }
        if braces < 0 {
            errors.push("Extra closing brace '}'".into());
            braces = 0;
        }

        prev = ch;
    }

    if parens > 0 {
        errors.push(format!("{} unclosed parenthesis/parentheses '('", parens));
    }
    if brackets > 0 {
        errors.push(format!("{} unclosed bracket(s) '['", brackets));
    }
    if braces > 0 {
        errors.push(format!("{} unclosed brace(s) '{{'", braces));
    }
}

fn check_string_quotes(code: &str, errors: &mut Vec<String>) {
    let double_count = code.chars().filter(|&c| c == '"').count();
    if double_count % 2 != 0 {
        errors.push("Unmatched double quote '\"'".into());
    }
}

fn check_chaining(code: &str, warnings: &mut Vec<String>) {
    if code.contains("..") {
        warnings.push("Found '..' which may be a double-dot typo in method chain".into());
    }
    let last_code_line = code.lines().rev().find(|l| !l.trim().is_empty());
    if let Some(line) = last_code_line {
        if line.trim_end().ends_with('.') {
            warnings.push("Code ends with a trailing dot — incomplete chain?".into());
        }
    }
    if code.contains(".()") {
        warnings.push("Found '.()' — empty method call in chain".into());
    }
}

fn check_known_functions(code: &str, warnings: &mut Vec<String>) {
    let call_names: Vec<&str> = extract_function_calls(code);
    for name in call_names {
        if !KNOWN_FUNCTIONS.contains(&name) && !name.starts_with('$') && !name.starts_with('_') {
            warnings.push(format!(
                "Unknown function '{}' — not in strudel.cc whitelist",
                name
            ));
        }
    }
}

fn extract_function_calls(code: &str) -> Vec<&str> {
    let mut results = Vec::new();
    let mut in_string = false;
    let mut string_char = '"';
    let mut prev = '\0';
    let bytes = code.as_bytes();

    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i] as char;

        if in_string {
            if ch == string_char && prev != '\\' {
                in_string = false;
            }
            prev = ch;
            i += 1;
            continue;
        }

        if ch == '"' || ch == '\'' {
            in_string = true;
            string_char = ch;
            prev = ch;
            i += 1;
            continue;
        }

        if ch == '(' && i > 0 {
            let end = i;
            let mut start = i - 1;
            while start > 0
                && ((bytes[start] as char).is_alphanumeric() || (bytes[start] as char) == '_')
            {
                if start == 0 {
                    break;
                }
                start -= 1;
            }
            if !(bytes[start] as char).is_alphanumeric() && (bytes[start] as char) != '_' {
                start += 1;
            }
            if start < end {
                let name = &code[start..end];
                if !name.is_empty()
                    && name.chars().all(|c| c.is_alphanumeric() || c == '_')
                    && name
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_alphabetic() || c == '_')
                {
                    results.push(name);
                }
            }
        }

        prev = ch;
        i += 1;
    }

    results
}

fn check_mini_notation(code: &str, errors: &mut Vec<String>) {
    let mut in_outer_string = false;
    let mut outer_char = '"';
    let mut prev = '\0';
    let mut current_string = String::new();

    for ch in code.chars() {
        if in_outer_string {
            if ch == outer_char && prev != '\\' {
                in_outer_string = false;
                validate_mini_notation_content(&current_string, errors);
                current_string.clear();
            } else {
                current_string.push(ch);
            }
            prev = ch;
            continue;
        }

        if ch == '"' {
            in_outer_string = true;
            outer_char = '"';
            current_string.clear();
        }

        prev = ch;
    }
}

fn validate_mini_notation_content(content: &str, errors: &mut Vec<String>) {
    let mut brackets = 0i32;
    let mut angles = 0i32;

    for ch in content.chars() {
        match ch {
            '[' => brackets += 1,
            ']' => brackets -= 1,
            '<' => angles += 1,
            '>' => angles -= 1,
            _ => {}
        }
        if brackets < 0 {
            errors.push(format!(
                "Mini-notation: extra ']' in \"{}\"",
                truncate(content, 30)
            ));
            return;
        }
        if angles < 0 {
            errors.push(format!(
                "Mini-notation: extra '>' in \"{}\"",
                truncate(content, 30)
            ));
            return;
        }
    }

    if brackets > 0 {
        errors.push(format!(
            "Mini-notation: unclosed '[' in \"{}\"",
            truncate(content, 30)
        ));
    }
    if angles > 0 {
        errors.push(format!(
            "Mini-notation: unclosed '<' in \"{}\"",
            truncate(content, 30)
        ));
    }
}

fn check_repl_compat(code: &str, errors: &mut Vec<String>) {
    let uses_pattern_slots = code.lines().any(|l| l.trim().starts_with("$:"));

    for line in code.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("let ")
            || trimmed.starts_with("const ")
            || trimmed.starts_with("var ")
        {
            errors.push(format!(
                "Variable declaration '{}' — use `$:` pattern slots or `stack()` instead",
                truncate(trimmed, 40)
            ));
        }
    }

    if !uses_pattern_slots {
        let has_bare_assignment = code.lines().any(|line| {
            let t = line.trim();
            if t.starts_with("$:") || t.starts_with("//") || t.is_empty() {
                return false;
            }
            if let Some(eq_pos) = t.find('=') {
                if eq_pos == 0 {
                    return false;
                }
                let before = t[..eq_pos].trim_end();
                let after_char = t.as_bytes().get(eq_pos + 1).map(|&b| b as char);
                if after_char == Some('=') || after_char == Some('>') {
                    return false;
                }
                if before.ends_with('!') || before.ends_with('<') || before.ends_with('>') {
                    return false;
                }
                let lhs = before.trim();
                if !lhs.is_empty()
                    && lhs.chars().all(|c| c.is_alphanumeric() || c == '_')
                    && lhs
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_alphabetic() || c == '_')
                {
                    return true;
                }
            }
            false
        });

        if has_bare_assignment {
            errors.push(
                "Variable assignment found — use `$:` pattern slots or `stack()` instead".into(),
            );
        }
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", s.chars().take(max).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_single_expression() {
        let r = check(r#"note("c3 eb3 g3").s("sawtooth").lpf(800)"#);
        assert!(r.is_ok());
    }

    #[test]
    fn valid_stack_expression() {
        let r = check(r#"stack(s("bd!4").gain(0.8), s("~ cp ~ cp").gain(0.4))"#);
        assert!(r.is_ok());
    }

    #[test]
    fn valid_pattern_slots() {
        let code = r#"$: s("bd!4").gain(0.8)
$: s("~ cp ~ cp").gain(0.4)
$: s("hh*8").gain("0.3 0.6 0.4 0.7")"#;
        let r = check(code);
        assert!(r.is_ok(), "errors: {:?}", r.errors);
    }

    #[test]
    fn valid_pattern_slots_with_comments() {
        let code = r#"// kick pattern
$: s("bd!4").gain(0.8)
// snare
$: s("~ cp ~ cp").gain(0.4)"#;
        let r = check(code);
        assert!(r.is_ok(), "errors: {:?}", r.errors);
    }

    #[test]
    fn valid_setcpm_with_pattern_slots() {
        let code = r#"setcpm(140/4)
$: s("bd!4")
$: s("~ cp ~ cp")"#;
        let r = check(code);
        assert!(r.is_ok(), "errors: {:?}", r.errors);
    }

    #[test]
    fn unbalanced_parens_detected() {
        let r = check(r#"note("c3 eb3 g3".s("sawtooth")"#);
        assert!(!r.is_ok());
    }

    #[test]
    fn mini_notation_brackets() {
        let r = check(r#"note("[c3 e3 g3")"#);
        assert!(!r.is_ok());
    }

    #[test]
    fn trailing_dot_warns() {
        let r = check(r#"note("c3").s("piano")."#);
        assert!(!r.warnings.is_empty());
    }

    #[test]
    fn rejects_variable_assignment() {
        let r = check(r#"kick = s("808").note("c2")"#);
        assert!(!r.is_ok());
    }

    #[test]
    fn rejects_let_declaration() {
        let r = check(r#"let kick = s("808").note("c2")"#);
        assert!(!r.is_ok());
    }

    #[test]
    fn allows_arrow_functions() {
        let r = check(r#"s("bd sd").every(3, x => x.fast(2))"#);
        assert!(r.is_ok());
    }

    #[test]
    fn allows_arrow_in_off() {
        let r = check(r#"n("0 1 2 3").off(1/8, x => x.add(7))"#);
        assert!(r.is_ok());
    }

    #[test]
    fn valid_switch_angel_style() {
        let code = r#"setcpm(136/4)
// main melody
$: n("<0 4 0 9 7>*16").scale("g:minor")
  .octave(3).s("sawtooth")
// kick
$: s("bd!4")"#;
        let r = check(code);
        assert!(r.is_ok(), "errors: {:?}", r.errors);
    }
}
