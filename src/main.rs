use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "testx", version, about = "AI QA agent. Plain English tests. $0.001 per run.")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a test described in natural language
    Run {
        /// Test description: "go to myapp.com, click login, enter user@test.com"
        description: Option<String>,

        /// Path to a test file (.txt/.yaml)
        #[arg(short, long)]
        file: Option<String>,

        /// Starting URL (prepended as "go to <url>" step)
        #[arg(short, long)]
        url: Option<String>,

        /// Inference provider: openrouter (default) or ollama
        #[arg(short, long)]
        provider: Option<String>,

        /// Run browser in headed mode (visible window)
        #[arg(long)]
        headed: bool,
    },
    /// Manage the action cache
    Cache {
        #[command(subcommand)]
        action: CacheAction,
    },
}

#[derive(Subcommand)]
enum CacheAction {
    /// Show cache statistics
    Stats,
    /// Clear cache entries
    Clear {
        /// Clear only entries matching this test name
        #[arg(long)]
        test: Option<String>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "testx=info".into()),
        )
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Run {
            description,
            file,
            url,
            provider,
            headed,
        } => {
            let cfg = testx::config::Config::load(provider.as_deref(), headed)?;

            let mut steps = match (description, file) {
                (Some(desc), _) => testx::runner::parse_inline_steps(&desc),
                (_, Some(path)) => testx::runner::parse_test_file(&path)?,
                _ => anyhow::bail!("Provide a test description or use -f <file>"),
            };

            // Prepend URL as first step if provided
            if let Some(url) = url {
                steps.insert(0, format!("go to {url}"));
            }

            testx::runner::execute(&cfg, &steps).await?;
        }
        Commands::Cache { action } => {
            let cfg = testx::config::Config::load(Some("ollama"), false)?;
            match action {
                CacheAction::Stats => testx::cache::print_stats(&cfg)?,
                CacheAction::Clear { test } => testx::cache::clear(&cfg, test.as_deref())?,
            }
        }
    }

    Ok(())
}
