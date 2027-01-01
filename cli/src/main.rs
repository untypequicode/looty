mod api;
mod commands;
mod config;
mod fail;
mod find;
mod text;
mod when;

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};

type Res<T> = Result<T, fail::Fail>;

/// The name this program is installed under: on Linux `looty` may be the desktop application, so a hint must not send there.
fn program() -> &'static str {
    let called = std::env::args_os().next().map(std::path::PathBuf::from);
    match called.as_deref().and_then(|p| p.file_stem()) {
        Some(name) if name == "looty-cli" => "looty-cli",
        _ => "looty",
    }
}

/// Shown under `--help`, with the name to type on this system.
fn first_steps() -> String {
    FIRST_STEPS.replace("  looty ", &format!("  {} ", program()))
}

const FIRST_STEPS: &str = "\
First steps:
  looty login https://looty.example.org    sign in, with a token created in Looty
  looty task add \"Buy milk\" --due friday   create a task
  looty task list                          your open tasks, each with its id
  looty task done 3f2a91bc                 complete one, by its id or title
  looty agenda                             your day

Guide: https://looty.untypequicode.fr/docs/use/features/command-line/

Exit codes: 0 done, 1 refused or incomplete, 2 wrong command line, 3 instance out of reach (try later), 4 sign in again.";

const EVERYWHERE: &str = "Options of every command";

/// Tasks, agenda and pages of a Looty instance, from the terminal.
#[derive(Parser)]
#[command(version, arg_required_else_help = true, after_help = first_steps())]
struct Cli {
    /// Instance to use (see `instance list`)
    #[arg(short, long, global = true, env = "LOOTY_INSTANCE_NAME", hide_env = true, help_heading = EVERYWHERE)]
    instance: Option<String>,
    /// Workspace, by name or id
    #[arg(short, long, global = true, env = "LOOTY_WORKSPACE", hide_env = true, help_heading = EVERYWHERE)]
    workspace: Option<String>,
    /// Print JSON, for scripts
    #[arg(long, global = true, help_heading = EVERYWHERE)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Sign in to an instance with an access token
    Login(Login),
    /// Forget an instance and its token
    Logout {
        /// Name of the instance (default: the current one)
        name: Option<String>,
    },
    /// Instances you are signed in to
    #[command(subcommand)]
    Instance(Choose),
    /// Workspaces you can reach
    #[command(subcommand)]
    Workspace(Choose),
    /// Boards of a workspace
    #[command(subcommand)]
    Board(Choose),
    /// Capture, list and complete tasks
    #[command(subcommand)]
    Task(Task),
    /// Events and due tasks of the day
    Agenda(Agenda),
    /// Read and write pages in Markdown
    #[command(subcommand)]
    Page(Page),
    /// Check the instance, the token and the choices made here
    Status,
    /// Print the completion script of a shell
    Completions {
        /// Your shell
        shell: clap_complete::Shell,
    },
}

#[derive(Args)]
struct Login {
    /// Address of the instance, for example https://looty.example.org
    url: String,
    /// Short name for this instance (default: its host)
    #[arg(long)]
    name: Option<String>,
    /// Accept an http:// address: the token travels in clear
    #[arg(long)]
    allow_http: bool,
}

#[derive(Subcommand)]
enum Choose {
    /// List them; `*` marks the default one
    List,
    /// Choose the default one
    Use {
        /// Name, as shown by `list`
        name: String,
    },
}

#[derive(Subcommand)]
enum Task {
    /// Create a task, assigned to you
    Add(TaskAdd),
    /// List your open tasks, in every workspace unless --workspace is given
    List(TaskList),
    /// Complete tasks
    Done {
        /// Id (or its first characters) or exact title
        #[arg(required = true)]
        tasks: Vec<String>,
        /// Complete a task that still waits for another one
        #[arg(long)]
        force: bool,
    },
}

