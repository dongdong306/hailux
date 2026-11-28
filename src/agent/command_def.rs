use crate::agent::utils;
use color_eyre::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const CONFIG_DIR_NAME: &str = ".hailux";
const COMMAND_DIR_NAME: &str = "commands";

/// Builtin `/init` command name (the plan-mode guard in
/// [`CommandRegistry::expand_parsed`] keys on it).
pub const INIT_COMMAND_NAME: &str = "init";

/// Common trait: a unified abstraction over all prompt commands (builtin and custom).
pub trait PromptCommand: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn render(&self, args: &str) -> String;
}

/// Builtin prompt command: the template is stored in code.
pub struct BuiltinPromptCommand {
    pub name: &'static str,
    pub description: &'static str,
    pub template: String,
}

impl PromptCommand for BuiltinPromptCommand {
    fn name(&self) -> &str {
        self.name
    }
    fn description(&self) -> &str {
        self.description
    }
    fn render(&self, args: &str) -> String {
        self.template.replace("$ARGUMENTS", args)
    }
}

/// Custom command: loaded from a `.md` file.
pub struct CustomCommand {
    pub name: String,
    pub description: String,
    pub template: String,
    #[allow(dead_code)]
    pub source_path: PathBuf,
}

impl PromptCommand for CustomCommand {
    fn name(&self) -> &str {
        &self.name
    }
    fn description(&self) -> &str {
        &self.description
    }
    fn render(&self, args: &str) -> String {
        self.template.replace("$ARGUMENTS", args)
    }
}

/// Parses input of the `/name args` form, returning (command name, argument text).
/// The input must start with `/`. The command name and arguments are split at the first space.
/// (Shared by the TUI and the Web backend)
pub fn parse_slash_input(input: &str) -> Option<(String, String)> {
    let trimmed = input.trim();
    if !trimmed.starts_with('/') {
        return None;
    }
    let body = trimmed[1..].trim_start();
    if body.is_empty() {
        return None;
    }
    if let Some(space_pos) = body.find(char::is_whitespace) {
        let name = body[..space_pos].to_string();
        let args = body[space_pos..].trim().to_string();
        Some((name, args))
    } else {
        Some((body.to_string(), String::new()))
    }
}

/// Parses the YAML frontmatter of a command `.md` file, extracting the description.
/// Reuses `utils::split_frontmatter` / `utils::strip_frontmatter_value`
/// to avoid duplicating the parsing logic in skill.rs and subagent.rs.
///
/// Expected format:
/// ```text
/// ---
/// description: describe what this command does
/// ---
/// [template body, may contain $ARGUMENTS]
/// ```
fn parse_command_md(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(raw);

    if !trimmed.starts_with("---") {
        let content = trimmed.trim();
        if content.is_empty() {
            return None;
        }
        return Some((String::new(), content.to_string()));
    }

    let (frontmatter, content) = utils::split_frontmatter(raw)?;

    let mut description: Option<String> = None;
    for line in frontmatter.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("description:")
            && description.is_none()
        {
            description = Some(utils::strip_frontmatter_value(rest));
        }
    }

    Some((description.unwrap_or_default(), content.to_string()))
}

/// Scans `*.md` files in the given directory and returns a list of CustomCommands.
fn scan_dir(root: &Path) -> Result<Vec<CustomCommand>> {
    let mut out = Vec::new();
    if !root.is_dir() {
        return Ok(out);
    }
    for entry in std::fs::read_dir(root)? {
        let entries = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        let path = entries.path();
        if !path.is_file() {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let name = match path.file_stem().and_then(|s| s.to_str()) {
            Some(n) => n.to_string(),
            None => continue,
        };
        let raw = match std::fs::read_to_string(&path) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[warn] 跳过 command 文件 {}: {e}", path.display());
                continue;
            }
        };
        let (description, template) = match parse_command_md(&raw) {
            Some(parsed) => parsed,
            None => continue,
        };
        out.push(CustomCommand {
            name,
            description,
            template,
            source_path: path,
        });
    }
    Ok(out)
}

/// Rejection text for `/init` under plan mode — shared by every surface so
/// TUI and Web phrase the guard identically.
pub const INIT_PLAN_MODE_MESSAGE: &str =
    "当前为只读规划模式，无法创建 AGENTS.md。请先退出规划模式（/plan），再运行 /init。";

