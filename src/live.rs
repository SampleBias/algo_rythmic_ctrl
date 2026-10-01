use crate::{
    browser::{Browser, Snapshot},
    cli::LiveArgs,
    code,
    groq::GroqClient,
    jev::Jev,
    knowledge::KnowledgeBase,
    prompt,
};
use colored::Colorize;
use rustyline::{error::ReadlineError, DefaultEditor};
use serde_json::json;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{sync::mpsc, time::Instant};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Journal {
    directory: PathBuf,
    revision: usize,
}
impl Journal {
    fn new() -> Result<Self> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        let directory = PathBuf::from(".algo_rythmic_ctrl/sessions")
            .join(format!("{stamp}-{}", std::process::id()));
        fs::create_dir_all(&directory)?;
        Ok(Self {
            directory,
            revision: 0,
        })
    }
    fn record(&mut self, event: &str, state: &Snapshot) -> Result<()> {
        self.revision += 1;
        let filename = format!("{:04}.strudel", self.revision);
        fs::write(self.directory.join(&filename), &state.code)?;
        let record = json!({"event":event,"file":filename,"playing":state.started,"active_code":state.active_code,"url":state.url});
        let mut log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.directory.join("events.jsonl"))?;
        writeln!(log, "{record}")?;
        Ok(())
    }
}

pub async fn run(client: &mut GroqClient, kb: &mut KnowledgeBase, options: LiveArgs) -> Result<()> {
    // Check the requested file before launching anything.
    let initial = options.file.as_ref().map(fs::read_to_string).transpose()?;
    let mut journal = Journal::new()?;
    let mut editor = DefaultEditor::new()?;
    let history_path = PathBuf::from(".algo_rythmic_ctrl/input_history");
    let _ = editor.load_history(&history_path);
    println!(
        "\n  {}  opening Strudel…",
        "ALGO / LIVE".bright_magenta().bold()
    );
    let mut browser = Browser::launch(options.browser.as_ref(), options.headless).await?;
    let result = run_session(
        client,
        kb,
        &options,
        initial,
        &mut browser,
        &mut editor,
        &mut journal,
    )
    .await;
    let _ = editor.save_history(&history_path);
    browser.close().await;
    result
}

