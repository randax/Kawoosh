use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};

mod output;
mod run;
mod validate;

#[derive(Parser)]
#[command(name = "kawoosh", version, about = "Lightweight API testing tool")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Execute a request or collection
    Run {
        /// Path to a request file or collection directory
        path: String,
        /// Environment to use
        #[arg(short, long)]
        env: Option<String>,
        /// Continue running after assertion failures
        #[arg(long)]
        continue_on_error: bool,
    },
    /// Validate workspace files for errors
    Validate {
        /// Path to workspace root (defaults to current directory)
        #[arg(short, long)]
        path: Option<String>,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    let exit_code = match cli.command {
        Commands::Run {
            path,
            env,
            continue_on_error,
        } => run::execute(&path, env.as_deref(), continue_on_error).await,
        Commands::Validate { path } => validate::execute(path.as_deref()),
    };

    std::process::exit(exit_code);
}

pub fn find_workspace_root(start: &Path) -> Option<PathBuf> {
    let abs = if start.is_absolute() {
        start.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(start)
    };

    let mut dir = if abs.is_file() {
        abs.parent()?.to_path_buf()
    } else {
        abs.clone()
    };

    loop {
        if dir.join("kawoosh.yaml").exists() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}