/// Outcome of expanding a `/name args` input right before it is sent.
#[derive(Debug, PartialEq, Eq)]
pub enum PromptExpansion {
    /// Not a registered prompt command — the input goes out as-is
    NotACommand,
    /// `/init` under plan mode: write tools are filtered out, so the expanded
    /// prompt could never land — reject it up front
    InitBlockedInPlanMode,
    /// Expanded prompt template
    Rendered(String),
}

/// Unified command registry: manages all prompt commands (builtin + custom).
#[derive(Default)]
pub struct CommandRegistry {
    commands: Vec<Box<dyn PromptCommand>>,
}

impl CommandRegistry {
    /// Discovers all commands from builtin prompt commands and the filesystem (global + project level).
    /// Priority: project level > global > builtin.
    pub fn discover(work_dir: &Path) -> Result<Self> {
        let home = dirs::home_dir();
        Self::discover_from(work_dir, home.as_deref())
    }

    /// Builtin prompt commands only, no filesystem access — the fallback when
    /// [`Self::discover`] fails: `/init` must stay registered so the
    /// plan-mode guard still fires and the web menu still lists it.
    pub fn builtins_only(work_dir: &Path) -> Self {
        let mut commands: Vec<Box<dyn PromptCommand>> = builtin_prompt_commands(work_dir)
            .into_iter()
            .map(|cmd| Box::new(cmd) as Box<dyn PromptCommand>)
            .collect();
        commands.sort_by(|a, b| a.name().cmp(b.name()));
        Self { commands }
    }

    /// `discover_from` takes an explicit home path for easy test injection.
    fn discover_from(work_dir: &Path, home: Option<&Path>) -> Result<Self> {
        let builtins: Vec<BuiltinPromptCommand> = builtin_prompt_commands(work_dir);
        let mut by_name: HashMap<String, Box<dyn PromptCommand>> = HashMap::new();

        for cmd in builtins {
            by_name.insert(cmd.name.to_string(), Box::new(cmd));
        }

        if let Some(home) = home {
            let global_root = home.join(CONFIG_DIR_NAME).join(COMMAND_DIR_NAME);
            for cmd in scan_dir(&global_root)? {
                by_name.insert(cmd.name.clone(), Box::new(cmd));
            }
        }

        let project_root = work_dir.join(CONFIG_DIR_NAME).join(COMMAND_DIR_NAME);
        for cmd in scan_dir(&project_root)? {
            by_name.insert(cmd.name.clone(), Box::new(cmd));
        }

        let mut commands: Vec<Box<dyn PromptCommand>> = by_name.into_values().collect();
        commands.sort_by(|a, b| a.name().cmp(b.name()));

        Ok(Self { commands })
    }

    pub fn find(&self, name: &str) -> Option<&dyn PromptCommand> {
        self.commands
            .iter()
            .find(|c| c.name() == name)
            .map(|c| c.as_ref())
    }

    /// Single expansion entry for every send path (TUI submit / interjection,
    /// Web chat run / interjection): renders a registered prompt command
    /// (`/name args` → template) and applies the plan-mode `/init` guard, so
    /// no surface can forget or re-word the guard.
    pub fn expand_for_send(&self, input: &str, plan_mode: bool) -> PromptExpansion {
        match parse_slash_input(input) {
            Some((name, args)) => self.expand_parsed(&name, &args, plan_mode),
            None => PromptExpansion::NotACommand,
        }
    }

    /// [`Self::expand_for_send`] on an already-parsed command name (callers
    /// that matched via [`match_command`] must not re-assemble the input).
    pub fn expand_parsed(&self, name: &str, args: &str, plan_mode: bool) -> PromptExpansion {
        let Some(cmd) = self.find(name) else {
            return PromptExpansion::NotACommand;
        };
        if plan_mode && name == INIT_COMMAND_NAME {
            return PromptExpansion::InitBlockedInPlanMode;
        }
        PromptExpansion::Rendered(cmd.render(args))
    }

    pub fn list(&self) -> Vec<(&str, &str)> {
        self.commands
            .iter()
            .map(|c| (c.name(), c.description()))
            .collect()
    }
}

