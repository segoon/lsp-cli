use std::path::PathBuf;
use std::time::Duration;

use clap::{Args, CommandFactory, Parser, Subcommand, ValueHint};
use clap_complete::Shell;

use crate::config::parse_timeout;
use crate::error::{Error, Result};

const HELP_LANG: &str = "Select this language.";
const HELP_LSP: &str = "Use a specific configured LSP server.";
const HELP_DOWNLOAD: &str = "Download LSP server if not found in PATH.";
const HELP_NO_DOWNLOAD: &str = "Do not install missing servers automatically.";
const HELP_JSON: &str = "Print results as JSON.";
const HELP_NO_JSON: &str = "Print human-readable output instead of JSON.";
const HELP_DEBUG: &str = "Print verbose debug logs to stderr.";
const HELP_NO_DEBUG: &str = "Disable verbose debug logs.";
const HELP_TIMEOUT: &str =
    "Per-request LSP timeout. Plain numbers are seconds; values ending in `ms` are milliseconds.";
const HELP_LIMIT: &str = "Maximum number of results to print. Mainly usable for code agents.";
const HELP_WAIT_FOR_INDEX: &str =
    "Wait for background indexing before sending the workspace query.";
const HELP_DETACH: &str = "Use a background daemon socket when available, starting one if needed.";
const HELP_NO_DETACH: &str =
    "Talk to the server in this process instead of using a background daemon.";
const HELP_FILES_WITH_MATCHES: &str = "Print only file paths that contain matches.";

#[derive(Debug, Parser)]
#[command(
    name = "lsp-cli",
    about = "Query language servers from the command line"
)]
struct RawCli {
    #[command(subcommand)]
    command: RawCommand,
}

#[derive(Debug, Eq, PartialEq, Subcommand)]
pub(crate) enum RawCommand {
    #[command(about = "List canonical top-level subcommands")]
    Commands(RawCommandsArgs),
    #[command(about = "Start a background daemon for the selected workspace and server")]
    Daemon(RawDaemonArgs),
    #[command(about = "Stop the matching background daemon (same cmdline and cwd)")]
    Stop(RawStopArgs),
    #[command(about = "Stop every active lsp-cli daemon (any cmdline, any cwd)")]
    StopAll(RawStopAllArgs),
    #[command(about = "List known languages")]
    Languages(RawLanguagesArgs),
    #[command(about = "List known LSP servers")]
    Servers(RawServersArgs),
    #[command(about = "Show the selected server's advertised capabilities")]
    ServerCapabilities(RawServerCapabilitiesArgs),
    #[command(about = "Detect runnable language servers for a path")]
    Detect(RawDetectArgs),
    #[command(alias = "diag", about = "Print workspace diagnostics")]
    Diagnostics(RawDiagnosticsArgs),
    #[command(alias = "fmt", about = "Format a file")]
    Format(RawFormatArgs),
    #[command(about = "Print a file with LSP highlighting in terminals; honor NO_COLOR")]
    Cat(RawCatArgs),
    #[command(about = "Search workspace symbols (regex syntax is server-dependent)")]
    Grep(RawGrepArgs),
    #[command(about = "List symbols from a file or workspace")]
    ListSymbols(RawListSymbolsArgs),
    #[command(about = "List functions, methods, constructors, and operators")]
    ListFunctions(RawListFunctionsArgs),
    #[command(about = "List files that match the selected workspace filters")]
    ListFiles(RawListFilesArgs),
    #[command(
        alias = "ref",
        about = "Find references by symbol name or source position"
    )]
    References(RawNavigationArgs),
    #[command(about = "Find callers by symbol name or source position")]
    Callers(RawNavigationArgs),
    #[command(about = "Find callees by symbol name or source position")]
    Callees(RawNavigationArgs),
    #[command(about = "Find definitions by symbol name or source position")]
    Definition(RawFullNavigationArgs),
    #[command(about = "Find declarations by symbol name or source position")]
    Declaration(RawFullNavigationArgs),
    #[command(about = "Find implementations by symbol name or source position")]
    Implementation(RawFullNavigationArgs),
    #[command(about = "Find type definitions by symbol name or source position")]
    TypeDefinition(RawFullNavigationArgs),
    #[command(about = "Wait for confirmed or configured best-effort workspace indexing")]
    BuildIndex(RawBuildIndexArgs),
    #[command(about = "Force update langages/servers database")]
    Update(RawUpdateArgs),
    #[command(about = "Generate a shell completion script, write it to stdout")]
    Completion(CompletionArgs),
    #[command(about = "Generate a generic Markdown skill file for code agents")]
    AgentSkill(AgentSkillArgs),
    #[command(about = "Replace lsp-cli with the selected language server process")]
    Run(RawRunArgs),
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawCommandsArgs {}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawLangLspArgs {
    #[arg(long, help = HELP_LANG)]
    pub(crate) lang: Option<String>,
    #[arg(long, help = HELP_LSP)]
    pub(crate) lsp: Option<String>,
}