#[derive(Args)]
struct TaskAdd {
    /// Title; put it in quotes if it holds an apostrophe or a symbol
    #[arg(required = true)]
    title: Vec<String>,
    /// Board (default: see `board use`)
    #[arg(short, long)]
    board: Option<String>,
    /// Column (default: the first one)
    #[arg(short, long)]
    column: Option<String>,
    /// Due date: today, tomorrow, friday, +3d, 2027-01-31, "2027-01-31 14:30"; in French too: demain, vendredi, +3j
    #[arg(short, long, allow_hyphen_values = true)]
    due: Option<String>,
    /// Priority
    #[arg(short, long)]
    priority: Option<Priority>,
    /// Label of the board (repeatable)
    #[arg(short, long = "label")]
    labels: Vec<String>,
    /// Plain text; `-` reads it from the standard input
    #[arg(long, allow_hyphen_values = true)]
    description: Option<String>,
    /// Leave it unassigned
    #[arg(long)]
    unassigned: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Priority {
    Urgent = 1,
    High = 2,
    Medium = 3,
    Low = 4,
}

#[derive(Args)]
struct TaskList {
    /// Every open task, not only yours
    #[arg(short, long)]
    all: bool,
    /// Only this board
    #[arg(short, long)]
    board: Option<String>,
    /// Only tasks due then
    #[arg(short, long)]
    due: Option<Due>,
    /// Only this label
    #[arg(short, long)]
    label: Option<String>,
    /// Only titles containing this text
    #[arg(short, long)]
    search: Option<String>,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Due {
    Overdue,
    /// Today, overdue tasks included
    Today,
    /// The next 7 days, overdue tasks included
    Week,
    /// Without a due date
    None,
}

#[derive(Args)]
struct Agenda {
    /// First day: today, tomorrow, monday, 2027-01-31; in French too: demain, lundi
    #[arg(default_value = "today", allow_hyphen_values = true)]
    day: String,
    /// Number of days
    #[arg(short, long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=366))]
    days: u32,
}

#[derive(Subcommand)]
enum Page {
    /// List pages
    List {
        /// Only titles containing this text
        #[arg(short, long)]
        search: Option<String>,
    },
    /// Print a page in Markdown
    Get {
        /// Id, address or title
        page: String,
        /// Write to this file instead
        #[arg(short, long)]
        output: Option<String>,
    },
    /// Replace the text of a page (the previous version stays in its history)
    Push {
        /// Id, address or exact title
        page: String,
        /// Markdown file (default: the standard input)
        file: Option<String>,
        /// Add at the end instead of replacing
        #[arg(short, long)]
        append: bool,
        /// Accept an empty text, which erases the page
        #[arg(long)]
        allow_empty: bool,
    },
    /// Change a page in your text editor ($VISUAL or $EDITOR)
    Edit {
        /// Id, address or exact title
        page: String,
    },
    /// Create a page
    New {
        /// Title, in quotes if it has several words
        title: String,
        /// Markdown file (default: the standard input, if something is piped in)
        file: Option<String>,
        /// Page that will contain it: id, address or exact title
        #[arg(long)]
        parent: Option<String>,
        /// Visible to you only
        #[arg(long)]
        personal: bool,
    },
}

fn run(cli: Cli) -> Res<()> {
    if let Command::Completions { shell } = cli.command {
        let mut script = Vec::new();
        clap_complete::generate(shell, &mut Cli::command(), program(), &mut script);
        text::print(&String::from_utf8(script)?);
        return Ok(());
    }
    let ctx = commands::Ctx {
        instance: cli.instance,
        workspace: cli.workspace,
        json: cli.json,
        partial: false.into(),
    };
    match cli.command {
        Command::Login(a) => ctx.login(a),
        Command::Logout { name } => ctx.logout(name),
        Command::Instance(c) => ctx.instances(c),
        Command::Workspace(c) => ctx.workspaces(c),
        Command::Board(c) => ctx.boards(c),
        Command::Task(Task::Add(a)) => ctx.task_add(a),
        Command::Task(Task::List(a)) => ctx.task_list(a),
        Command::Task(Task::Done { tasks, force }) => ctx.task_done(&tasks, force),
        Command::Agenda(a) => ctx.agenda(a),
        Command::Page(p) => ctx.page(p),
        Command::Status => ctx.status(),
        Command::Completions { .. } => Ok(()),
    }?;
    if ctx.partial.into_inner() {
        return Err("the result above is incomplete".into());
    }
    Ok(())
}

fn main() {
    if let Err(e) = run(Cli::parse()) {
        eprintln!("error: {}", text::clean_lines(&e.to_string()));
        std::process::exit(e.exit_code());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn a_title_needs_no_quotes() {
        let cli = Cli::try_parse_from(["looty", "task", "add", "Buy", "milk", "--due", "+3d", "-w", "Home"]).unwrap();
        assert_eq!(cli.workspace.as_deref(), Some("Home"));
        let Command::Task(Task::Add(a)) = cli.command else { panic!() };
        assert_eq!((a.title.join(" ").as_str(), a.due.as_deref()), ("Buy milk", Some("+3d")));
    }
}
