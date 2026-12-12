use std::collections::HashSet;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Component, Path, PathBuf};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

use crate::error::{Error, Result};
use crate::packs;

const CONFIG_TEMPLATE: &str = include_str!("../templates/config.toml");
const WORKSPACE_TEMPLATE: &str = include_str!("../templates/cyber.toml");

pub fn home() -> PathBuf {
    crate::names::home_choice_from_env(user_home().as_deref())
        .expect("cannot find the home directory; set HOME")
        .path
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Config {
    #[serde(skip)]
    pub home: PathBuf,
    #[serde(default)]
    pub workspace: Option<PathBuf>,
    #[serde(default = "default_transcript_roots")]
    pub transcript_roots: Vec<String>,
    #[serde(default)]
    pub exclude_roots: Vec<String>,
    #[serde(default = "default_model_command")]
    pub model_command: Vec<String>,
    #[serde(
        default = "default_ingest_interval_minutes",
        deserialize_with = "at_least_one"
    )]
    pub ingest_interval_minutes: u64,
    #[serde(default = "default_dream_at", deserialize_with = "clock_time")]
    pub dream_at: String,
    #[serde(default)]
    pub reviewer_command_override: Option<Vec<String>>,
    #[serde(default)]
    pub runners: toml::Table,
    #[serde(default)]
    pub roles: toml::Table,
    #[serde(default)]
    pub fallback: toml::Table,
    #[serde(default)]
    pub member: Option<String>,
    #[serde(default)]
    pub share_lessons: Option<String>,
    #[serde(flatten)]
    pub remember: Remember,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Remember {
    #[serde(default)]
    pub auto_keep: bool,
    #[serde(default)]
    pub memory_sources: Vec<String>,
    #[serde(default)]
    pub memory_sources_off: Vec<String>,
    #[serde(default)]
    pub rules_budget_bytes: Option<usize>,
    #[serde(default)]
    pub reinject_every: Option<usize>,
    #[serde(default)]
    pub chip_defaults: Vec<String>,
    #[serde(default)]
    pub loadout_defaults: Vec<String>,
    #[serde(default)]
    pub scorecard_holdout: bool,
}

pub const RULES_BUDGET_BYTES: usize = 2000;
pub const REINJECT_EVERY: usize = 5;

impl Remember {
    pub fn rules_budget(&self) -> usize {
        self.rules_budget_bytes.unwrap_or(RULES_BUDGET_BYTES)
    }

    pub fn reinject_every(&self) -> usize {
        self.reinject_every.unwrap_or(REINJECT_EVERY).max(1)
    }
}

pub fn default_transcript_roots() -> Vec<String> {
    vec![
        "~/.claude*/projects".into(),
        "~/.codex/sessions".into(),
        crate::adapters::dsh::DEFAULT_ROOT.into(),
        crate::adapters::opencode::default_root(),
        crate::adapters::muse::default_root(),
        crate::adapters::command_code::DEFAULT_ROOT.into(),
        crate::adapters::cursor::DEFAULT_ROOT.into(),
        crate::adapters::gemini::DEFAULT_ROOT.into(),
    ]
}

pub fn default_model_command() -> Vec<String> {
    [
        "claude",
        "-p",
        "--no-session-persistence",
        "--setting-sources",
        "",
        "--tools",
        "",
        "--strict-mcp-config",
        "--system-prompt",
        "{system_prompt}",
        "--output-format",
        "json",
    ]
    .map(String::from)
    .to_vec()
}

fn default_ingest_interval_minutes() -> u64 {
    10
}

pub const DREAM_AT: &str = "03:30";

fn default_dream_at() -> String {
    DREAM_AT.into()
}

impl Config {
    pub fn load() -> Result<Config> {
        Self::load_in(&home())
    }

    pub fn load_quiet_in(home: &Path) -> Result<Config> {
        Self::load_with(home, false)
    }

    pub fn load_in(home: &Path) -> Result<Config> {
        Self::load_with(home, true)
    }