#[derive(Clone, Copy, Debug, Args, Eq, PartialEq)]
pub(crate) struct RawDownloadArgs {
    #[arg(long, conflicts_with = "no_download", help = HELP_DOWNLOAD)]
    pub(crate) download: bool,
    #[arg(long = "no-download", conflicts_with = "download", help = HELP_NO_DOWNLOAD)]
    pub(crate) no_download: bool,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawJsonArgs {
    #[arg(long, conflicts_with = "no_json", help = HELP_JSON)]
    pub(crate) json: bool,
    #[arg(long = "no-json", conflicts_with = "json", help = HELP_NO_JSON)]
    pub(crate) no_json: bool,
}

#[derive(Clone, Copy, Debug, Args, Eq, PartialEq)]
pub(crate) struct RawDebugArgs {
    #[arg(long, conflicts_with = "no_debug", help = HELP_DEBUG)]
    pub(crate) debug: bool,
    #[arg(long = "no-debug", conflicts_with = "debug", help = HELP_NO_DEBUG)]
    pub(crate) no_debug: bool,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawDetachArgs {
    #[arg(long, conflicts_with = "no_detach", help = HELP_DETACH)]
    pub(crate) detach: bool,
    #[arg(long = "no-detach", conflicts_with = "detach", help = HELP_NO_DETACH)]
    pub(crate) no_detach: bool,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawTimeoutArgs {
    #[arg(long, value_name = "T", value_parser = parse_timeout, help = HELP_TIMEOUT)]
    pub(crate) timeout: Option<Duration>,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawLimitArgs {
    #[arg(long, value_name = "N", help = HELP_LIMIT)]
    pub(crate) limit: Option<usize>,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawDetectArgs {
    #[arg(
        value_name = "PATH",
        default_value = ".",
        value_hint = ValueHint::AnyPath,
        help = "Path to inspect for supported languages and servers."
    )]
    pub(crate) path: PathBuf,
    #[command(flatten)]
    pub(crate) selector: RawLangLspArgs,
    #[command(flatten)]
    pub(crate) download: RawDownloadArgs,
    #[command(flatten)]
    pub(crate) json: RawJsonArgs,
    #[arg(
        short = 'q',
        conflicts_with = "no_quiet",
        help = "Print only the suggested server command lines."
    )]
    pub(crate) quiet: bool,
    #[arg(
        long = "no-quiet",
        conflicts_with = "quiet",
        help = "Print labeled output instead of only command lines."
    )]
    pub(crate) no_quiet: bool,
    #[command(flatten)]
    pub(crate) debug: RawDebugArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawWorkspaceQueryArgs {
    #[arg(value_name = "DIRECTORY", value_hint = ValueHint::DirPath,
          help = "Workspace directory to query.")]
    pub(crate) directory: PathBuf,
    #[command(flatten)]
    pub(crate) options: RawWorkspaceOptions,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawWorkspaceOptions {
    #[command(flatten)]
    pub(crate) selector: RawLangLspArgs,
    #[arg(long, help = HELP_WAIT_FOR_INDEX)]
    pub(crate) wait_for_index: bool,
    #[command(flatten)]
    pub(crate) json: RawJsonArgs,
    #[command(flatten)]
    pub(crate) debug: RawDebugArgs,
    #[command(flatten)]
    pub(crate) timeout: RawTimeoutArgs,
    #[command(flatten)]
    pub(crate) limit: RawLimitArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawLspWorkspaceQueryArgs {
    #[command(flatten)]
    pub(crate) query: RawWorkspaceQueryArgs,
    #[command(flatten)]
    pub(crate) options: RawLspOptions,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawLspOptions {
    #[command(flatten)]
    pub(crate) download: RawDownloadArgs,
    #[command(flatten)]
    pub(crate) detach: RawDetachArgs,
    #[arg(short = 'l', long = "files-with-matches", help = HELP_FILES_WITH_MATCHES)]
    pub(crate) files_with_matches: bool,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawGrepArgs {
    #[arg(
        value_name = "PATTERN",
        help = "Pattern to send to `workspace/symbol`."
    )]
    pub(crate) pattern: String,
    #[command(flatten)]
    pub(crate) query: RawLspWorkspaceQueryArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawDiagnosticsArgs {
    #[command(flatten)]
    pub(crate) query: RawLspWorkspaceQueryArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawCatArgs {
    #[arg(value_name = "FILE", value_hint = ValueHint::FilePath, help = "Source file to print; preserve its contents and line endings.")]
    pub(crate) path: PathBuf,
    #[command(flatten)]
    pub(crate) selector: RawLangLspArgs,
    #[command(flatten)]
    pub(crate) download: RawDownloadArgs,
    #[command(flatten)]
    pub(crate) detach: RawDetachArgs,
    #[command(flatten)]
    pub(crate) debug: RawDebugArgs,
    #[command(flatten)]
    pub(crate) timeout: RawTimeoutArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawFormatArgs {
    #[arg(
        value_name = "PATH",
        value_hint = ValueHint::FilePath,
        help = "File to format."
    )]
    pub(crate) path: PathBuf,
    #[command(flatten)]
    pub(crate) selector: RawLangLspArgs,
    #[command(flatten)]
    pub(crate) download: RawDownloadArgs,
    #[command(flatten)]
    pub(crate) detach: RawDetachArgs,
    #[command(flatten)]
    pub(crate) json: RawJsonArgs,
    #[command(flatten)]
    pub(crate) debug: RawDebugArgs,
    #[command(flatten)]
    pub(crate) timeout: RawTimeoutArgs,
    #[arg(long, help = "Exit with an error if formatting would change the file.")]
    pub(crate) check: bool,
    #[arg(
        long,
        help = "Write the formatted file to stdout instead of modifying it."
    )]
    pub(crate) stdout: bool,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawListSymbolsArgs {
    #[arg(
        value_name = "PATH",
        value_hint = ValueHint::AnyPath,
        help = "File or directory whose symbols to list."
    )]
    pub(crate) path: PathBuf,
    #[command(flatten)]
    pub(crate) selector: RawLangLspArgs,
    #[command(flatten)]
    pub(crate) detach: RawDetachArgs,
    #[arg(long, help = HELP_WAIT_FOR_INDEX)]
    pub(crate) wait_for_index: bool,
    #[command(flatten)]
    pub(crate) download: RawDownloadArgs,
    #[command(flatten)]
    pub(crate) json: RawJsonArgs,
    #[command(flatten)]
    pub(crate) debug: RawDebugArgs,
    #[command(flatten)]
    pub(crate) timeout: RawTimeoutArgs,
    #[command(flatten)]
    pub(crate) limit: RawLimitArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawListFilesArgs {
    #[command(flatten)]
    pub(crate) query: RawWorkspaceQueryArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawListFunctionsArgs {
    #[command(flatten)]
    pub(crate) query: RawLspWorkspaceQueryArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawNavigationArgs {
    #[arg(
        value_name = "NAME",
        required_unless_present = "at",
        help = "Symbol name to search in the workspace index by default, or exact text expected at the first character of --at."
    )]
    pub(crate) name: Option<String>,
    #[arg(value_name = "DIRECTORY", value_hint = ValueHint::DirPath, conflicts_with = "at",
          help = "Directory to search by name; defaults to the current directory.")]
    pub(crate) directory: Option<PathBuf>,
    #[arg(
        long,
        value_name = "FILE:LINE:COLUMN",
        help = "Query this source position using one-based Unicode character coordinates; infer the workspace from FILE."
    )]
    pub(crate) at: Option<crate::navigation::SourceLocation>,
    #[arg(
        long,
        conflicts_with = "at",
        help = "Open all matching source files and search their document symbols. This can find names omitted by the workspace index but may be slow in large projects."
    )]
    pub(crate) open_all: bool,
    #[command(flatten)]
    pub(crate) options: RawWorkspaceOptions,
    #[command(flatten)]
    pub(crate) lsp: RawLspOptions,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawFullNavigationArgs {
    #[command(flatten)]
    pub(crate) navigation: RawNavigationArgs,
    #[arg(
        long,
        conflicts_with = "files_with_matches",
        help = "Include full source text for each match in output."
    )]
    pub(crate) full: bool,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawBuildIndexArgs {
    #[arg(
        value_name = "DIRECTORY",
        value_hint = ValueHint::DirPath,
        help = "Workspace directory to index."
    )]
    pub(crate) directory: PathBuf,
    #[command(flatten)]
    pub(crate) selector: RawLangLspArgs,
    #[command(flatten)]
    pub(crate) detach: RawDetachArgs,
    #[command(flatten)]
    pub(crate) download: RawDownloadArgs,
    #[command(flatten)]
    pub(crate) debug: RawDebugArgs,
    #[command(flatten)]
    pub(crate) timeout: RawTimeoutArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawRunArgs {
    #[arg(
        value_name = "PATH",
        default_value = ".",
        value_hint = ValueHint::AnyPath,
        help = "Path used to detect the workspace and server to run."
    )]
    pub(crate) path: PathBuf,
    #[command(flatten)]
    pub(crate) selector: RawLangLspArgs,
    #[command(flatten)]
    pub(crate) download: RawDownloadArgs,
    #[command(flatten)]
    pub(crate) debug: RawDebugArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawDaemonArgs {
    #[arg(
        value_name = "PATH",
        default_value = ".",
        value_hint = ValueHint::AnyPath,
        help = "Path used to detect the workspace and server to daemonize."
    )]
    pub(crate) path: PathBuf,
    #[command(flatten)]
    pub(crate) selector: RawLangLspArgs,
    #[command(flatten)]
    pub(crate) download: RawDownloadArgs,
    #[command(flatten)]
    pub(crate) debug: RawDebugArgs,
    #[arg(
        long,
        value_name = "T",
        value_parser = parse_timeout,
        help = "Shut the daemon down after this much idle time."
    )]
    pub(crate) idle_timeout: Option<Duration>,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawStopArgs {
    #[arg(
        value_name = "PATH",
        default_value = ".",
        value_hint = ValueHint::AnyPath,
        help = "Path used to resolve the daemon to stop."
    )]
    pub(crate) path: PathBuf,
    #[command(flatten)]
    pub(crate) selector: RawLangLspArgs,
    #[command(flatten)]
    pub(crate) debug: RawDebugArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawStopAllArgs {
    #[command(flatten)]
    pub(crate) debug: RawDebugArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawLanguagesArgs {}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawServersArgs {
    #[arg(long, help = "List servers configured for this language only.")]
    pub(crate) lang: Option<String>,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawServerCapabilitiesArgs {
    #[arg(
        value_name = "DIRECTORY",
        value_hint = ValueHint::DirPath,
        help = "Workspace directory used to initialize the server."
    )]
    pub(crate) directory: PathBuf,
    #[command(flatten)]
    pub(crate) selector: RawLangLspArgs,
    #[command(flatten)]
    pub(crate) detach: RawDetachArgs,
    #[command(flatten)]
    pub(crate) download: RawDownloadArgs,
    #[command(flatten)]
    pub(crate) debug: RawDebugArgs,
    #[command(flatten)]
    pub(crate) json: RawJsonArgs,
    #[command(flatten)]
    pub(crate) timeout: RawTimeoutArgs,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub(crate) struct RawUpdateArgs {}

#[derive(Clone, Copy, Debug, Args, Eq, PartialEq)]
pub struct CompletionArgs {
    #[arg(
        value_name = "SHELL",
        help = "Shell to generate completion for. Defaults to the current shell from $SHELL."
    )]
    pub shell: Option<Shell>,
}

#[derive(Debug, Args, Eq, PartialEq)]
pub struct AgentSkillArgs {}

pub fn clap_command() -> clap::Command {
    RawCli::command()
}

pub(crate) fn parse_raw_args<I>(args: I) -> Result<RawCommand>
where
    I: IntoIterator<Item = String>,
{
    let args = std::iter::once("lsp-cli".to_string()).chain(args);
    RawCli::try_parse_from(args)
        .map(|cli| cli.command)
        .map_err(|error| Error::invalid_input(error.to_string()))
}
