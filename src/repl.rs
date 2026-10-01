use colored::Colorize;
use rustyline::error::ReadlineError;
use rustyline::DefaultEditor;
use std::path::Path;

use crate::groq::GroqClient;
use crate::knowledge::KnowledgeBase;
use crate::prompt;
use crate::validator;

const MAX_AUTOFIX_RETRIES: usize = 3;
const HISTORY_FILE: &str = ".algo_rythmic_ctrl_history";

pub async fn run(
    client: &mut GroqClient,
    kb: &mut KnowledgeBase,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rl = DefaultEditor::new()?;

    let history_path = dirs_path();
    let _ = rl.load_history(&history_path);

    print_banner(kb);

    let mut last_code: Option<String> = None;

    loop {
        let prompt_str = build_prompt(kb);
        let readline = rl.readline(&prompt_str);

        match readline {
            Ok(line) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }

                let _ = rl.add_history_entry(trimmed);

                if let Some(cmd) = trimmed.strip_prefix(':') {
                    let handled = handle_command(cmd, client, kb, &mut last_code).await;
                    if handled.is_break() {
                        break;
                    }
                } else {
                    handle_chat(trimmed, client, &mut last_code).await;
                }
            }
            Err(ReadlineError::Interrupted | ReadlineError::Eof) => {
                println!("{}", "\nExiting algo_rythmic_ctrl. Stay loud.".dimmed());
                break;
            }
            Err(err) => {
                eprintln!("{} {}", "Error:".red(), err);
                break;
            }
        }
    }

    let _ = rl.save_history(&history_path);
    Ok(())
}

enum CommandResult {
    Continue,
    Break,
}

impl CommandResult {
    fn is_break(&self) -> bool {
        matches!(self, CommandResult::Break)
    }
}

async fn handle_command(
    cmd: &str,
    client: &mut GroqClient,
    kb: &mut KnowledgeBase,
    last_code: &mut Option<String>,
) -> CommandResult {
    let (name, args) = cmd.split_once(char::is_whitespace).unwrap_or((cmd, ""));
    let args = args.trim();

    match name {
        "gen" | "generate" => {
            if args.is_empty() {
                eprintln!("{}", "Usage: :gen <description>".yellow());
            } else {
                let user_msg = prompt::build_generate_prompt(args);
                send_and_process(client, &user_msg, last_code).await;
            }
        }
        "fix" => {
            let code_to_fix = if args.is_empty() {
                last_code.clone().unwrap_or_default()
            } else {
                args.to_string()
            };
            if code_to_fix.is_empty() {
                eprintln!(
                    "{}",
                    "Usage: :fix <code> (or generate/paste code first)".yellow()
                );
            } else {
                let user_msg = prompt::build_fix_prompt(&code_to_fix);
                send_and_process(client, &user_msg, last_code).await;
            }
        }
        "update" => {
            if args.is_empty() {
                eprintln!("{}", "Usage: :update <description of changes>".yellow());
            } else if let Some(ref code) = last_code {
                let user_msg = prompt::build_update_prompt(code, args);
                send_and_process(client, &user_msg, last_code).await;
            } else {
                eprintln!(
                    "{}",
                    "No code in context. Use :gen first or paste code.".yellow()
                );
            }
        }
        "validate" | "val" => {
            let code_to_check = if args.is_empty() {
                last_code.clone().unwrap_or_default()
            } else {
                args.to_string()
            };
            if code_to_check.is_empty() {
                eprintln!("{}", "Usage: :validate <code>".yellow());
            } else {
                let result = validator::check(&code_to_check);
                if result.is_ok() && result.warnings.is_empty() {
                    println!("{}", "  OK — code looks valid".green().bold());
                } else if result.is_ok() {
                    println!("{}", "  OK with warnings:".yellow().bold());
                    result.print_report();
                } else {
                    println!("{}", "  ERRORS found:".red().bold());
                    result.print_report();
                }
            }
        }
        "load" => {
            if args.is_empty() {
                eprintln!("{}", "Usage: :load <filepath>".yellow());
            } else {
                let path = Path::new(args);
                match kb.load_file(path) {
                    Ok(()) => {
                        println!(
                            "  {} loaded '{}' ({} files total)",
                            "OK".green(),
                            args,
                            kb.file_count()
                        );
                        let sys = prompt::build_system_prompt(kb);
                        client.set_system_prompt(sys);
                    }
                    Err(e) => eprintln!("  {} {}", "ERR".red(), e),
                }
            }
        }
        "set" => {
            let files = kb.file_list();
            if files.is_empty() {
                println!("{}", "  No set files loaded.".dimmed());
            } else {
                println!("  {} set file(s) loaded:", files.len());
                for f in files {
                    println!("    - {}", f);
                }
            }
        }
        "history" | "hist" => {
            if client.history.len() <= 1 {
                println!("{}", "  No conversation history yet.".dimmed());
            } else {
                for msg in &client.history[1..] {
                    let role_label = match msg.role.as_str() {
                        "user" => "YOU".cyan().bold().to_string(),
                        "assistant" => "AI".magenta().bold().to_string(),
                        _ => msg.role.dimmed().to_string(),
                    };
                    let preview = truncate_str(&msg.content, 120);
                    println!("  [{}] {}", role_label, preview);
                }
            }
        }
        "clear" => {
            client.clear_history();
            *last_code = None;
            println!("{}", "  Conversation cleared.".dimmed());
        }
        "help" | "h" => {
            print_help();
        }
        "quit" | "q" | "exit" => {
            println!("{}", "Exiting algo_rythmic_ctrl. Stay loud.".dimmed());
            return CommandResult::Break;
        }
        _ => {
            eprintln!(
                "  {} Unknown command ':{}'  — type :help",
                "?".yellow(),
                name
            );
        }
    }

    CommandResult::Continue
}