/// List of builtin prompt commands. The `init` template has the working directory path
/// injected so the LLM knows where AGENTS.md should be written/updated.
fn builtin_prompt_commands(work_dir: &Path) -> Vec<BuiltinPromptCommand> {
    let init_template = crate::prompts::INIT.replace("{path}", &work_dir.display().to_string());
    vec![BuiltinPromptCommand {
        name: INIT_COMMAND_NAME,
        description: "生成 AGENTS.md 总结当前项目",
        template: init_template,
    }]
}

// ── UI-action commands (shared by the TUI and the Web backend) ─────────────
//
// UI commands never reach the LLM: the surface executes them locally. The
// table lives here so both surfaces list the same names/descriptions, and
// `match_command` keeps the "UI first, then prompt" precedence in one place.

/// Web surface availability of a UI command. The TUI executes every UI command
/// from the input box; the web has toolbar/sidebar equivalents for some and
/// lists only what its chat input can act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebCommandKind {
    /// Not listed on the web (sidebar/toolbar already covers it, or it is
    /// meaningless there)
    Hidden,
    /// Pure UI action (open a panel/menu), immediate in any state
    View,
    /// Mode toggle matching the toolbar, or `/compact` (opens a new run)
    Setting,
}

impl WebCommandKind {
    /// Wire value of `CommandInfoDto.kind`; `None` = not offered on the web
    pub fn as_str(self) -> Option<&'static str> {
        match self {
            Self::Hidden => None,
            Self::View => Some("view"),
            Self::Setting => Some("setting"),
        }
    }
}

/// Static info of a UI-action command (for displaying built-in UI commands only).
pub struct SlashCommand {
    pub name: &'static str,
    pub description: &'static str,
    pub web: WebCommandKind,
}

/// UI-action command (triggers a UI action, never sends a message to the LLM).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    New,
    Session,
    Plan,
    Models,
    Compact,
    Effort,
    Skills,
    Mcp,
    Tasks,
    Stats,
    Share,
    Yolo,
    Exit,
}

impl Command {
    /// Whether the TUI may execute this UI command while a task is running
    /// instead of refusing it as unqueueable. Panels/pickers and the mode
    /// toggles only touch UI state or settings that apply to the next request;
    /// anything that swaps the agent context or starts another run must wait.
    pub fn runnable_while_busy(self) -> bool {
        !matches!(self, Command::New | Command::Session | Command::Compact)
    }
}

/// Command entry for unified display (generated from both UI and prompt commands).
#[derive(Clone)]
pub struct CommandEntry {
    pub name: String,
    pub description: String,
    pub is_ui: bool,
}

/// Match result: UI-action command vs prompt command.
pub enum MatchedCommand {
    Ui { cmd: Command, args: String },
    Prompt { name: String, args: String },
}

pub static SLASH_COMMANDS: &[SlashCommand] = &[
    SlashCommand {
        name: "new",
        description: "新建会话",
        web: WebCommandKind::Hidden,
    },
    SlashCommand {
        name: "sessions",
        description: "打开会话选择器",
        web: WebCommandKind::Hidden,
    },
    SlashCommand {
        name: "plan",
        description: "切换规划模式（只读）",
        web: WebCommandKind::Setting,
    },
    SlashCommand {
        name: "models",
        description: "切换模型",
        web: WebCommandKind::View,
    },
    SlashCommand {
        name: "compact",
        description: "压缩上下文（总结较早的对话，保留最近内容）",
        web: WebCommandKind::Setting,
    },
    SlashCommand {
        name: "effort",
        description: "设置思考强度（菜单选择；/effort low|high|max 直接设置）",
        web: WebCommandKind::Setting,
    },
    SlashCommand {
        name: "skills",
        description: "查看已加载的 skill",
        web: WebCommandKind::View,
    },
    SlashCommand {
        name: "mcp",
        description: "查看 MCP 服务器",
        web: WebCommandKind::View,
    },
    SlashCommand {
        name: "tasks",
        description: "查看子代理执行情况",
        web: WebCommandKind::Hidden,
    },
    SlashCommand {
        name: "stats",
        description: "查看 token 用量统计",
        web: WebCommandKind::View,
    },
    SlashCommand {
        name: "share",
        description: "导出当前会话为 HTML 分享文件",
        web: WebCommandKind::Hidden,
    },
    SlashCommand {
        name: "yolo",
        description: "切换 YOLO 模式（跳过权限确认）",
        web: WebCommandKind::Setting,
    },
    SlashCommand {
        name: "exit",
        description: "退出程序",
        web: WebCommandKind::Hidden,
    },
];

