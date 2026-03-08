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
    #[arg(long, default_value = "groq/compound", global = true)]
    pub model: String,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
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