    fn load_with(home: &Path, tighten: bool) -> Result<Config> {
        let path = home.join("config.toml");
        if let Err(e) = fs::metadata(&path) {
            if e.kind() == io::ErrorKind::NotFound {
                return Err(Error::NotSetUp(path));
            }
        }
        if let Some(old) = tighten.then(|| crate::perms::tighten_home(home)).flatten() {
            eprintln!(
                "cyber: {} was open to other accounts (mode {old:o}); it is 0700 now. \
                 cyber doctor lists files inside that are still readable by others.",
                home.display()
            );
        }
        let mut config: Config = toml::from_str(&read(&path)?)?;
        config.home = home.to_path_buf();
        if let Some(workspace) = &mut config.workspace {
            if let Some(text) = workspace.to_str() {
                *workspace = PathBuf::from(expand_tilde(text));
            }
            if !workspace.is_absolute() {
                let err = io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "workspace must be an absolute path, found {}",
                        workspace.display()
                    ),
                );
                return Err(Error::io_at(&path, err));
            }
        }
        for root in &mut config.transcript_roots {
            *root = expand_tilde(root);
        }
        for root in &mut config.exclude_roots {
            *root = expand_tilde(root);
        }
        Ok(config)
    }

    pub fn defaults_in(home: &Path) -> Config {
        let mut cfg: Config = toml::from_str("").expect("an empty configuration loads");
        cfg.home = home.to_path_buf();
        cfg
    }

    pub fn workspace_dir(&self) -> Result<&Path> {
        self.workspace.as_deref().ok_or(Error::NoWorkspace)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Workspace {
    #[serde(skip)]
    pub root: PathBuf,
    #[serde(deserialize_with = "inside_workspace")]
    pub notes_dir: PathBuf,
    #[serde(deserialize_with = "inside_workspace")]
    pub entry_note: PathBuf,
    #[serde(default)]
    pub required_notes: Vec<PathBuf>,
    #[serde(default = "default_budget_bytes")]
    pub budget_bytes: usize,
    #[serde(default)]
    pub log_path: PathBuf,
    #[serde(default)]
    pub sample_tasks: Vec<String>,
    #[serde(default)]
    pub passes_off: Vec<String>,
    #[serde(default = "default_true")]
    pub lessons: bool,
    #[serde(default, deserialize_with = "optional_at_least_one")]
    pub snapshot_keep_days: Option<u32>,
    #[serde(default, deserialize_with = "log_note_patterns")]
    pub log_notes: Option<Vec<String>>,
    #[serde(default)]
    pub min_cyber_version: Option<String>,
    #[serde(default)]
    pub workspace_id: Option<String>,
    #[serde(default, deserialize_with = "optional_inside_workspace")]
    pub guard_note: Option<PathBuf>,
    #[serde(default)]
    pub guard: GuardSettings,
    #[serde(default)]
    pub team: TeamSettings,
    #[serde(skip)]
    pub unknown_keys: Vec<String>,
    #[serde(skip)]
    pub file_values: Option<crate::accept::Values>,
    #[serde(skip)]
    pub waiting: Vec<crate::accept::Waiting>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct GuardSettings {
    #[serde(default)]
    pub fail: Option<crate::accept::Fail>,
    #[serde(default, deserialize_with = "optional_timeout")]
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct TeamSettings {
    #[serde(default)]
    pub inbox: Option<crate::accept::Inbox>,
}

pub const TABLE_KEYS: [(&str, &[&str]); 2] =
    [("guard", &["fail", "timeout_ms"]), ("team", &["inbox"])];

fn optional_timeout<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<u64>, D::Error> {
    match Option::<u64>::deserialize(deserializer)? {
        Some(ms) if !(1..=60_000).contains(&ms) => {
            Err(D::Error::custom("must be from 1 to 60000 milliseconds"))
        }
        ms => Ok(ms),
    }
}

fn optional_inside_workspace<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<PathBuf>, D::Error> {
    match Option::<PathBuf>::deserialize(deserializer)? {
        Some(path) if !stays_inside(&path) => Err(D::Error::custom(format!(
            "must be relative to the workspace and without `..`, found {}",
            path.display()
        ))),
        path => Ok(path),
    }
}

fn default_true() -> bool {
    true
}

fn optional_at_least_one<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<u32>, D::Error> {
    match Option::<u32>::deserialize(deserializer)? {
        Some(0) => Err(D::Error::custom("must be at least 1")),
        days => Ok(days),
    }
}

fn log_note_patterns<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Vec<String>>, D::Error> {
    let patterns = Option::<Vec<String>>::deserialize(deserializer)?;
    if let Some(patterns) = &patterns {
        crate::log_notes::check_patterns(patterns).map_err(D::Error::custom)?;
    }
    Ok(patterns)
}

fn default_budget_bytes() -> usize {
    crate::DEFAULT_CONTEXT_BUDGET
}

fn inside_workspace<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<PathBuf, D::Error> {
    let path = PathBuf::deserialize(deserializer)?;
    if stays_inside(&path) {
        Ok(path)
    } else {
        Err(D::Error::custom(format!(
            "must be relative to the workspace and without `..`, found {}",
            path.display()
        )))
    }
}

fn at_least_one<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<u64, D::Error> {
    match u64::deserialize(deserializer)? {
        0 => Err(D::Error::custom("must be at least 1")),
        minutes => Ok(minutes),
    }
}

fn clock_time<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<String, D::Error> {
    let text = String::deserialize(deserializer)?;
    if is_clock_time(&text) {
        Ok(text)
    } else {
        Err(D::Error::custom(format!(
            "must be HH:MM from 00:00 to 23:59, found {text:?}"
        )))
    }
}

pub(crate) fn is_clock_time(text: &str) -> bool {
    let Some((hour, minute)) = text.split_once(':') else {
        return false;
    };
    let two_digits = |part: &str| part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit());
    two_digits(hour)
        && two_digits(minute)
        && hour.parse::<u8>().is_ok_and(|h| h < 24)
        && minute.parse::<u8>().is_ok_and(|m| m < 60)
}

pub(crate) fn stays_inside(path: &Path) -> bool {
    path.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

pub const WORKSPACE_KEYS: [&str; 15] = [
    "notes_dir",
    "entry_note",
    "required_notes",
    "budget_bytes",
    "log_path",
    "sample_tasks",
    "passes_off",
    "lessons",
    "snapshot_keep_days",
    "log_notes",
    "min_cyber_version",
    "workspace_id",
    "guard_note",
    "guard",
    "team",
];

pub const CYBER_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim().trim_start_matches('v');
    let core = text.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let mut next = || parts.next()?.parse::<u64>().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

impl Workspace {
    pub fn write_refusal(&self) -> Option<String> {
        let file = self.cyber_dir().join("cyber.toml");
        if let Some(floor) = &self.min_cyber_version {
            let ours = parse_version(CYBER_VERSION);
            match parse_version(floor) {
                None => {
                    return Some(format!(
                        "{} sets min_cyber_version = {floor:?}, which this cyber ({CYBER_VERSION}) cannot read; update cyber",
                        file.display()
                    ))
                }
                Some(needed) if ours.is_some_and(|ours| ours < needed) => {
                    return Some(format!(
                        "{} needs cyber {floor} or newer (min_cyber_version); this is {CYBER_VERSION}. Update cyber before it writes here or calls a model.",
                        file.display()
                    ))
                }
                Some(_) => {}
            }
        }
        if !self.unknown_keys.is_empty() {
            return Some(format!(
                "{} has settings this cyber ({CYBER_VERSION}) does not know: {}. A newer cyber wrote them; update cyber before it writes here or calls a model.",
                file.display(),
                self.unknown_keys.join(", ")
            ));
        }
        None
    }

    pub fn check_can_write(&self) -> Result<()> {
        match self.write_refusal() {
            Some(why) => Err(Error::Refused(why)),
            None => Ok(()),
        }
    }

    pub fn notes_root(&self) -> PathBuf {
        self.root.join(&self.notes_dir)
    }

    pub fn cyber_dir(&self) -> PathBuf {
        self.root.join(".cyber")
    }

    pub fn load(config: &Config) -> Result<Workspace> {
        let root = config.workspace_dir()?;
        let path = root.join(".cyber").join("cyber.toml");
        let mut ws = Self::parse(&read(&path)?, root)?;
        crate::accept::apply(&config.home, &mut ws);
        Ok(ws)
    }

    pub fn load_read_only(config: &Config) -> Result<Workspace> {
        let root = config.workspace_dir()?;
        let path = root.join(".cyber").join("cyber.toml");
        let mut ws = Self::parse(&read(&path)?, root)?;
        crate::accept::apply_read_only(&config.home, &mut ws);
        Ok(ws)
    }

    pub fn load_optional_read_only(config: &Config) -> Result<Option<Workspace>> {
        match config.workspace {
            None => Ok(None),
            Some(_) => Self::load_read_only(config).map(Some),
        }
    }

    pub fn guard_note_path(&self) -> PathBuf {
        match &self.guard_note {
            Some(p) => self.root.join(p),
            None => self.notes_root().join("Guard.md"),
        }
    }

    pub fn load_optional(config: &Config) -> Result<Option<Workspace>> {
        match config.workspace {
            None => Ok(None),
            Some(_) => Self::load(config).map(Some),
        }
    }

    fn parse(text: &str, root: &Path) -> Result<Workspace> {
        let mut workspace: Workspace = toml::from_str(text)?;
        workspace.root = root.to_path_buf();
        if let Ok(table) = text.parse::<toml::Table>() {
            for (key, value) in &table {
                if !WORKSPACE_KEYS.contains(&key.as_str()) {
                    workspace.unknown_keys.push(key.clone());
                    continue;
                }
                let known = TABLE_KEYS.iter().find(|(t, _)| t == key).map(|(_, k)| *k);
                if let (Some(known), Some(inner)) = (known, value.as_table()) {
                    workspace.unknown_keys.extend(
                        inner
                            .keys()
                            .filter(|k| !known.contains(&k.as_str()))
                            .map(|k| format!("{key}.{k}")),
                    );
                }
            }
        }
        if workspace.log_path.as_os_str().is_empty() {
            workspace.log_path = workspace.notes_dir.join("Session log.md");
        }
        Ok(workspace)
    }
}

#[derive(Debug, Clone, Default)]
pub struct InitOptions {
    pub workspace: Option<PathBuf>,
    pub notes_dir: Option<String>,
    pub entry_note: Option<String>,
    pub add_roots: Vec<String>,
    pub force: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitReport {
    pub workspace: Option<PathBuf>,
    pub written: Vec<PathBuf>,
    pub kept: Vec<PathBuf>,
    pub updated: Vec<PathBuf>,
}

pub const PER_PERSON: [&str; 4] = ["snapshots/", "sessions/", "reports/", "dream-state.json"];

pub fn ensure_git_rules(ws: &Workspace) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
    let notes_dir = git_path(&ws.notes_dir);
    let log = git_path(&ws.log_path);
    let attribute = format!("/{notes_dir}/**/*.md");
    let attribute = if attribute.contains(' ') {
        format!(
            "\"{}\" merge=union",
            attribute.replace('\\', "\\\\").replace('"', "\\\"")
        )
    } else {
        format!("{attribute} merge=union")
    };
    let wanted: [(PathBuf, Vec<String>); 3] = [
        (
            ws.cyber_dir().join(".gitignore"),
            PER_PERSON.iter().map(|l| (*l).to_owned()).collect(),
        ),
        (ws.root.join(".gitignore"), vec![format!("/{log}")]),
        (ws.root.join(".gitattributes"), vec![attribute]),
    ];
    let mut created = Vec::new();
    let mut updated = Vec::new();
    for (path, lines) in wanted {
        let existing = match fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(Error::io_at(&path, e)),
        };
        let have: HashSet<&str> = existing
            .as_deref()
            .unwrap_or("")
            .lines()
            .map(str::trim)
            .collect();
        let missing: Vec<&String> = lines
            .iter()
            .filter(|l| !have.contains(l.as_str()))
            .collect();
        if missing.is_empty() {
            continue;
        }
        let mut text = existing.clone().unwrap_or_default();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        for line in missing {
            text.push_str(line);
            text.push('\n');
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io_at(parent, e))?;
        }
        crate::util::write_atomic(&path, text.as_bytes())?;
        if existing.is_some() {
            updated.push(path);
        } else {
            created.push(path);
        }
    }
    Ok((created, updated))
}

fn git_path(path: &Path) -> String {
    let text = path
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/");
    let mut out = String::new();
    for c in text.trim_start_matches("./").chars() {
        if matches!(c, '*' | '?' | '[' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    if out.starts_with('#') || out.starts_with('!') {
        out.insert(0, '\\');
    }
    out
}

const NO_WORKSPACE_LINE: &str =
    "# workspace = none yet: `cyber init --notes-dir <dir> --entry-note <note>` sets it";

pub fn init(options: InitOptions) -> Result<InitReport> {
    init_in(&home(), options)
}

pub fn init_in(home: &Path, options: InitOptions) -> Result<InitReport> {
    let names = match (options.notes_dir.as_deref(), options.entry_note.as_deref()) {
        (Some(notes_dir), Some(entry_note)) => Some((notes_dir, entry_note)),
        (None, None) => None,
        _ => {
            return Err(invalid(
                "--notes-dir and --entry-note must be given together".into(),
            ))
        }
    };
    if let Some((notes_dir, entry_note)) = names {
        for (flag, value) in [("--notes-dir", notes_dir), ("--entry-note", entry_note)] {
            if !stays_inside(Path::new(value)) {
                return Err(invalid(format!(
                    "{flag} must be relative to the workspace and without `..`, found {value}"
                )));
            }
        }
    }
    for root in &options.add_roots {
        if !(Path::new(root).is_absolute() || root.starts_with("~/")) {
            return Err(invalid(format!(
                "--add-root must be an absolute path or start with ~/, found {root}"
            )));
        }
    }
    let given = match options.workspace {
        Some(path) => Some(path),
        None => {
            let cwd = std::env::current_dir()?;
            let cloned =
                options.add_roots.is_empty() && cwd.join(".cyber").join("cyber.toml").is_file();
            (names.is_some() || cloned).then_some(cwd)
        }
    };
    let workspace = match given {
        Some(given) => {
            let workspace = fs::canonicalize(&given).map_err(|e| Error::io_at(&given, e))?;
            if !workspace.is_dir() {
                return Err(invalid(format!(
                    "workspace is not a directory: {}",
                    workspace.display()
                )));
            }
            if workspace.to_str().is_none() {
                return Err(invalid(format!(
                    "workspace path is not UTF-8: {}",
                    workspace.display()
                )));
            }
            Some(workspace)
        }
        None => None,
    };

    let config_path = home.join("config.toml");
    let existing = if config_path.exists() && !options.force {
        let text = read(&config_path)?;
        let config: Config = toml::from_str(&text)?;
        if let Some(root) = workspace.as_ref().filter(|root| {
            names.is_none()
                && options.add_roots.is_empty()
                && root.join(".cyber").join("cyber.toml").is_file()
                && config
                    .workspace
                    .as_ref()
                    .and_then(|w| fs::canonicalize(w).ok())
                    .is_some_and(|w| &w == *root)
        }) {
            let mut report = InitReport {
                workspace: Some(root.clone()),
                written: Vec::new(),
                kept: vec![root.join(".cyber"), config_path.clone()],
                updated: Vec::new(),
            };
            git_rules(root, &mut report)?;
            return Ok(report);
        }
        let adds_workspace = workspace.is_some() && config.workspace.is_none();
        if (config.workspace.is_some() && workspace.is_some())
            || (!adds_workspace && options.add_roots.is_empty())
        {
            return Err(exists(&config_path));
        }
        Some(text)
    } else {
        None
    };
    let cyber_dir = workspace.as_ref().map(|w| w.join(".cyber"));
    let create = match (&cyber_dir, names) {
        (None, _) => None,
        (Some(dir), None) if !dir.exists() => {
            return Err(invalid(format!(
                "{} does not exist; --notes-dir and --entry-note are required to create it",
                dir.display()
            )))
        }
        (Some(dir), Some(names)) if !dir.exists() || options.force => Some(names),
        (Some(_), None) => None,
        (Some(dir), Some(_)) => return Err(exists(dir)),
    };

    let mut report = InitReport {
        workspace: workspace.clone(),
        written: Vec::new(),
        kept: Vec::new(),
        updated: Vec::new(),
    };
    if let (Some(root), Some(cyber_dir)) = (&workspace, &cyber_dir) {
        match create {
            Some((notes_dir, entry_note)) => {
                fs::create_dir_all(cyber_dir).map_err(|e| Error::io_at(cyber_dir, e))?;
                let settings = WORKSPACE_TEMPLATE
                    .replace("{{notes_dir}}", &toml_escape(notes_dir))
                    .replace("{{entry_note}}", &toml_escape(entry_note))
                    .replace("{{workspace_id}}", &ulid::Ulid::generate().to_string());
                let settings_path = cyber_dir.join("cyber.toml");
                write_file(&settings_path, &settings, options.force)?;
                let gitignore = cyber_dir.join(".gitignore");
                write_file(&gitignore, &(PER_PERSON.join("\n") + "\n"), options.force)?;
                report.written.extend([settings_path, gitignore]);
                report.written.extend(packs::write_core_pack(root)?);
            }
            None => report.kept.push(cyber_dir.clone()),
        }
        git_rules(root, &mut report)?;
    }
    let workspace_text = workspace.as_deref().and_then(Path::to_str);
    match existing {
        Some(text) => {
            let mut text = text;
            if let Some(path) = workspace_text {
                text = with_workspace(&text, path);
            }
            if !options.add_roots.is_empty() {
                text = with_roots(&text, &options.add_roots, &config_path)?;
            }
            crate::util::write_atomic(&config_path, text.as_bytes())?;
        }
        None => {
            let config = new_config_text(workspace_text, &options.add_roots, &config_path)?;
            crate::perms::create_private_dir(home)?;
            write_file(&config_path, &config, options.force)?;
        }
    }
    report.written.push(config_path);
    Ok(report)
}

fn new_config_text(
    workspace_text: Option<&str>,
    add_roots: &[String],
    config_path: &Path,
) -> Result<String> {
    let workspace_line = match workspace_text {
        Some(path) => format!("workspace = \"{}\"", toml_escape(path)),
        None => NO_WORKSPACE_LINE.to_owned(),
    };
    let mut config = CONFIG_TEMPLATE.replace("workspace = \"{{workspace}}\"", &workspace_line);
    let opencode = crate::adapters::opencode::default_root();
    if opencode != crate::adapters::opencode::DEFAULT_ROOT {
        config = config.replace(
            &format!("\"{}\"", crate::adapters::opencode::DEFAULT_ROOT),
            &format!("\"{}\"", toml_escape(&opencode)),
        );
    }
    let muse = crate::adapters::muse::default_root();
    if muse != crate::adapters::muse::DEFAULT_ROOT {
        config = config.replace(
            &format!("\"{}\"", crate::adapters::muse::DEFAULT_ROOT),
            &format!("\"{}\"", toml_escape(&muse)),
        );
    }
    if !add_roots.is_empty() {
        config = with_roots(&config, add_roots, config_path)?;
    }
    Ok(config)
}

pub fn ensure_in(home: &Path) -> Result<bool> {
    let path = home.join("config.toml");
    if path.exists() {
        return Ok(false);
    }
    let text = new_config_text(None, &[], &path)?;
    crate::perms::create_private_dir(home)?;
    write_file(&path, &text, false)?;
    Ok(true)
}

fn git_rules(root: &Path, report: &mut InitReport) -> Result<()> {
    let path = root.join(".cyber").join("cyber.toml");
    let ws = Workspace::parse(&read(&path)?, root)?;
    let (created, updated) = ensure_git_rules(&ws)?;
    report.written.extend(created);
    report.updated.extend(updated);
    Ok(())
}

fn with_workspace(text: &str, path: &str) -> String {
    let line = format!("workspace = \"{}\"", toml_escape(path));
    if text.lines().any(|l| l == NO_WORKSPACE_LINE) {
        return text
            .lines()
            .map(|l| {
                if l == NO_WORKSPACE_LINE {
                    line.as_str()
                } else {
                    l
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
    }
    insert_top_level(text, &line)
}

fn insert_top_level(text: &str, line: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| {
            let t = l.trim_start();
            !(t.is_empty() || t.starts_with('#'))
        })
        .unwrap_or(lines.len());
    let mut out: Vec<&str> = lines[..at].to_vec();
    out.push(line);
    out.extend_from_slice(&lines[at..]);
    out.join("\n") + "\n"
}

fn with_roots(text: &str, add: &[String], path: &Path) -> Result<String> {
    #[derive(Deserialize)]
    struct Roots {
        transcript_roots: Option<Vec<String>>,
    }
    let current = toml::from_str::<Roots>(text)?.transcript_roots;
    let mut roots = current.clone().unwrap_or_else(default_transcript_roots);
    for root in add {
        if !roots.contains(root) {
            roots.push(root.clone());
        }
    }
    let quoted: Vec<String> = roots
        .iter()
        .map(|r| format!("\"{}\"", toml_escape(r)))
        .collect();
    let line = format!("transcript_roots = [{}]", quoted.join(", "));
    let is_key = |l: &str| {
        l.trim_start()
            .strip_prefix("transcript_roots")
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    };
    match text.lines().find(|l| is_key(l)) {
        None => Ok(insert_top_level(text, &line)),
        Some(found) if found.contains(']') && current.is_some() => Ok(text
            .lines()
            .map(|l| if is_key(l) { line.as_str() } else { l })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"),
        Some(_) => {
            let err = io::Error::new(
                io::ErrorKind::InvalidData,
                "transcript_roots spans several lines; add the folder to it by hand",
            );
            Err(Error::io_at(path, err))
        }
    }
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| Error::io_at(path, e))
}

fn write_file(path: &Path, text: &str, force: bool) -> Result<()> {
    let opened = if force {
        fs::File::create(path)
    } else {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
    };
    let mut file = opened.map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => exists(path),
        _ => Error::io_at(path, e),
    })?;
    file.write_all(text.as_bytes())
        .map_err(|e| Error::io_at(path, e))
}

fn invalid(message: String) -> Error {
    Error::Io(io::Error::new(io::ErrorKind::InvalidInput, message))
}

fn exists(path: &Path) -> Error {
    Error::Io(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!(
            "{} already exists; use --force to overwrite",
            path.display()
        ),
    ))
}

fn toml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out
}

pub const HOME_FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeFormat {
    pub format: u32,
    pub engine: Option<String>,
}

pub fn home_format(home: &Path) -> HomeFormat {
    #[derive(Deserialize)]
    struct Raw {
        format: Option<u32>,
        engine: Option<String>,
    }
    let raw = fs::read_to_string(home.join("format.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Raw>(&t).ok());
    HomeFormat {
        format: raw.as_ref().and_then(|r| r.format).unwrap_or(HOME_FORMAT),
        engine: raw.and_then(|r| r.engine),
    }
}

pub fn expand_tilde_in(path: &str, home: Option<&Path>) -> Option<PathBuf> {
    if path == "~" {
        home.map(Path::to_path_buf)
    } else if let Some(rest) = path.strip_prefix("~/") {
        home.map(|h| h.join(rest))
    } else {
        Some(PathBuf::from(path))
    }
}

pub(crate) fn expand_tilde(value: &str) -> String {
    let home = user_home();
    expand_tilde_in(value, home.as_deref())
        .unwrap_or_else(require_user_home)
        .to_string_lossy()
        .into_owned()
}

pub fn user_home() -> Option<PathBuf> {
    std::env::home_dir()
}

fn require_user_home() -> PathBuf {
    user_home().expect("cannot find the home directory; set HOME")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_format_is_1_unless_format_json_says_otherwise() {
        let home = tempfile::tempdir().unwrap();
        let read = || home_format(home.path());
        assert_eq!(
            read(),
            HomeFormat {
                format: HOME_FORMAT,
                engine: None
            }
        );
        fs::write(
            home.path().join("format.json"),
            r#"{"format": 2, "engine": "1.1.0"}"#,
        )
        .unwrap();
        assert_eq!(
            read(),
            HomeFormat {
                format: 2,
                engine: Some("1.1.0".into())
            }
        );
        fs::write(home.path().join("format.json"), "not json").unwrap();
        assert_eq!(read().format, HOME_FORMAT);
    }

    #[cfg(unix)]
    #[test]
    fn a_quiet_load_leaves_an_open_home_open() {
        use std::os::unix::fs::PermissionsExt as _;
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join("config.toml"), "").unwrap();
        fs::set_permissions(home.path(), fs::Permissions::from_mode(0o755)).unwrap();
        let mode = || fs::metadata(home.path()).unwrap().permissions().mode() & 0o777;
        Config::load_quiet_in(home.path()).unwrap();
        assert_eq!(mode(), 0o755, "the hook leaves it for the next command");
        Config::load_in(home.path()).unwrap();
        assert_eq!(mode(), 0o700);
    }

    #[test]
    fn expand_tilde_in_expands_against_the_given_home() {
        let home = Path::new("/u/me");
        assert_eq!(expand_tilde_in("~", Some(home)), Some(home.to_path_buf()));
        assert_eq!(
            expand_tilde_in("~/x/y", Some(home)),
            Some(PathBuf::from("/u/me/x/y"))
        );
        assert_eq!(
            expand_tilde_in("/abs/x", Some(home)),
            Some(PathBuf::from("/abs/x"))
        );
        assert_eq!(
            expand_tilde_in("/abs/x", None),
            Some(PathBuf::from("/abs/x"))
        );
        assert_eq!(
            expand_tilde_in("~notme/x", None),
            Some(PathBuf::from("~notme/x"))
        );
        assert_eq!(expand_tilde_in("~", None), None);
        assert_eq!(expand_tilde_in("~/x", None), None);
    }

    fn options(workspace: &Path) -> InitOptions {
        InitOptions {
            workspace: Some(workspace.to_path_buf()),
            notes_dir: Some("brain".into()),
            entry_note: Some("brain/START HERE.md".into()),
            add_roots: Vec::new(),
            force: false,
        }
    }

    fn records_config(workspace: &Path) -> Config {
        Config {
            home: PathBuf::new(),
            workspace: Some(workspace.to_path_buf()),
            transcript_roots: vec![
                "~/.claude*/projects".into(),
                "~/.codex/sessions".into(),
                "~/.dsh/sessions".into(),
                crate::adapters::opencode::default_root(),
                crate::adapters::muse::default_root(),
                crate::adapters::command_code::DEFAULT_ROOT.into(),
                crate::adapters::cursor::DEFAULT_ROOT.into(),
                crate::adapters::gemini::DEFAULT_ROOT.into(),
            ],
            exclude_roots: Vec::new(),
            model_command: [
                "claude",
                "-p",
                "--no-session-persistence",
                "--setting-sources",
                "",
                "--tools",
                "",
                "--strict-mcp-config",
                "--system-prompt",
                "{system_prompt}",
                "--output-format",
                "json",
            ]
            .map(String::from)
            .to_vec(),
            ingest_interval_minutes: 10,
            dream_at: "03:30".into(),
            reviewer_command_override: None,
            member: None,
            share_lessons: None,
            remember: Default::default(),
            fallback: Default::default(),
            roles: Default::default(),
            runners: Default::default(),
        }
    }

    fn is_io(err: &Error, kind: io::ErrorKind) -> bool {
        matches!(err, Error::Io(e) if e.kind() == kind)
    }

    #[test]
    fn a_missing_config_says_how_to_start() {
        let home = tempfile::tempdir().unwrap();
        let err = Config::load_in(home.path()).unwrap_err();
        assert!(matches!(err, Error::NotSetUp(_)), "{err}");
        assert!(err.to_string().contains("run cyber"), "{err}");
    }

    #[test]
    fn reviewer_command_override_is_read_but_absent_from_the_template() {
        let home = tempfile::tempdir().unwrap();
        fs::write(
            home.path().join("config.toml"),
            "workspace = \"/w\"\nreviewer_command_override = [\"stub\", \"{system_prompt}\"]\n",
        )
        .unwrap();
        let config = Config::load_in(home.path()).unwrap();
        assert_eq!(
            config.reviewer_command_override,
            Some(vec!["stub".to_owned(), "{system_prompt}".to_owned()])
        );
        assert!(!CONFIG_TEMPLATE.contains("reviewer_command_override"));
        fs::write(home.path().join("config.toml"), "workspace = \"/w\"\n").unwrap();
        assert_eq!(
            Config::load_in(home.path())
                .unwrap()
                .reviewer_command_override,
            None
        );
    }

    #[test]
    fn init_writes_files_that_parse_back_to_the_defaults() {
        let home = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(workspace.path()).unwrap();
        let report = init_in(home.path(), options(workspace.path())).unwrap();
        assert_eq!(report.workspace.as_deref(), Some(root.as_path()));
        assert!(report.kept.is_empty());
        let config_path = home.path().join("config.toml");
        for file in [
            root.join(".cyber/cyber.toml"),
            root.join(".cyber/.gitignore"),
        ] {
            assert!(report.written.contains(&file), "{report:?}");
        }
        for (relative, _) in crate::packs::CORE_PACK {
            let file = root.join(".cyber/packs/core").join(relative);
            assert!(report.written.contains(&file), "{report:?}");
            assert!(file.is_file(), "{}", file.display());
        }
        assert_eq!(crate::packs::load_passes(&root).unwrap().len(), 2);
        assert_eq!(report.written.last(), Some(&config_path));

        let written: Config = toml::from_str(&read(&config_path).unwrap()).unwrap();
        assert_eq!(written, records_config(&root));
        let minimal = format!("workspace = \"{}\"", toml_escape(root.to_str().unwrap()));
        let defaults: Config = toml::from_str(&minimal).unwrap();
        assert_eq!(defaults, records_config(&root));

        let cyber = root.join(".cyber");
        let records_workspace = Workspace {
            root: root.clone(),
            notes_dir: "brain".into(),
            entry_note: "brain/START HERE.md".into(),
            required_notes: vec![],
            budget_bytes: 25600,
            log_path: "brain/Session log.md".into(),
            sample_tasks: vec![],
            passes_off: Vec::new(),
            lessons: true,
            snapshot_keep_days: None,
            log_notes: None,
            min_cyber_version: None,
            unknown_keys: Vec::new(),
            ..Default::default()
        };
        let text = read(&cyber.join("cyber.toml")).unwrap();
        let parsed = Workspace::parse(&text, &root).unwrap();
        assert!(parsed
            .workspace_id
            .as_deref()
            .is_some_and(crate::accept::valid_id));
        assert_eq!(
            Workspace {
                workspace_id: None,
                ..parsed
            },
            records_workspace
        );
        let minimal = "notes_dir = \"brain\"\nentry_note = \"brain/START HERE.md\"\n";
        assert_eq!(Workspace::parse(minimal, &root).unwrap(), records_workspace);
        assert_eq!(
            read(&cyber.join(".gitignore")).unwrap(),
            "snapshots/\nsessions/\nreports/\ndream-state.json\n"
        );

        let err = init_in(home.path(), options(workspace.path())).unwrap_err();
        assert!(is_io(&err, io::ErrorKind::AlreadyExists), "{err}");
        assert!(err.to_string().contains(&config_path.display().to_string()));
    }

    #[test]
    fn every_template_key_follows_a_comment_naming_it() {
        let mut keys = 0;
        for template in [CONFIG_TEMPLATE, WORKSPACE_TEMPLATE] {
            let lines: Vec<&str> = template.lines().collect();
            for (i, line) in lines.iter().enumerate() {
                let Some((key, _)) = line.split_once(" = ") else {
                    continue;
                };
                if key.is_empty() || !key.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                    continue;
                }
                keys += 1;
                let above = if i > 0 { lines[i - 1] } else { "" };
                let named = above.starts_with("# ") && above.contains(&format!("`{key}`"));
                assert!(named, "{line}");
            }
        }
        assert_eq!(keys, 12);
    }

    #[test]
    fn init_keeps_a_cloned_cyber_dir() {
        let home = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let cyber = fs::canonicalize(workspace.path()).unwrap().join(".cyber");
        fs::create_dir(&cyber).unwrap();
        let settings = "notes_dir = \"notes\"\nentry_note = \"notes/index.md\"\n";
        fs::write(cyber.join("cyber.toml"), settings).unwrap();

        let bare = InitOptions {
            workspace: Some(workspace.path().to_path_buf()),
            ..InitOptions::default()
        };
        let report = init_in(home.path(), bare).unwrap();
        let root = cyber.parent().unwrap();
        assert_eq!(
            report.written,
            [
                cyber.join(".gitignore"),
                root.join(".gitignore"),
                root.join(".gitattributes"),
                home.path().join("config.toml")
            ]
        );
        assert_eq!(report.kept, [cyber.as_path()]);
        assert_eq!(read(&cyber.join("cyber.toml")).unwrap(), settings);
        assert_eq!(
            read(&root.join(".gitattributes")).unwrap(),
            "/notes/**/*.md merge=union\n"
        );
        assert_eq!(
            read(&root.join(".gitignore")).unwrap(),
            "/notes/Session log.md\n"
        );
    }

    #[test]
    fn init_adds_only_missing_git_lines_and_refreshes_a_set_up_workspace() {
        let home = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(workspace.path()).unwrap();
        fs::write(root.join(".gitignore"), "target/\n/notes/Session log.md").unwrap();
        fs::write(root.join(".gitattributes"), "*.png binary\n").unwrap();
        let options = InitOptions {
            workspace: Some(root.clone()),
            notes_dir: Some("my notes/#1".into()),
            entry_note: Some("my notes/#1/index.md".into()),
            ..InitOptions::default()
        };
        let report = init_in(home.path(), options).unwrap();
        assert_eq!(
            report.updated,
            [root.join(".gitignore"), root.join(".gitattributes")]
        );
        assert_eq!(
            read(&root.join(".cyber/.gitignore")).unwrap(),
            "snapshots/\nsessions/\nreports/\ndream-state.json\n"
        );
        assert_eq!(
            read(&root.join(".gitignore")).unwrap(),
            "target/\n/notes/Session log.md\n/my notes/#1/Session log.md\n"
        );
        assert_eq!(
            read(&root.join(".gitattributes")).unwrap(),
            "*.png binary\n\"/my notes/#1/**/*.md\" merge=union\n"
        );
        fs::write(root.join(".cyber/.gitignore"), "snapshots/\n").unwrap();
        let again = InitOptions {
            workspace: Some(root.clone()),
            ..InitOptions::default()
        };
        let report = init_in(home.path(), again.clone()).unwrap();
        assert_eq!(report.updated, [root.join(".cyber/.gitignore")]);
        assert!(report.written.is_empty(), "{report:?}");
        let report = init_in(home.path(), again).unwrap();
        assert!(report.updated.is_empty() && report.written.is_empty());
    }

    #[test]
    fn init_needs_both_names_for_a_new_cyber_dir() {
        let home = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let bare = InitOptions {
            workspace: Some(workspace.path().to_path_buf()),
            ..InitOptions::default()
        };
        let half = InitOptions {
            notes_dir: Some("brain".into()),
            ..bare.clone()
        };
        for options in [bare, half] {
            let err = init_in(home.path(), options).unwrap_err();
            assert!(is_io(&err, io::ErrorKind::InvalidInput), "{err}");
        }
        assert!(!home.path().join("config.toml").exists());
    }

    #[test]
    fn force_overwrites_only_what_init_writes() {
        let home = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        init_in(home.path(), options(workspace.path())).unwrap();
        let cyber = fs::canonicalize(workspace.path()).unwrap().join(".cyber");
        fs::create_dir(cyber.join("sessions")).unwrap();
        fs::write(cyber.join("sessions").join("s.json"), "{}").unwrap();

        fs::remove_file(home.path().join("config.toml")).unwrap();
        let err = init_in(home.path(), options(workspace.path())).unwrap_err();
        assert!(is_io(&err, io::ErrorKind::AlreadyExists), "{err}");
        assert!(err.to_string().contains(&cyber.display().to_string()));
        assert!(!home.path().join("config.toml").exists());

        let forced = InitOptions {
            notes_dir: Some("notes".into()),
            force: true,
            ..options(workspace.path())
        };
        let verify = cyber.join("packs/core/passes/verify.toml");
        fs::write(&verify, "edited").unwrap();
        let report = init_in(home.path(), forced).unwrap();
        for file in [
            cyber.join("cyber.toml"),
            cyber.join(".gitignore"),
            verify.clone(),
            home.path().join("config.toml"),
        ] {
            assert!(report.written.contains(&file), "{report:?}");
        }
        assert!(read(&verify)
            .unwrap()
            .starts_with("protocol = \"CYBER_V1\""));
        let text = read(&cyber.join("cyber.toml")).unwrap();
        let settings = Workspace::parse(&text, &cyber).unwrap();
        assert_eq!(settings.notes_dir, Path::new("notes"));
        assert_eq!(read(&cyber.join("sessions").join("s.json")).unwrap(), "{}");
    }

    #[test]
    fn init_needs_a_workspace_directory() {
        let home = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let file = parent.path().join("not-a-directory");
        fs::write(&file, "").unwrap();
        let err = init_in(home.path(), options(&file)).unwrap_err();
        assert!(is_io(&err, io::ErrorKind::InvalidInput), "{err}");
        assert!(!home.path().join("config.toml").exists());
    }

    #[test]
    fn write_file_replaces_only_with_force() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, "kept\n").unwrap();
        let err = write_file(&path, "new\n", false).unwrap_err();
        assert!(is_io(&err, io::ErrorKind::AlreadyExists), "{err}");
        assert_eq!(read(&path).unwrap(), "kept\n");
        write_file(&path, "new\n", true).unwrap();
        assert_eq!(read(&path).unwrap(), "new\n");
    }

    #[test]
    fn init_refuses_names_outside_the_workspace() {
        let home = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        for (notes_dir, entry_note) in [("../brain", "brain/e.md"), ("brain", "/etc/e.md")] {
            let outside = InitOptions {
                notes_dir: Some(notes_dir.into()),
                entry_note: Some(entry_note.into()),
                ..options(workspace.path())
            };
            let err = init_in(home.path(), outside).unwrap_err();
            assert!(is_io(&err, io::ErrorKind::InvalidInput), "{err}");
        }
        assert!(!home.path().join("config.toml").exists());
        assert!(!workspace.path().join(".cyber").exists());
    }

    #[test]
    fn load_rejects_values_the_records_rule_out() {
        let home = tempfile::tempdir().unwrap();
        let load = |text: &str| {
            fs::write(home.path().join("config.toml"), text).unwrap();
            Config::load_in(home.path())
        };
        for bad in [
            "ingest_interval_minutes = 0",
            "dream_at = \"3:30\"",
            "dream_at = \"24:00\"",
            "dream_at = \"03:60\"",
            "dream_at = \"0330\"",
        ] {
            let result = load(&format!("workspace = \"/w\"\n{bad}\n"));
            assert!(matches!(result, Err(Error::Toml(_))), "{bad}: {result:?}");
        }
        let relative = load("workspace = \"relative/w\"\n");
        assert!(
            matches!(&relative, Err(e) if is_io(e, io::ErrorKind::InvalidData)),
            "{relative:?}"
        );
        let edge = "workspace = \"/w\"\ningest_interval_minutes = 1\ndream_at = \"23:59\"\n";
        assert!(load(edge).is_ok());
    }

    #[test]
    fn workspace_paths_stay_inside_the_workspace() {
        let root = Path::new("/w");
        let parse = |notes_dir: &str, entry_note: &str| {
            let text = format!("notes_dir = \"{notes_dir}\"\nentry_note = \"{entry_note}\"\n");
            Workspace::parse(&text, root)
        };
        for (notes_dir, entry_note) in [
            ("../n", "n/e.md"),
            ("/n", "n/e.md"),
            ("n", "../e.md"),
            ("n", "/n/e.md"),
        ] {
            let result = parse(notes_dir, entry_note);
            assert!(
                matches!(result, Err(Error::Toml(_))),
                "{notes_dir} {entry_note}"
            );
        }
        assert!(parse(".", "index.md").is_ok());
        assert!(parse("./brain", "brain/START HERE.md").is_ok());
    }

    #[test]
    fn init_escapes_the_workspace_path() {
        let home = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let workspace = parent.path().join("quote\" and back\\slash");
        fs::create_dir(&workspace).unwrap();
        init_in(home.path(), options(&workspace)).unwrap();
        let text = read(&home.path().join("config.toml")).unwrap();
        let written: Config = toml::from_str(&text).unwrap();
        assert_eq!(
            written.workspace,
            Some(fs::canonicalize(&workspace).unwrap())
        );
    }

    #[test]
    fn a_version_floor_and_unknown_keys_refuse_writes_and_say_why() {
        let root = Path::new("/w");
        let base = "notes_dir = \"n\"\nentry_note = \"n/E.md\"\n";
        let ws = Workspace::parse(base, root).unwrap();
        assert!(ws.write_refusal().is_none());

        let ws = Workspace::parse(&format!("{base}min_cyber_version = \"0.1.0\"\n"), root).unwrap();
        assert!(ws.check_can_write().is_ok());
        let ws =
            Workspace::parse(&format!("{base}min_cyber_version = \"99.0.0\"\n"), root).unwrap();
        let why = ws.write_refusal().unwrap();
        assert!(why.contains("needs cyber 99.0.0 or newer"), "{why}");
        let ws = Workspace::parse(&format!("{base}min_cyber_version = \"soon\"\n"), root).unwrap();
        assert!(ws.write_refusal().unwrap().contains("cannot read"));

        let ws = Workspace::parse(
            &format!("{base}[secrets]\nrunner = \"x\"\n\n[team]\ninbox = \"shared\"\ndreamer = \"alice\"\n"),
            root,
        )
        .unwrap();
        assert_eq!(ws.unknown_keys, ["secrets", "team.dreamer"]);
        assert!(ws
            .write_refusal()
            .unwrap()
            .contains("does not know: secrets, team.dreamer"));
        assert!(matches!(ws.check_can_write(), Err(Error::Refused(_))));
    }

    #[test]
    fn versions_compare_by_their_three_numbers() {
        assert_eq!(parse_version("0.5.0"), Some((0, 5, 0)));
        assert_eq!(parse_version("v1.2.3-rc.1"), Some((1, 2, 3)));
        assert_eq!(parse_version("1.2"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert!(parse_version("0.10.0") > parse_version("0.9.9"));
        assert!(parse_version(CYBER_VERSION).is_some());
    }

    #[test]
    fn load_reads_cyber_home_and_expands_tilde() {
        const TEST: &str = "config::tests::load_reads_cyber_home_and_expands_tilde";
        if !crate::util::rerun::is_child(TEST) {
            let dir = tempfile::tempdir().unwrap();
            let text =
                "workspace = \"~/notes\"\ntranscript_roots = [\"~/.codex/sessions\", \"/var/t\"]\n";
            fs::write(dir.path().join("config.toml"), text).unwrap();
            let _serial = crate::util::serial();
            crate::util::rerun::alone(TEST, &[("CYBER_HOME", dir.path().as_os_str())]);
            return;
        }
        let dir = PathBuf::from(std::env::var_os("CYBER_HOME").unwrap());
        let found = home();
        let loaded = Config::load();

        assert_eq!(found, dir);
        let config = loaded.unwrap();
        assert_eq!(config.home, dir);
        let user = require_user_home();
        assert_eq!(config.workspace, Some(user.join("notes")));
        let codex = user.join(".codex/sessions").to_string_lossy().into_owned();
        assert_eq!(config.transcript_roots, [codex, "/var/t".to_owned()]);
        assert_eq!(config.model_command, default_model_command());
    }

    #[test]
    fn workspace_load_reads_the_config_workspace() {
        let home = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let cyber = workspace.path().join(".cyber");
        fs::create_dir(&cyber).unwrap();
        let text = "notes_dir = \"n\"\nentry_note = \"n/e.md\"\nrequired_notes = [\"n/a.md\"]\n\
                    log_path = \"n/Log.md\"\nsample_tasks = [\"fix the webhook retry\"]\n";
        fs::write(cyber.join("cyber.toml"), text).unwrap();
        let workspace_text = toml_escape(workspace.path().to_str().unwrap());
        let config_text = format!("workspace = \"{workspace_text}\"\n");
        fs::write(home.path().join("config.toml"), config_text).unwrap();

        let config = Config::load_in(home.path()).unwrap();
        assert_eq!(config.home, home.path());
        let loaded = Workspace::load(&config).unwrap();
        assert_eq!(loaded.root, workspace.path());
        assert_eq!(loaded.notes_root(), workspace.path().join("n"));
        assert_eq!(loaded.cyber_dir(), cyber);
        assert_eq!(loaded.required_notes, [PathBuf::from("n/a.md")]);
        assert_eq!(loaded.log_path, Path::new("n/Log.md"));
        assert_eq!(loaded.sample_tasks, ["fix the webhook retry"]);
        assert_eq!(loaded.budget_bytes, crate::DEFAULT_CONTEXT_BUDGET);

        fs::write(cyber.join("cyber.toml"), "notes_dir = \"n\"\n").unwrap();
        assert!(matches!(Workspace::load(&config), Err(Error::Toml(_))));
    }

    #[test]
    fn ensure_in_writes_a_history_only_config_once() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        assert!(ensure_in(&home).unwrap());
        let path = home.join("config.toml");
        let text = read(&path).unwrap();
        assert!(text.contains(NO_WORKSPACE_LINE), "{text}");
        assert!(Config::load_in(&home).unwrap().workspace.is_none());
        fs::write(&path, "exclude_roots = [\"/x\"]\n").unwrap();
        assert!(!ensure_in(&home).unwrap());
        assert_eq!(read(&path).unwrap(), "exclude_roots = [\"/x\"]\n");
    }

    #[test]
    fn init_without_a_workspace_writes_a_history_only_config() {
        let home = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let history = InitOptions {
            add_roots: vec!["/Volumes/Old/claude".into()],
            ..InitOptions::default()
        };
        let report = init_in(home.path(), history).unwrap();
        assert_eq!(report.workspace, None);
        let config_path = home.path().join("config.toml");
        assert_eq!(report.written, std::slice::from_ref(&config_path));
        let text = read(&config_path).unwrap();
        assert!(text.contains(NO_WORKSPACE_LINE), "{text}");
        let config = Config::load_in(home.path()).unwrap();
        assert_eq!(config.workspace, None);
        assert!(matches!(Workspace::load(&config), Err(Error::NoWorkspace)));
        assert_eq!(Workspace::load_optional(&config).unwrap(), None);
        assert_eq!(config.transcript_roots.len(), 9);
        assert_eq!(config.transcript_roots[8], "/Volumes/Old/claude");

        for _ in 0..2 {
            let more = InitOptions {
                add_roots: vec!["~/old-mac/codex".into()],
                ..InitOptions::default()
            };
            init_in(home.path(), more).unwrap();
        }
        let config = Config::load_in(home.path()).unwrap();
        assert_eq!(config.transcript_roots.len(), 10);
        assert!(read(&config_path).unwrap().contains("# `dream_at`"));

        let report = init_in(home.path(), options(workspace.path())).unwrap();
        let root = fs::canonicalize(workspace.path()).unwrap();
        assert_eq!(report.workspace.as_deref(), Some(root.as_path()));
        let config = Config::load_in(home.path()).unwrap();
        assert_eq!(config.workspace.as_deref(), Some(root.as_path()));
        assert_eq!(config.transcript_roots.len(), 10);
        assert_eq!(Workspace::load(&config).unwrap().root, root);
        let text = read(&config_path).unwrap();
        assert!(!text.contains(NO_WORKSPACE_LINE), "{text}");

        let err = init_in(home.path(), options(workspace.path())).unwrap_err();
        assert!(is_io(&err, io::ErrorKind::AlreadyExists), "{err}");
    }

    #[test]
    fn init_refuses_a_relative_root_and_a_bare_rerun() {
        let home = tempfile::tempdir().unwrap();
        let relative = InitOptions {
            add_roots: vec!["old/claude".into()],
            ..InitOptions::default()
        };
        let err = init_in(home.path(), relative).unwrap_err();
        assert!(is_io(&err, io::ErrorKind::InvalidInput), "{err}");
        assert!(!home.path().join("config.toml").exists());
        let bare = InitOptions {
            add_roots: vec!["/t".into()],
            ..InitOptions::default()
        };
        init_in(home.path(), bare).unwrap();
        let again = InitOptions {
            add_roots: vec![],
            ..InitOptions::default()
        };
        let err = init_in(home.path(), again);
        assert!(err.is_err());
    }

    #[test]
    fn a_workspace_line_goes_before_any_table() {
        let text = "# hi\n\n[extra]\nkey = 1\n";
        let out = with_workspace(text, "/w");
        assert_eq!(out, "# hi\n\nworkspace = \"/w\"\n[extra]\nkey = 1\n");
        let parsed: toml::Table = toml::from_str(&out).unwrap();
        assert_eq!(parsed["workspace"].as_str(), Some("/w"));
    }
}