fn match_ui_command(name: &str) -> Option<Command> {
    match name {
        "new" => Some(Command::New),
        "sessions" => Some(Command::Session),
        "plan" => Some(Command::Plan),
        "models" => Some(Command::Models),
        "compact" => Some(Command::Compact),
        "effort" => Some(Command::Effort),
        "skills" => Some(Command::Skills),
        "mcp" => Some(Command::Mcp),
        "tasks" => Some(Command::Tasks),
        "stats" => Some(Command::Stats),
        "share" => Some(Command::Share),
        "yolo" => Some(Command::Yolo),
        "exit" | "quit" | "q" => Some(Command::Exit),
        _ => None,
    }
}

/// Try to match user input as a command (checks UI-action commands first, then prompt commands).
pub fn match_command(input: &str, registry: &CommandRegistry) -> Option<MatchedCommand> {
    let (name, args) = parse_slash_input(input)?;

    if let Some(cmd) = match_ui_command(&name) {
        return Some(MatchedCommand::Ui { cmd, args });
    }

    if registry.find(&name).is_some() {
        return Some(MatchedCommand::Prompt { name, args });
    }

    None
}

/// Unified display priority for UI commands and built-in prompt commands.
/// Custom commands not in this list are appended at the end in alphabetical order.
const COMMAND_PRIORITY: &[&str] = &[
    "new", "sessions", "init", "plan", "models", "compact", "effort", "skills", "mcp", "tasks",
    "stats", "share", "yolo", "exit",
];

/// Build the display list of all commands (UI + prompt commands, mixed, sorted by priority).
pub fn build_all_entries(registry: &CommandRegistry) -> Vec<CommandEntry> {
    let mut entries: Vec<CommandEntry> = SLASH_COMMANDS
        .iter()
        .map(|cmd| CommandEntry {
            name: cmd.name.to_string(),
            description: cmd.description.to_string(),
            is_ui: true,
        })
        .collect();

    for (name, desc) in registry.list() {
        if !SLASH_COMMANDS.iter().any(|c| c.name == name) {
            entries.push(CommandEntry {
                name: name.to_string(),
                description: desc.to_string(),
                is_ui: false,
            });
        }
    }

    entries.sort_by_key(|e| {
        COMMAND_PRIORITY
            .iter()
            .position(|p| *p == e.name)
            .unwrap_or(usize::MAX)
    });

    entries
}