async fn run_session(
    client: &mut GroqClient,
    kb: &mut KnowledgeBase,
    options: &LiveArgs,
    initial: Option<String>,
    browser: &mut Browser,
    editor: &mut DefaultEditor,
    journal: &mut Journal,
) -> Result<()> {
    let initial_state = browser.snapshot("status").await?;
    journal.record("Session opened", &initial_state)?;
    let jev = if options.no_jev {
        None
    } else {
        Jev::from_env()
    };
    println!(
        "  {}  {}",
        "Ready · auto-apply".green().bold(),
        client.model.dimmed()
    );
    println!("  Describe the music. Watch the code appear in Strudel.\n  :stop · :play · :undo · :redo · :open <file> · :save [file] · :help");
    println!("  Revisions: {}", journal.directory.display());
    if jev.is_some() {
        println!("  Jev musical focus decisions enabled.");
    }
    if !client.is_configured() {
        println!(
            "  {}",
            "Add GROQ_API_KEY to .env for AI. You can already :open, play, stop, and save."
                .yellow()
        );
    }
    if let Some(code) = initial {
        browser.snapshot("begin").await?;
        let value = browser
            .call(json!({"action":"commit","code":code,"label":"Load startup file"}))
            .await?;
        let state = serde_json::from_value(value)?;
        journal.record("Load startup file", &state)?;
        show_state(&state);
    }
    loop {
        let line = match editor.readline(&format!("{} ", "live ›".bright_magenta().bold())) {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => {
                match browser.snapshot("stop").await {
                    Ok(state) => show_state(&state),
                    Err(e) => eprintln!("  {e}"),
                }
                continue;
            }
            Err(ReadlineError::Eof) => break,
            Err(e) => return Err(e.into()),
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let _ = editor.add_history_entry(line);
        if matches!(line, ":quit" | ":q" | ":exit") {
            break;
        }
        // Explicit transport words never spend a model request.
        let command = line.strip_prefix(':').or({
            if matches!(line, "stop" | "play" | "undo" | "redo") {
                Some(line)
            } else {
                None
            }
        });
        let operation: Result<()> = async {
            if let Some(command) = command {
                let (name, args) = command.split_once(char::is_whitespace).unwrap_or((command, ""));
                let args = args.trim();
                match name {
                    "help" | "h" => help(),
                    "stop" | "play" | "undo" | "redo" | "status" => {
                        let state = browser.snapshot(name).await?;
                        if name != "status" { journal.record(name, &state)?; }
                        show_state(&state);
                    }
                    "code" => println!("{}", browser.snapshot("status").await?.code),
                    "share" => println!("{}", browser.snapshot("status").await?.url),
                    "open" => {
                        if args.is_empty() { return Err("Usage: :open <Strudel file>".into()); }
                        let source = fs::read_to_string(args)?;
                        browser.snapshot("begin").await?;
                        let value = browser.call(json!({"action":"commit","code":source,"label":format!("Open {args}")})).await?;
                        let state: Snapshot = serde_json::from_value(value)?;
                        journal.record(&format!("Open {args}"), &state)?;
                        show_state(&state);
                    }
                    "save" => {
                        let state = browser.snapshot("status").await?;
                        if args.is_empty() {
                            journal.record("Save", &state)?;
                            println!("  Saved {}", journal.directory.join(format!("{:04}.strudel", journal.revision)).display());
                        } else {
                            // A save never silently overwrites an existing composition.
                            let mut file = OpenOptions::new().write(true).create_new(true).open(args)?;
                            file.write_all(state.code.as_bytes())?;
                            println!("  Saved {args}");
                        }
                    }
                    "history" => {
                        println!("{}", fs::read_to_string(journal.directory.join("events.jsonl"))?);
                    }
                    "load" => {
                        kb.load_file(Path::new(args))?;
                        client.set_system_prompt(prompt::build_system_prompt(kb));
                        println!("  Loaded {args} as musical context.");
                    }
                    "set" => { for file in kb.file_list() { println!("  {file}"); } }
                    "clear" => { client.clear_history(); println!("  Conversation cleared. Current browser code will be read on the next request."); }
                    "gen" | "generate" | "update" | "fix" => {
                        let instruction = if name == "fix" && args.is_empty() { "Fix any errors in the current browser code" } else { args };
                        if instruction.is_empty() { return Err("Add a musical direction after the command.".into()); }
                        compose(client, browser, jev.as_ref(), journal, instruction, matches!(name,"gen"|"generate"), !options.no_preview).await?;
                    }
                    _ => return Err(format!("Unknown command :{name}. Use :help.").into()),
                }
            } else {
                compose(client, browser, jev.as_ref(), journal, line, false, !options.no_preview).await?;
            }
            Ok(())
        }.await;
        if let Err(error) = operation {
            // Usually a no-op; clears drafts left by IO/API failures.
            if let Err(recovery) = browser.call(json!({"action":"abort"})).await {
                eprintln!("  Recovery: {recovery}");
            }
            eprintln!("\n  {} {error}", "!".yellow());
        }
    }
    if let Ok(state) = browser.snapshot("status").await {
        journal.record("Session closed", &state)?;
    }
    println!("  Session saved to {}", journal.directory.display());
    Ok(())
}

async fn compose(
    client: &mut GroqClient,
    browser: &mut Browser,
    jev: Option<&Jev>,
    journal: &mut Journal,
    instruction: &str,
    fresh: bool,
    preview: bool,
) -> Result<()> {
    if !client.is_configured() {
        return Err("Set GROQ_API_KEY in .env and restart to compose with AI.".into());
    }
    client.compact_history();
    let original_history = client.history.len();
    let outcome = tokio::select! {
        result = compose_inner(client, browser, jev, journal, instruction, fresh, preview) => result,
        _ = tokio::signal::ctrl_c() => Err("Canceled. Use :stop to stop playback or give another direction.".into()),
    };
    if outcome.is_err() {
        client.history.truncate(original_history);
        browser.call(json!({"action":"abort"})).await?;
    }
    outcome
}

async fn compose_inner(
    client: &mut GroqClient,
    browser: &mut Browser,
    jev: Option<&Jev>,
    journal: &mut Journal,
    instruction: &str,
    fresh: bool,
    preview: bool,
) -> Result<()> {
    let base = browser.snapshot("begin").await?;
    journal.record("Before direction", &base)?;
    println!("  {} {}", "Composing".cyan(), instruction);
    let focus = if let Some(jev) = jev {
        match jev.direction(instruction, &base.code).await {
            Ok(focus) => focus,
            Err(e) => {
                eprintln!("  Jev unavailable ({e}); continuing with your full direction.");
                None
            }
        }
    } else {
        None
    };
    if let Some(ref focus) = focus {
        println!("  Jev: {focus}");
    }
    client.push_user(prompt::build_live_prompt(
        &base.code,
        instruction,
        focus.as_deref(),
        fresh,
    ));
    for attempt in 0..3 {
        if attempt > 0 {
            browser.snapshot("begin").await?;
        }
        let response = stream_candidate(client, browser, preview).await?;
        client.push_assistant(response.clone());
        let candidate = match code::complete(&response) {
            Ok(code) => code,
            Err(error) => {
                browser.call(json!({"action":"abort"})).await?;
                if attempt == 2 {
                    return Err(error.into());
                }
                client.push_user(format!("{error} Return the complete composition in exactly one fenced javascript block."));
                continue;
            }
        };
        println!(
            "\r  {}                              ",
            "Applying in Strudel…".cyan()
        );
        match browser
            .call(json!({"action":"commit", "code":candidate, "label":instruction}))
            .await
        {
            Ok(value) => {
                let state: Snapshot = serde_json::from_value(value)?;
                journal.record(instruction, &state)?;
                show_state(&state);
                return Ok(());
            }
            Err(error) if error.code == "evaluation" && attempt < 2 => {
                println!("  Strudel: {error}\n  Repairing ({}/2)…", attempt + 1);
                client.push_user(format!("Strudel rejected the revision: {}\nThe previous code was restored. Fix the runtime error and return the full revised composition in one code block. Original direction: {}", error.message, instruction));
            }
            Err(error) => return Err(error.into()),
        }
    }
    Err("Could not produce a working revision.".into())
}

async fn stream_candidate(
    client: &GroqClient,
    browser: &mut Browser,
    preview: bool,
) -> Result<String> {
    let (sender, mut receiver) = mpsc::channel(32);
    let stream = client.stream(sender);
    tokio::pin!(stream);
    let mut accumulated = String::new();
    let mut staged = String::new();
    let mut last_preview = Instant::now() - Duration::from_secs(1);
    let mut channel_open = true;
    loop {
        tokio::select! {
            result = &mut stream => return result.map_err(Into::into),
            delta = receiver.recv(), if channel_open => {
                if let Some(delta) = delta {
                    accumulated.push_str(&delta);
                    if preview && last_preview.elapsed() > Duration::from_millis(180) {
                        if let Some(draft) = code::draft(&accumulated) {
                            if draft != staged {
                                browser.call(json!({"action":"stage", "code":draft})).await?;
                                staged = draft;
                            }
                        }
                        print!("\r  Streaming · {} characters", accumulated.chars().count());
                        std::io::stdout().flush()?;
                        last_preview = Instant::now();
                    }
                } else { channel_open = false; }
            }
        }
    }
}

fn show_state(state: &Snapshot) {
    println!(
        "  {} · {} undo / {} redo",
        if state.started {
            "Playing".green().bold()
        } else {
            "Stopped".dimmed()
        },
        state.undo_count,
        state.redo_count
    );
    if let Some(error) = &state.error {
        println!("  Strudel: {error}");
    }
}

fn help() {
    println!("\n  Give a musical direction to update automatically.\n  :gen <direction>      Start a new composition\n  :update <direction>   Evolve the current code\n  :fix                  Repair the browser code\n  :open <file>          Load a file and play it\n  :stop / :play         Control playback\n  :undo / :redo         Move through successful revisions\n  :status / :code       Inspect the browser\n  :save [new file]      Save the current code\n  :share                Print the last evaluated pattern URL\n  :load <file> / :set   Load/list musical references\n  :history              List this session's saved revisions\n  :clear                Clear AI conversation\n  :quit                 Save session and close its browser\n\n  Ctrl+C at the prompt stops playback; during generation it cancels the revision.\n");
}
