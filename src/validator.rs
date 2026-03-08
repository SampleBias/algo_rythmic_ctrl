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
    "note", "n", "s", "sound", "bank", "freq", "midinote",
    "gain", "velocity", "amp", "pan", "orbit", "channel",
    "lpf", "hpf", "bpf", "cutoff", "resonance", "vowel",
    "delay", "delaytime", "delayfeedback", "room", "size", "roomsize",
    "speed", "begin", "end", "loop", "loopBegin", "loopEnd", "cut",
    "attack", "decay", "sustain", "release", "adsr",
    "crush", "coarse", "shape", "distort",
    "fast", "slow", "rev", "reverse", "palindrome",
    "every", "when", "while", "firstOf", "lastOf",
    "jux", "juxBy", "sometimes", "often", "rarely", "almostNever", "almostAlways",
    "stack", "cat", "sequence", "fastcat", "slowcat", "randcat", "timecat",
    "struct", "mask", "euclid", "euclidLegato",
    "off", "add", "sub", "mul", "div", "mod", "range",
    "ply", "striate", "chop", "slice", "splice",
    "degradeBy", "degrade", "undegrade",
    "legato", "clip", "color", "cpm", "samples",
    "scale", "scaleTranspose", "transpose",
    "press", "pressBy", "hurry",
    "chunk", "chunksOf",
    "layer", "superimpose", "inhabit",
    "pianoroll", "scope", "meter",
    "iter", "repeat",
    "ribbon",
    "setcps", "cps",
    "silence",
    "squiz", "waveloss",
    "stut", "echo",
    "log",
];

pub fn check(code: &str) -> ValidationResult {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    check_balanced_delimiters(code, &mut errors);
    check_string_quotes(code, &mut errors);
    check_chaining(code, &mut warnings);
    check_known_functions(code, &mut warnings);
    check_mini_notation(code, &mut errors);
    check_repl_compat(code, &mut errors);

    ValidationResult { errors, warnings }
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
    if code.trim_end().ends_with('.') {
        warnings.push("Code ends with a trailing dot — incomplete chain?".into());
    }
    if code.contains(".()") {
        warnings.push("Found '.()' — empty method call in chain".into());
    }
}

fn check_known_functions(code: &str, warnings: &mut Vec<String>) {
    let call_names: Vec<&str> = extract_function_calls(code);
    for name in call_names {
        if !KNOWN_FUNCTIONS.contains(&name) && !name.starts_with('$') {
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
                && (bytes[start] as char).is_alphanumeric()
                || (bytes[start] as char) == '_'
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
                    && name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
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
    for line in code.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("let ")
            || trimmed.starts_with("const ")
            || trimmed.starts_with("var ")
        {
            errors.push(format!(
                "Variable declaration '{}' — strudel REPL needs a single expression, not statements",
                truncate(trimmed, 40)
            ));
        }
    }

    let has_assignment = code.lines().any(|line| {
        let t = line.trim();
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
                && lhs.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
            {
                return true;
            }
        }
        false
    });

    if has_assignment {
        errors.push(
            "Variable assignment found — strudel REPL needs a single expression, use stack() to combine patterns inline".into()
        );
    }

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
            ';' => {
                errors.push(
                    "Semicolon found — strudel REPL expects one continuous expression, not multiple statements".into()
                );
                return;
            }
            _ => {}
        }
        prev = ch;
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_code_passes() {
        let r = check(r#"note("c3 eb3 g3").s("sawtooth").lpf(800)"#);
        assert!(r.is_ok());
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
    fn rejects_semicolons() {
        let r = check(r#"s("808").note("c2"); s("piano").note("e3")"#);
        assert!(!r.is_ok());
    }

    #[test]
    fn allows_arrow_functions() {
        let r = check(r#"s("bd sd").every(3, x => x.fast(2))"#);
        assert!(r.is_ok());
    }
}