async fn handle_chat(input: &str, client: &mut GroqClient, last_code: &mut Option<String>) {
    send_and_process(client, input, last_code).await;
}

async fn send_and_process(client: &mut GroqClient, user_msg: &str, last_code: &mut Option<String>) {
    client.push_user(user_msg.to_string());

    print!("{}", "  thinking...".dimmed());

    match client.send().await {
        Ok(response) => {
            print!("\r              \r");
            client.push_assistant(response.clone());

            let code_blocks = extract_code_blocks(&response);

            if let Some(code) = code_blocks.first() {
                let result = validator::check(code);
                if result.is_ok() {
                    print_response_with_highlighted_code(&response);
                    *last_code = Some(code.clone());
                } else {
                    println!(
                        "  {} Validation issues found, auto-fixing...",
                        "!".yellow().bold()
                    );
                    result.print_report();

                    let fixed = autofix_loop(client, code, &result, last_code).await;
                    if !fixed {
                        println!(
                            "  {} Could not fully auto-fix. Showing best attempt:",
                            "WARN".yellow().bold()
                        );
                        print_response_with_highlighted_code(&response);
                        *last_code = Some(code.clone());
                    }
                }
            } else {
                print_response(&response);
            }
        }
        Err(e) => {
            print!("\r              \r");
            eprintln!("  {} {}", "API Error:".red().bold(), e);
        }
    }
}

async fn autofix_loop(
    client: &mut GroqClient,
    original_code: &str,
    initial_result: &validator::ValidationResult,
    last_code: &mut Option<String>,
) -> bool {
    let mut current_code = original_code.to_string();
    let mut issues: Vec<String> = initial_result
        .errors
        .iter()
        .chain(initial_result.warnings.iter())
        .cloned()
        .collect();

    for attempt in 0..MAX_AUTOFIX_RETRIES {
        let fix_prompt = prompt::build_autofix_prompt(&current_code, &issues);
        client.push_user(fix_prompt);

        match client.send().await {
            Ok(response) => {
                client.push_assistant(response.clone());
                if let Some(fixed_code) = extract_code_blocks(&response).into_iter().next() {
                    let result = validator::check(&fixed_code);
                    if result.is_ok() {
                        println!(
                            "  {} Fixed after {} attempt(s):",
                            "OK".green().bold(),
                            attempt + 1
                        );
                        print_response_with_highlighted_code(&response);
                        *last_code = Some(fixed_code);
                        return true;
                    }
                    current_code = fixed_code;
                    issues = result
                        .errors
                        .iter()
                        .chain(result.warnings.iter())
                        .cloned()
                        .collect();
                } else {
                    break;
                }
            }
            Err(e) => {
                eprintln!("  {} autofix API call failed: {}", "ERR".red(), e);
                break;
            }
        }
    }

    false
}