/// Filter the command list by prefix, returning the matched indices.
pub fn filter_completions(entries: &[CommandEntry], prefix: &str) -> Vec<usize> {
    if prefix.is_empty() {
        return (0..entries.len()).collect();
    }
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.name.starts_with(prefix))
        .map(|(i, _)| i)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_registry() -> CommandRegistry {
        CommandRegistry::default()
    }

    fn registry_with(name: &str, template: &str) -> CommandRegistry {
        CommandRegistry {
            commands: vec![Box::new(CustomCommand {
                name: name.to_string(),
                description: String::new(),
                template: template.to_string(),
                source_path: PathBuf::from("/tmp/x.md"),
            })],
        }
    }

    #[test]
    fn parse_slash_no_args() {
        let (name, args) = parse_slash_input("/exit").unwrap();
        assert_eq!(name, "exit");
        assert_eq!(args, "");
    }

    #[test]
    fn parse_slash_with_args() {
        let (name, args) = parse_slash_input("/review fix bug").unwrap();
        assert_eq!(name, "review");
        assert_eq!(args, "fix bug");
    }

    #[test]
    fn parse_slash_not_command() {
        assert!(parse_slash_input("hello").is_none());
    }

    #[test]
    fn match_ui_command_exit() {
        let reg = empty_registry();
        match match_command("/exit", &reg).unwrap() {
            MatchedCommand::Ui {
                cmd: Command::Exit, ..
            } => {}
            _ => panic!("expected Exit"),
        }
    }

    #[test]
    fn match_compact_command() {
        let reg = empty_registry();
        match match_command("/compact", &reg).unwrap() {
            MatchedCommand::Ui {
                cmd: Command::Compact,
                ..
            } => {}
            _ => panic!("expected Compact"),
        }
    }

    #[test]
    fn effort_command_carries_args() {
        let reg = empty_registry();
        match match_command("/effort low", &reg).unwrap() {
            MatchedCommand::Ui {
                cmd: Command::Effort,
                args,
            } => assert_eq!(args, "low"),
            _ => panic!("expected Effort"),
        }
    }

    #[test]
    fn match_share_command() {
        let reg = empty_registry();
        match match_command("/share", &reg).unwrap() {
            MatchedCommand::Ui {
                cmd: Command::Share,
                ..
            } => {}
            _ => panic!("expected Share"),
        }
    }

    #[test]
    fn share_in_command_entries() {
        let reg = empty_registry();
        let entries = build_all_entries(&reg);
        assert!(entries.iter().any(|e| e.name == "share"));
    }

    #[test]
    fn compact_in_command_entries() {
        let reg = empty_registry();
        let entries = build_all_entries(&reg);
        assert!(entries.iter().any(|e| e.name == "compact"));
    }

    #[test]
    fn match_ui_command_aliases() {
        let reg = empty_registry();
        assert!(matches!(
            match_command("/quit", &reg),
            Some(MatchedCommand::Ui {
                cmd: Command::Exit,
                ..
            })
        ));
        assert!(matches!(
            match_command("/q", &reg),
            Some(MatchedCommand::Ui {
                cmd: Command::Exit,
                ..
            })
        ));
    }

    #[test]
    fn match_unknown_returns_none() {
        let reg = empty_registry();
        assert!(match_command("/nonexistent", &reg).is_none());
    }

    #[test]
    fn match_prompt_command() {
        let reg = registry_with("review", "Review:\n$ARGUMENTS");
        match match_command("/review main.rs", &reg).unwrap() {
            MatchedCommand::Prompt { name, args } => {
                assert_eq!(name, "review");
                assert_eq!(args, "main.rs");
            }
            _ => panic!("expected Prompt"),
        }
    }

    #[test]
    fn ui_command_wins_over_same_name_prompt_command() {
        let reg = registry_with("compact", "shadowed template");
        assert!(matches!(
            match_command("/compact", &reg),
            Some(MatchedCommand::Ui { .. })
        ));
        // The prompt shadow never reaches the display list either
        assert_eq!(
            build_all_entries(&reg)
                .iter()
                .filter(|e| e.name == "compact")
                .count(),
            1
        );
    }

    #[test]
    fn build_entries_includes_ui_commands() {
        let reg = empty_registry();
        let entries = build_all_entries(&reg);
        assert!(entries.iter().any(|e| e.name == "sessions"));
        assert!(entries.iter().any(|e| e.name == "exit"));
    }

    #[test]
    fn filter_completions_empty_prefix() {
        let reg = empty_registry();
        let entries = build_all_entries(&reg);
        let result = filter_completions(&entries, "");
        assert_eq!(result.len(), entries.len());
    }

    #[test]
    fn filter_completions_partial() {
        let reg = empty_registry();
        let entries = build_all_entries(&reg);
        let result = filter_completions(&entries, "s");
        assert!(result.iter().any(|&i| entries[i].name == "sessions"));
        assert!(result.iter().any(|&i| entries[i].name == "skills"));
    }

    #[test]
    fn web_kinds_cover_the_web_menu() {
        // Exactly the names the web frontend dispatches on are offered: a
        // missing one can never be reached from the input, an extra one is dead
        let mut offered: Vec<&str> = SLASH_COMMANDS
            .iter()
            .filter(|c| c.web != WebCommandKind::Hidden)
            .map(|c| c.name)
            .collect();
        offered.sort_unstable();
        let mut dispatchable = [
            "plan", "yolo", "compact", "effort", "skills", "mcp", "stats", "models",
        ];
        dispatchable.sort_unstable();
        assert_eq!(offered, dispatchable);
    }

    #[test]
    fn web_command_kind_wire_values() {
        assert_eq!(WebCommandKind::Hidden.as_str(), None);
        assert_eq!(WebCommandKind::View.as_str(), Some("view"));
        assert_eq!(WebCommandKind::Setting.as_str(), Some("setting"));
    }

    #[test]
    fn builtins_only_keeps_init_resolvable() {
        let reg = CommandRegistry::builtins_only(Path::new("/nonexistent/work/dir"));
        assert_eq!(reg.list().len(), 1);
        assert!(reg.find(INIT_COMMAND_NAME).is_some());
        assert_eq!(
            reg.expand_for_send("/init", true),
            PromptExpansion::InitBlockedInPlanMode
        );
    }

    #[test]
    fn slash_command_names_unique() {
        let mut names: Vec<&str> = SLASH_COMMANDS.iter().map(|c| c.name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(names.len(), before, "duplicate UI command names");
    }

    #[test]
    fn every_listed_ui_command_matches() {
        let reg = empty_registry();
        for cmd in SLASH_COMMANDS {
            assert!(
                matches!(
                    match_command(&format!("/{}", cmd.name), &reg),
                    Some(MatchedCommand::Ui { .. })
                ),
                "{} must resolve to a UI command",
                cmd.name
            );
        }
    }

    #[test]
    fn busy_runnable_excludes_context_swaps_and_compact() {
        let reg = empty_registry();
        for name in ["new", "sessions", "compact"] {
            match match_command(&format!("/{name}"), &reg) {
                Some(MatchedCommand::Ui { cmd, .. }) => {
                    assert!(!cmd.runnable_while_busy(), "{name} must wait for the run")
                }
                _ => panic!("{name} must be a UI command"),
            }
        }
        // Panels, pickers and mode toggles run mid-run; /exit mirrors Ctrl+D
        for name in [
            "plan", "models", "effort", "skills", "mcp", "tasks", "stats", "share", "yolo", "exit",
        ] {
            match match_command(&format!("/{name}"), &reg) {
                Some(MatchedCommand::Ui { cmd, .. }) => {
                    assert!(cmd.runnable_while_busy(), "{name} must be runnable mid-run")
                }
                _ => panic!("{name} must be a UI command"),
            }
        }
    }

    #[test]
    fn expand_for_send_passthrough_plain_message() {
        let reg = registry_with("review", "Review:\n$ARGUMENTS");
        assert_eq!(
            reg.expand_for_send("hello there", false),
            PromptExpansion::NotACommand
        );
        assert_eq!(
            reg.expand_for_send("/unknown cmd", false),
            PromptExpansion::NotACommand
        );
    }

    #[test]
    fn expand_for_send_renders_custom_command() {
        let reg = registry_with("review", "Review:\n$ARGUMENTS");
        assert_eq!(
            reg.expand_for_send("/review src/main.rs", false),
            PromptExpansion::Rendered("Review:\nsrc/main.rs".to_string())
        );
        // Plan mode does not gate ordinary prompt commands
        assert_eq!(
            reg.expand_for_send("/review x", true),
            PromptExpansion::Rendered("Review:\nx".to_string())
        );
    }

    #[test]
    fn expand_for_send_blocks_init_only_in_plan_mode() {
        let init = CommandRegistry {
            commands: vec![Box::new(BuiltinPromptCommand {
                name: INIT_COMMAND_NAME,
                description: "",
                template: "write AGENTS.md".to_string(),
            })],
        };
        assert_eq!(
            init.expand_for_send("/init", false),
            PromptExpansion::Rendered("write AGENTS.md".to_string())
        );
        assert_eq!(
            init.expand_for_send("/init", true),
            PromptExpansion::InitBlockedInPlanMode
        );
    }

    #[test]
    fn parses_frontmatter() {
        let raw = "---\ndescription: review code\n---\nPlease review:\n$ARGUMENTS";
        let (desc, body) = parse_command_md(raw).unwrap();
        assert_eq!(desc, "review code");
        assert_eq!(body, "Please review:\n$ARGUMENTS");
    }

    #[test]
    fn parses_without_frontmatter() {
        let raw = "Just a template with $ARGUMENTS";
        let (desc, body) = parse_command_md(raw).unwrap();
        assert_eq!(desc, "");
        assert_eq!(body, "Just a template with $ARGUMENTS");
    }

    #[test]
    fn builtin_renders_arguments() {
        let cmd = BuiltinPromptCommand {
            name: "test",
            description: "test desc",
            template: "Do: $ARGUMENTS".to_string(),
        };
        assert_eq!(cmd.render("hello world"), "Do: hello world");
    }

    #[test]
    fn builtin_renders_no_placeholder() {
        let cmd = BuiltinPromptCommand {
            name: "test",
            description: "test desc",
            template: "Static content".to_string(),
        };
        assert_eq!(cmd.render("ignored"), "Static content");
    }

    #[test]
    fn discover_includes_builtin_init() {
        let tmp =
            std::env::temp_dir().join(format!("hailux-command-init-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();

        let registry = CommandRegistry::discover(&tmp).unwrap();
        let cmd = registry.find(INIT_COMMAND_NAME).expect("init command");
        assert_eq!(cmd.description(), "生成 AGENTS.md 总结当前项目");
        assert!(cmd.render("").contains(&tmp.display().to_string()));
        assert!(cmd.render("只生成精简版").contains("只生成精简版"));

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn project_command_overrides_builtin_init() {
        let tmp =
            std::env::temp_dir().join(format!("hailux-command-init-test-{}", uuid::Uuid::new_v4()));
        let cmd_dir = tmp.join(CONFIG_DIR_NAME).join(COMMAND_DIR_NAME);
        std::fs::create_dir_all(&cmd_dir).unwrap();
        std::fs::write(
            cmd_dir.join("init.md"),
            "---\ndescription: project init\n---\nProject: $ARGUMENTS",
        )
        .unwrap();

        let registry = CommandRegistry::discover(&tmp).unwrap();
        let cmd = registry.find(INIT_COMMAND_NAME).unwrap();
        assert_eq!(cmd.description(), "project init");
        assert_eq!(cmd.render("x"), "Project: x");

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn custom_command_render() {
        let cmd = CustomCommand {
            name: "review".to_string(),
            description: "review".to_string(),
            template: "Review this:\n$ARGUMENTS".to_string(),
            source_path: PathBuf::from("/tmp/review.md"),
        };
        assert_eq!(cmd.render("src/main.rs"), "Review this:\nsrc/main.rs");
    }

    #[test]
    fn discover_finds_project_level_command() {
        let tmp =
            std::env::temp_dir().join(format!("hailux-command-test-{}", uuid::Uuid::new_v4()));
        let cmd_dir = tmp.join(CONFIG_DIR_NAME).join(COMMAND_DIR_NAME);
        std::fs::create_dir_all(&cmd_dir).unwrap();
        std::fs::write(
            cmd_dir.join("review.md"),
            "---\ndescription: code review\n---\nReview:\n$ARGUMENTS",
        )
        .unwrap();

        let registry = CommandRegistry::discover(&tmp).unwrap();
        assert!(registry.find("review").is_some());
        assert_eq!(
            registry.find("review").unwrap().description(),
            "code review"
        );
        assert_eq!(
            registry.find("review").unwrap().render("main.rs"),
            "Review:\nmain.rs"
        );

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn project_overrides_global() {
        let tmp = std::env::temp_dir().join(format!(
            "hailux-command-override-test-{}",
            uuid::Uuid::new_v4()
        ));
        let global_dir = tmp
            .join("global")
            .join(CONFIG_DIR_NAME)
            .join(COMMAND_DIR_NAME);
        let project_dir = tmp
            .join("project")
            .join(CONFIG_DIR_NAME)
            .join(COMMAND_DIR_NAME);
        std::fs::create_dir_all(&global_dir).unwrap();
        std::fs::create_dir_all(&project_dir).unwrap();

        std::fs::write(
            global_dir.join("test.md"),
            "---\ndescription: global\n---\nGlobal: $ARGUMENTS",
        )
        .unwrap();
        std::fs::write(
            project_dir.join("test.md"),
            "---\ndescription: project\n---\nProject: $ARGUMENTS",
        )
        .unwrap();

        let registry =
            CommandRegistry::discover_from(&tmp.join("project"), Some(&tmp.join("global")))
                .unwrap();
        let cmd = registry.find("test").unwrap();
        assert_eq!(cmd.description(), "project");
        assert_eq!(cmd.render("x"), "Project: x");

        std::fs::remove_dir_all(&tmp).ok();
    }
}
