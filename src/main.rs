mod cli;
mod groq;
mod knowledge;
mod prompt;
mod repl;
mod validator;

use clap::Parser;
use colored::Colorize;

use cli::{Args, Command};
use groq::GroqClient;
use knowledge::{resolve_set_path, KnowledgeBase};

#[tokio::main]
async fn main() {
    let args = Args::parse();

    // Validate subcommand is purely local -- no API key needed
    if let Some(Command::Validate { ref code }) = args.command {
        let result = validator::check(code);
        if result.is_ok() && result.warnings.is_empty() {
            println!("{}", "OK — code looks valid".green().bold());
        } else {
            result.print_report();
            if !result.is_ok() {
                std::process::exit(1);
            }
        }
        return;
    }

    let _ = dotenvy::dotenv();
    let api_key = match std::env::var("GROQ_API_KEY") {
        Ok(key) if !key.is_empty() => key,
        _ => {
            eprintln!(
                "{} GROQ_API_KEY not set. Add it to .env or export it in your shell.",
                "ERROR:".red().bold()
            );
            std::process::exit(1);
        }
    };

    let mut kb = KnowledgeBase::new();
    if let Some(ref set_path) = args.set {
        let resolved = resolve_set_path(set_path);
        match kb.load_directory(&resolved) {
            Ok(count) => {
                eprintln!(
                    "  {} Loaded {} set file(s) from {}",
                    ">>".green(),
                    count,
                    resolved.display()
                );
            }
            Err(e) => {
                eprintln!(
                    "{} Failed to load set directory '{}': {}",
                    "ERROR:".red().bold(),
                    resolved.display(),
                    e
                );
                std::process::exit(1);
            }
        }
    }

    let mut client = GroqClient::new(api_key, args.model);
    let system_prompt = prompt::build_system_prompt(&kb);
    client.set_system_prompt(system_prompt);

    match args.command {
        Some(cmd) => run_command(cmd, &mut client).await,
        None => {
            if let Err(e) = repl::run(&mut client, &mut kb).await {
                eprintln!("{} {}", "REPL Error:".red().bold(), e);
                std::process::exit(1);
            }
        }
    }
}

async fn run_command(cmd: Command, client: &mut GroqClient) {
    let user_msg = match &cmd {
        Command::Generate { description } => prompt::build_generate_prompt(description),
        Command::Fix { code } => prompt::build_fix_prompt(code),
        Command::Update { code, description } => prompt::build_update_prompt(code, description),
        Command::Validate { code } => {
            let result = validator::check(code);
            if result.is_ok() && result.warnings.is_empty() {
                println!("{}", "OK — code looks valid".green().bold());
            } else {
                result.print_report();
                if !result.is_ok() {
                    std::process::exit(1);
                }
            }
            return;
        }
    };

    client.push_user(user_msg);

    match client.send().await {
        Ok(response) => {
            let code_blocks = extract_code_blocks(&response);
            if let Some(code) = code_blocks.first() {
                let result = validator::check(code);
                if !result.is_ok() {
                    eprintln!(
                        "  {} Validation issues in generated code:",
                        "WARN".yellow().bold()
                    );
                    result.print_report();
                }
            }
            println!("{}", response);
        }
        Err(e) => {
            eprintln!("{} {}", "API Error:".red().bold(), e);
            std::process::exit(1);
        }
    }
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
