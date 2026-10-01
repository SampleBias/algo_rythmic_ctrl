use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "algo_rythmic_ctrl",
    about = "Live coding assistant for strudel.cc algorave performances",
    version
)]
pub struct Args {
    /// Path to a directory of set files to load as knowledge base
    #[arg(long, short = 's', global = true)]
    pub set: Option<PathBuf>,

    /// Groq model to use
    #[arg(
        long,
        env = "GROQ_MODEL",
        default_value = "openai/gpt-oss-120b",
        global = true
    )]
    pub model: String,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Open a Strudel window and automatically apply musical directions (default)
    Live(LiveArgs),

    /// Original text-only interactive assistant
    Chat,

    /// Generate a new strudel.cc pattern from a description
    Generate {
        /// Natural language description of the pattern
        description: String,
    },

    /// Validate strudel.cc code syntax
    Validate {
        /// The strudel.cc code to validate
        code: String,
    },

    /// Fix broken strudel.cc code
    Fix {
        /// The broken strudel.cc code
        code: String,
    },

    /// Update existing strudel.cc code with a change description
    Update {
        /// The existing strudel.cc code to modify
        #[arg(long)]
        code: String,

        /// Description of the changes to make
        description: String,
    },
}

#[derive(clap::Args, Default)]
pub struct LiveArgs {
    /// Load and play a Strudel file immediately
    #[arg(long, short = 'f')]
    pub file: Option<PathBuf>,

    /// Chromium/Chrome executable (otherwise use Playwright or detected Chromium)
    #[arg(long, env = "ALGO_BROWSER_EXECUTABLE")]
    pub browser: Option<PathBuf>,

    /// Disable code previews while the model is streaming
    #[arg(long)]
    pub no_preview: bool,

    /// Disable optional Jev musical focus decisions
    #[arg(long)]
    pub no_jev: bool,

    /// Run a muted browser without a window, for integration checks
    #[arg(long, hide = true)]
    pub headless: bool,
}