fn extract_code_blocks(text: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut in_block = false;
    let mut current = String::new();

    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            if in_block {
                blocks.push(current.trim().to_string());
                current.clear();
                in_block = false;
            } else {
                in_block = true;
            }
        } else if in_block {
            current.push_str(line);
            current.push('\n');
        }
    }

    blocks
}

fn print_response(text: &str) {
    println!();
    for line in text.lines() {
        println!("  {}", line);
    }
    println!();
}

fn print_response_with_highlighted_code(text: &str) {
    println!();
    let mut in_block = false;

    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            if in_block {
                println!(
                    "  {}",
                    "└──────────────────────────────────────┘".green().dimmed()
                );
                in_block = false;
            } else {
                println!(
                    "  {}",
                    "┌──────────── strudel.cc ─────────────┐".green().dimmed()
                );
                in_block = true;
            }
        } else if in_block {
            println!("  {}", line.bright_green());
        } else {
            println!("  {}", line.dimmed());
        }
    }
    println!();
}

fn build_prompt(kb: &KnowledgeBase) -> String {
    let count = kb.file_count();
    if count > 0 {
        format!(
            "{} {} ",
            "algo".bright_magenta(),
            format!("[{} files]>", count).dimmed()
        )
    } else {
        format!("{} ", "algo>".bright_magenta())
    }
}

fn print_banner(kb: &KnowledgeBase) {
    println!();
    println!(
        "  {}",
        "╔═══════════════════════════════════════════╗".bright_magenta()
    );
    println!(
        "  {}",
        "║       algo_rythmic_ctrl v0.2.0            ║".bright_magenta()
    );
    println!(
        "  {}",
        "║   live coding assistant for strudel.cc    ║".bright_magenta()
    );
    println!(
        "  {}",
        "╚═══════════════════════════════════════════╝".bright_magenta()
    );
    println!();
    let count = kb.file_count();
    if count > 0 {
        println!("  {} {} set file(s) loaded", ">>".green(), count);
    }
    println!(
        "  {} Type {} for commands, or just type to chat",
        ">>".green(),
        ":help".bright_white().bold()
    );
    println!();
}

fn print_help() {
    println!();
    println!("  {}", "COMMANDS".bright_white().bold());
    println!(
        "  {}  {}",
        ":gen <desc>".bright_cyan(),
        "Generate a new pattern".dimmed()
    );
    println!(
        "  {}     {}",
        ":fix [code]".bright_cyan(),
        "Fix broken code (uses last code if omitted)".dimmed()
    );
    println!(
        "  {}  {}",
        ":update <desc>".bright_cyan(),
        "Update last code with changes".dimmed()
    );
    println!(
        "  {}  {}",
        ":validate [code]".bright_cyan(),
        "Check syntax locally".dimmed()
    );
    println!(
        "  {}   {}",
        ":load <file>".bright_cyan(),
        "Add a file to the knowledge base".dimmed()
    );
    println!(
        "  {}          {}",
        ":set".bright_cyan(),
        "List loaded set files".dimmed()
    );
    println!(
        "  {}      {}",
        ":history".bright_cyan(),
        "Show conversation history".dimmed()
    );
    println!(
        "  {}        {}",
        ":clear".bright_cyan(),
        "Reset conversation".dimmed()
    );
    println!("  {}    {}", ":quit / :q".bright_cyan(), "Exit".dimmed());
    println!();
    println!(
        "  {} {}",
        "TIP:".yellow().bold(),
        "Bare text (no :) sends a freeform message to the AI.".dimmed()
    );
    println!();
}

fn truncate_str(s: &str, max: usize) -> String {
    let first_line = s.lines().next().unwrap_or(s);
    if first_line.len() <= max {
        first_line.to_string()
    } else {
        format!("{}...", first_line.chars().take(max).collect::<String>())
    }
}

fn dirs_path() -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let mut p = std::path::PathBuf::from(home);
        p.push(HISTORY_FILE);
        p.to_string_lossy().into_owned()
    } else {
        HISTORY_FILE.to_string()
    }
}
