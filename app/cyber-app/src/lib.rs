pub mod actions;
pub mod data;
pub mod home;
pub mod instincts;
pub mod instincts_view;
pub mod loadout;
pub mod loadout_edit;
pub mod loadout_sheet;
pub mod loadout_view;
pub mod login;
pub mod onboard;
pub mod parts;
pub mod prefs;
pub mod run;
pub mod scenes;
pub mod search;
pub mod settings;
pub mod settings_edit;
pub mod settings_view;
pub mod sheet;
pub mod shell;
pub mod sidebar;
pub mod skill_edit;
pub mod tokens;
pub mod ui;
pub mod welcome;
pub mod welcome_view;
pub mod words;
pub mod zoom;

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::prefs::Preferences as _;
use cyber_core::hooks::AgentDirs;
use rune::{
    App, AppSpec, Cx, El, Key, KeyEvent, Latest, MenuItem, TextEdit, Titlebar, Tx, WakeKey, Waker,
};
use time::OffsetDateTime;

use crate::data::{HomeData, Overview};
use crate::shell::Section;
use crate::ui::error::AppError;
use crate::ui::state::Loadable;

const RELOAD_SECS: f64 = 20.0;
const WAKE_RELOAD: WakeKey = WakeKey::new(1);
const WAKE_TOAST: WakeKey = WakeKey::new(2);
const WAKE_COPIED: WakeKey = WakeKey::new(3);
const WAKE_SEARCH: WakeKey = WakeKey::new(4);
const WAKE_SIZE: WakeKey = WakeKey::new(5);
const WAKE_CLAUDE: WakeKey = WakeKey::new(6);
pub(crate) const WAKE_MAP: WakeKey = WakeKey::new(7);
pub(crate) const WAKE_WELCOME: WakeKey = WakeKey::new(8);

fn after(secs: f64) -> Duration {
    Duration::from_secs_f64(secs.max(0.0))
}
const SIZE_EVERY: Duration = Duration::from_secs(60);

fn size_due(shown: bool, running: bool, last: Option<Instant>, now: Instant) -> bool {
    shown && !running && last.is_none_or(|at| now.duration_since(at) >= SIZE_EVERY)
}

pub struct SearchState {
    pub open: bool,
    pub query: TextEdit,
    pub results: Loadable<search::Results>,
    pub expanded: search::Expanded,
    pub loader: Latest<search::Results>,
    pub selected: usize,
    pub skeleton_shown: bool,
}

impl Default for SearchState {
    fn default() -> Self {
        SearchState {
            open: false,
            query: TextEdit::default(),
            results: Loadable::Ready(search::Results::default()),
            expanded: [false; 3],
            loader: Latest::default().debounce(Duration::from_millis(60)),
            selected: 0,
            skeleton_shown: false,
        }
    }
}

pub type Read = Result<HomeData, AppError>;

pub struct Landed {
    pub read: Read,
    pub same: bool,
    pub editors: Vec<loadout_edit::EditorRead>,
    pub writes: u64,
}

type LastRead = Arc<Mutex<Option<HomeData>>>;

impl Landed {
    fn of(read: Read, wants: &loadout_edit::EditorWants, last: &LastRead) -> Landed {
        let mut last = last.lock().unwrap_or_else(|p| p.into_inner());
        let same = matches!(&read, Ok(new) if last.as_ref() == Some(new));
        *last = read.as_ref().ok().cloned();
        let editors = match &read {
            Ok(d) if !same => d.loadout().filter(|l| l.on).map_or_else(Vec::new, |l| {
                loadout_edit::read_editors(&wants.home, &wants.open, wants.chosen.as_deref(), l)
            }),
            _ => Vec::new(),
        };
        Landed {
            read,
            same,
            editors,
            writes: wants.writes,
        }
    }
}

pub struct State {
    pub section: Section,
    pub data: Loadable<HomeData>,
    pub loader: Latest<Landed>,
    pub last_read: LastRead,
    pub writes: u64,
    pub home: PathBuf,
    pub dirs: AgentDirs,
    pub search: SearchState,
    pub pane: settings_view::Pane,
    pub chip: Option<String>,
    pub loadout_problem: Option<String>,
    pub editors: Vec<loadout_edit::Editor>,
    pub new_chip: Option<loadout_edit::NewChip>,
    pub confirm: Option<loadout_edit::Confirm>,
    pub chips_loader: Latest<Result<PathBuf, loadout_edit::Failure>>,
    pub loadout_loader: Latest<loadout_edit::LoadoutRead>,
    pub open_loader: Latest<loadout_edit::EditorRead>,
    pub opening: Option<String>,
    pub skills_loader: Latest<instincts::Skills>,
    pub toasts: ui::toast::Toasts,
    pub clock: f64,
    pub runner: run::Runner,
    pub read_at: Option<OffsetDateTime>,
    pub person: loadout_edit::Person,
    pub problem: Option<String>,
    pub lookup: cyber_core::skills::Lookup,
    pub claude: Option<skill_edit::Found>,
    pub check_loader: Latest<cyber_core::skills::Check>,
    pub skill_problem: Option<String>,
    pub size: Option<(Instant, Option<u64>)>,
    pub size_loader: Latest<Option<u64>>,
    pub copied: Option<(String, Instant)>,
    pub copy_home: rune_kit::CopyButtonState,
    pub paused: bool,
    pub skeleton: bool,
    pub next_reload: f64,
    pub reread: bool,
    pub asked_read: bool,
    pub home_view: home::HomeView,
    pub parts: bool,
    pub acts: actions::Actions,
    pub appearance: prefs::Appearance,
    pub prefs: std::sync::Arc<dyn prefs::Preferences>,
    pub login_item: std::sync::Arc<dyn login::LoginItem>,
    pub login: settings_edit::LoginRow,
    pub login_loader: settings_edit::LoginLoader,
    pub login_status: Latest<login::Status>,
    pub fields: settings_edit::Fields,
    pub schedule: settings_edit::Schedule,
    pub skill_filter: rune::TextEdit,
    pub sidebar: bool,
    pub sidebar_peek: bool,
    pub narrow: Cell<bool>,
    pub sockets_w: Cell<f32>,
    pub zoom: zoom::Zoom,
    pub zoom_applied: Cell<f32>,
    pub window_points: Cell<(f32, f32)>,
    pub welcome: welcome::Slot,
    pub feed: run::Feed,
    pub skip_after_read: Option<u64>,
}

impl Default for State {
    fn default() -> Self {
        State {
            section: Section::Home,
            data: Loadable::loading(),
            loader: Latest::default(),
            last_read: LastRead::default(),
            writes: 0,
            home: data::home(),
            dirs: AgentDirs::from_env(),
            search: SearchState::default(),
            pane: settings_view::Pane::default(),
            chip: None,
            loadout_problem: None,
            editors: Vec::new(),
            new_chip: None,
            confirm: None,
            chips_loader: Latest::default(),
            loadout_loader: Latest::default(),
            open_loader: Latest::default(),
            opening: None,
            skills_loader: Latest::default(),
            toasts: ui::toast::Toasts::default(),
            clock: 0.0,
            runner: run::Runner::default(),
            read_at: None,
            person: loadout_edit::Person::from_env(),
            problem: None,
            lookup: cyber_core::skills::Lookup::system(),
            claude: None,
            check_loader: Latest::default(),
            skill_problem: None,
            size: None,
            size_loader: Latest::default(),
            copied: None,
            copy_home: rune_kit::CopyButtonState::new(),
            paused: false,
            skeleton: false,
            next_reload: RELOAD_SECS,
            reread: false,
            asked_read: false,
            home_view: home::HomeView::default(),
            parts: false,
            acts: actions::Actions::default(),
            appearance: prefs::Appearance::default(),
            prefs: std::sync::Arc::new(prefs::Memory::default()),
            login_item: std::sync::Arc::new(login::Memory::new(login::Status::Off)),
            login: settings_edit::LoginRow::default(),
            login_loader: Latest::default(),
            login_status: Latest::default(),
            fields: settings_edit::Fields::default(),
            schedule: settings_edit::Schedule::default(),
            skill_filter: rune::TextEdit::default(),
            sidebar: true,
            sidebar_peek: false,
            narrow: Cell::new(false),
            sockets_w: Cell::new(0.0),
            zoom: zoom::Zoom::default(),
            zoom_applied: Cell::new(1.0),
            window_points: Cell::new((0.0, 0.0)),
            welcome: welcome::Slot::None,
            feed: run::Feed::default(),
            skip_after_read: None,
        }
    }
}

impl State {
    pub fn on_this_mac() -> State {
        let mut s = State::default();
        let appearance = *FIRST_APPEARANCE.get_or_init(|| prefs::Defaults.appearance());
        s.take_mac(settings_edit::Mac::this());
        s.appearance = appearance;
        s.sidebar = !s.prefs.sidebar_hidden();
        s.zoom = s.prefs.zoom();
        s.welcome = welcome::Slot::Unasked;
        s
    }
}

impl State {
    pub fn reload(&self) {
        if self.paused || self.loader.is_pending() {
            return;
        }
        let (home, dirs) = (self.home.clone(), self.dirs.clone());
        self.read_with(move || data::load(&home, &dirs, OffsetDateTime::now_utc()));
    }

    pub fn reload_after_write(&mut self) {
        if self.loader.is_pending() && !self.paused {
            self.reread = true;
        } else {
            self.reload();
        }
    }

    fn land_read_answer(&mut self) -> bool {
        let Some(read) = self.loader.take() else {
            return false;
        };
        if std::mem::take(&mut self.reread) {
            self.reload();
            return false;
        }
        let changed = self.take_read(read);
        self.read_login();
        changed
    }

    fn read_with(&self, read: impl FnOnce() -> Read + Send + 'static) {
        let wants = self.editor_wants();
        let last = self.last_read.clone();
        self.loader
            .request((), move |()| Landed::of(read(), &wants, &last));
    }

    pub fn measure_size(&mut self) -> bool {
        let mut changed = false;
        if let Some(n) = self.size_loader.take() {
            self.size = Some((Instant::now(), n));
            changed = true;
        }
        let shown = self.section == Section::Settings && self.pane == settings_view::Pane::Advanced;
        let running = self.size_loader.is_pending();
        if !self.paused && size_due(shown, running, self.size.map(|s| s.0), Instant::now()) {
            let home = self.home.clone();
            self.size_loader
                .request(home, |home| settings::dir_size(&home));
        }
        changed
    }

    pub fn io_pending(&self) -> bool {
        self.loadout_loader.is_pending()
            || self.open_loader.is_pending()
            || self.skills_loader.is_pending()
    }

    pub fn settle_io(&mut self) {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            while self.io_pending() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            self.land_loadout();
            self.land_editor();
            self.land_skills();
            if !self.io_pending() {
                return;
            }
        }
    }

    pub fn home_data(&self) -> Option<&HomeData> {
        self.data.data()
    }

    pub fn home_data_mut(&mut self) -> Option<&mut HomeData> {
        *self.last_read.lock().unwrap_or_else(|p| p.into_inner()) = None;
        self.data.data_mut()
    }

    pub fn overview(&self) -> Option<&Overview> {
        self.home_data().and_then(HomeData::overview)
    }

    pub fn run_action(&mut self, kind: ui::error::ActionKind, tx: &mut Tx) {
        use ui::error::ActionKind;
        match kind {
            ActionKind::RunNow | ActionKind::RunAgain => {
                self.start_dream();
            }
            ActionKind::TryAgain => self.reload(),
            ActionKind::OpenConfig => {
                if let Err(e) = tx.open_path(self.home.join("config.toml")) {
                    let error = ui::error::AppError::new(
                        ui::error::ErrorCode::CommandFailed {
                            args: "open config".to_owned(),
                            code: None,
                        },
                        e.to_string(),
                    );
                    self.toast(ui::toast::Toast::failure(error, None));
                }
            }
            ActionKind::UpdateApp | ActionKind::InstallCyber => {
                if let Err(e) = tx.open_url(ui::error::INSTALL_URL) {
                    let error = ui::error::AppError::new(
                        ui::error::ErrorCode::CommandFailed {
                            args: "open link".to_owned(),
                            code: None,
                        },
                        e.to_string(),
                    );
                    self.toast(ui::toast::Toast::failure(error, None));
                }
            }
            ActionKind::ShowChecks => self.open_checks("home/status/checks", false),
            ActionKind::CheckHooks => self.open_checks("home/status/hooks", true),
            ActionKind::SetUpHooks => {
                self.set_up_hooks();
            }
            ActionKind::SetUpCyber => self.reopen_welcome(),
        }
    }

    fn land_read(&mut self, read: Read) {
        self.data = match (read, std::mem::replace(&mut self.data, Loadable::loading())) {
            (Ok(d), _) => Loadable::Ready(d),
            (Err(e), Loadable::Ready(old) | Loadable::Stale(old, _)) => Loadable::Stale(old, e),
            (Err(e), _) => Loadable::Failed(e),
        };
        self.sync_fields();
    }

    pub fn load_now(&mut self) {
        let read = data::load(&self.home, &self.dirs, OffsetDateTime::now_utc());
        self.land_read(read);
        self.read_login_now();
        self.read_at = Some(shell::local_now());
        self.size = Some((Instant::now(), settings::dir_size(&self.home)));
        self.sync_editors();
        self.sync_map();
    }

    pub fn ask(&mut self) {
        let query = self.search.query.text.trim().to_owned();
        if query.is_empty() {
            self.search.loader.cancel();
            self.search.results = Loadable::Ready(search::Results::default());
            self.search.selected = 0;
            self.search.expanded = [false; 3];
            return;
        }
        let nothing_shown = match &self.search.results {
            Loadable::Ready(r) => r.query.is_empty(),
            Loadable::Failed(_) => true,
            _ => false,
        };
        if nothing_shown {
            self.search.results = Loadable::loading();
        }
        let home = self.home.clone();
        self.search
            .loader
            .request((query, home), |(q, home)| search::search(&home, &q));
    }

    pub fn activate(&mut self, tx: &mut Tx, key: &str, action: &search::Action) {
        match action {
            search::Action::Copy(text) => {
                tx.copy(text.clone());
                self.copied = Some((format!("search/copy/{text}"), Instant::now()));
            }
            search::Action::Open(path) => {
                if let Err(e) = rune::open_path(path) {
                    let error = ui::error::AppError::new(
                        ui::error::ErrorCode::CommandFailed {
                            args: "open note".to_owned(),
                            code: None,
                        },
                        format!("{key}: {e}"),
                    );
                    self.toast(ui::toast::Toast::failure(error, None));
                }
            }
            search::Action::Go(place) => self.go_to(*place),
        }
    }

    pub fn go_to(&mut self, place: search::Place) {
        self.search.open = false;
        match place {
            search::Place::Home => self.go(Section::Home),
            search::Place::Loadout => self.go(Section::Loadout),
            search::Place::Settings => self.go(Section::Settings),
            search::Place::Pane(pane) => {
                self.go(Section::Settings);
                self.pane = pane;
            }
            search::Place::NewChip => {
                self.go(Section::Loadout);
                self.start_new_chip();
            }
            search::Place::ReadAgain => {
                self.asked_read = true;
                self.reload();
            }
            search::Place::ToggleSidebar => self.toggle_sidebar(),
        }
    }

    pub fn activate_selected(&mut self, tx: &mut Tx) {
        let found = {
            let rows = self.shown_rows();
            rows.get(self.search.selected)
                .or(rows.first())
                .map(|i| (i.key.clone(), i.action.clone()))
        };
        if let Some((key, action)) = found {
            self.activate(tx, &key, &action);
        }
    }

    pub fn ask_now(&mut self, query: &str) {
        self.search.query = TextEdit::new(query);
        self.search.results = search::landed(search::search(&self.home, query));
        self.search.selected = 0;
        self.search.expanded = [false; 3];
    }

    pub fn shown_rows(&self) -> Vec<&search::Item> {
        self.search
            .results
            .data()
            .map(|r| r.rows(self.search.expanded))
            .unwrap_or_default()
    }

    pub fn show_more(&mut self, group: usize) {
        self.search.expanded[group] = true;
    }

    pub fn toggle_search(&mut self) {
        self.search.open = !self.search.open;
    }

    pub fn go(&mut self, section: Section) {
        if section != self.section {
            if section == Section::Home {
                self.home_view.tab = None;
                self.home_view.coverage_open = false;
            }
            self.section = section;
        }
    }

    fn key(&mut self, ev: &KeyEvent) -> bool {
        if self.welcome_open() {
            return self.welcome_key(ev);
        }
        if self.modal_open() {
            return self.rules_key(ev);
        }
        if sidebar::is_toggle(ev) {
            self.toggle_sidebar();
            return true;
        }
        if ev.is_command('k') {
            self.toggle_search();
            return true;
        }
        if ev.is_command('r') {
            self.asked_read = true;
            self.reload();
            return true;
        }
        if ev.is_command('2') {
            return true;
        }
        let section = [
            ('1', Section::Home),
            ('3', Section::Loadout),
            ('4', Section::Settings),
            (',', Section::Settings),
        ]
        .into_iter()
        .find(|(key, _)| ev.is_command(*key))
        .map(|(_, section)| section);
        if let Some(section) = section {
            self.go(section);
            self.search.open = false;
            return true;
        }
        if !self.search.open && self.rules_key(ev) {
            return true;
        }
        if self.section == Section::Home && !self.search.open && self.home_key(ev) {
            return true;
        }
        if self.section == Section::Loadout && !self.search.open && self.confirm.is_none() {
            if ev.is_command('s') {
                self.open_save_sheet();
                return true;
            }
            if let Key::Text(t) = &ev.key
                && (t == "n" || t == "N")
                && !ev.mods.cmd
                && self.new_chip.is_none()
            {
                self.start_new_chip();
                return true;
            }
        }
        self.arrows(ev)
    }

    pub fn reveal(&self, tx: &mut Tx) {
        if self.search.open {
            tx.scroll_into_view(format!("search/row/{}", self.search.selected));
        } else if self.section == Section::Loadout {
            let rows = self.board();
            if let Some(c) = rows.get(loadout_view::selected(self, &rows)) {
                tx.scroll_into_view(format!("loadout/socket/{}", c.name));
            }
        }
    }

    pub fn arrows(&mut self, ev: &KeyEvent) -> bool {
        if !self.search.open && self.confirm.is_none() && self.section == Section::Loadout {
            return self.move_chip(ev);
        }
        if self.search.open {
            let rows = self.shown_rows().len();
            match ev.key {
                Key::Down if rows > 0 => {
                    self.search.selected = (self.search.selected + 1).min(rows - 1);
                    return true;
                }
                Key::Up => {
                    self.search.selected = self.search.selected.saturating_sub(1);
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    fn move_chip(&mut self, ev: &KeyEvent) -> bool {
        let rows = self.board();
        if rows.is_empty() {
            return false;
        }
        let at = loadout_view::selected(self, &rows);
        let to = match ev.key {
            Key::Right | Key::Down => (at + 1).min(rows.len().saturating_sub(1)),
            Key::Left | Key::Up => at.saturating_sub(1),
            _ => return false,
        };
        match rows.get(to) {
            Some(c) => {
                let name = c.name.clone();
                self.select_chip(&name);
                true
            }
            None => false,
        }
    }

    fn start(&mut self, waker: Waker) {
        self.loader.set_waker(waker.clone());
        self.search.loader.set_waker(waker.clone());
        self.size_loader.set_waker(waker.clone());
        self.check_loader.set_waker(waker.clone());
        self.chips_loader.set_waker(waker.clone());
        self.loadout_loader.set_waker(waker.clone());
        self.open_loader.set_waker(waker.clone());
        self.skills_loader.set_waker(waker.clone());
        self.login_loader.set_waker(waker.clone());
        self.login_status.set_waker(waker.clone());
        self.runner.set_waker(waker.clone());
        self.feed.set_waker(waker.clone());
        self.set_up_actions(&waker);
        self.read_login();
        if matches!(self.welcome, welcome::Slot::Unasked) {
            self.ask_welcome(false);
        }
        self.reload();
    }

    fn tick(&mut self, now: f64, tx: &mut Tx) -> bool {
        self.clock = now;
        let mut changed = self.advance_map(now, tx);
        if let Some(found) = self.search.loader.take()
            && found.query == self.search.query.text.trim()
        {
            self.search.results = search::landed(found);
            self.search.selected = 0;
            self.search.expanded = [false; 3];
            changed = true;
        }
        changed |= self.search_skeleton(tx);
        changed |= self.land_read_answer();
        changed |= self.toasts.tick(now);
        let (welcome_changed, welcome_animates) = self.tick_welcome(tx);
        changed |= welcome_changed;
        changed |= self.land_runs();
        changed |= self.land_actions();
        changed |= self.land_turn_on();
        changed |= self.land_loadout();
        changed |= self.land_editor();
        changed |= self.land_skills();
        changed |= self.land_login();
        changed |= self.land_login_status();
        changed |= self.measure_size();
        changed |= self.check_claude();
        if matches!(self.data, Loadable::Loading { .. }) && !self.skeleton {
            self.skeleton = true;
            changed = true;
        }
        changed |= self.expire_copied(tx);
        changed |= self.copy_home.poll(now);
        if !self.paused {
            if now >= self.next_reload {
                self.reload();
                self.next_reload = now + RELOAD_SECS;
            }
            tx.wake_after_key(WAKE_RELOAD, after(self.next_reload - now));
        }
        if let Some(due) = self.toasts.next_due() {
            tx.wake_after_key(WAKE_TOAST, after(due - now));
        }
        if let Some(wait) = self.size_wait() {
            tx.wake_after_key(WAKE_SIZE, wait);
        }
        if let Some(wait) = self.claude_wait() {
            tx.wake_after_key(WAKE_CLAUDE, wait);
        }
        if welcome_animates {
            tx.animated();
        } else if changed {
            tx.instant();
        }
        changed
    }

    fn take_read(&mut self, landed: Landed) -> bool {
        let Landed {
            read,
            same,
            editors,
            writes,
        } = landed;
        let minute = |at: Option<OffsetDateTime>| at.map(|at| (at.hour(), at.minute()));
        let before = minute(self.read_at);
        self.read_at = Some(shell::local_now());
        let asked = std::mem::take(&mut self.asked_read);
        let same = same && matches!(self.data, Loadable::Ready(_));
        if same {
            return asked || minute(self.read_at) != before;
        }
        self.land_read(read);
        self.sync_map();
        self.skeleton = false;
        self.sync_editors_with(editors, writes);
        true
    }

    fn search_skeleton(&mut self, tx: &mut Tx) -> bool {
        let Loadable::Loading { since } = self.search.results else {
            self.search.skeleton_shown = false;
            return false;
        };
        let wait = Duration::from_secs_f32(tokens::motion::SKELETON_AFTER);
        let waited = since.elapsed();
        if waited < wait {
            tx.wake_after_key(WAKE_SEARCH, wait - waited);
            return false;
        }
        !std::mem::replace(&mut self.search.skeleton_shown, true)
    }

    fn expire_copied(&mut self, tx: &mut Tx) -> bool {
        let Some((_, at)) = &self.copied else {
            return false;
        };
        let left = home::COPIED_FOR - at.elapsed().as_secs_f64();
        if left > 0.0 {
            tx.wake_after_key(WAKE_COPIED, after(left));
            return false;
        }
        self.copied = None;
        true
    }

    fn size_wait(&self) -> Option<Duration> {
        let shown = self.section == Section::Settings && self.pane == settings_view::Pane::Advanced;
        if self.paused || !shown || self.size_loader.is_pending() {
            return None;
        }
        let (at, _) = self.size?;
        Some(SIZE_EVERY.saturating_sub(at.elapsed()))
    }
}

fn failed_scene(s: &mut State, section: Section) {
    s.section = section;
    s.paused = true;
    s.data = Loadable::Failed(AppError::new(
        ui::error::ErrorCode::IndexUnreadable,
        "The index can't be opened: database is locked",
    ));
}

impl State {
    fn cyber_binary(&mut self) -> Option<std::path::PathBuf> {
        let found = run::resolve(&self.home, self.dirs.user_home.as_deref());
        if found.is_none() {
            let error = ui::error::AppError::new(
                ui::error::ErrorCode::CliNotFound,
                format!(
                    "Looked for cyber in {} and the usual install folders.",
                    self.home.display()
                ),
            );
            self.toast(ui::toast::Toast::failure(error, None));
        }
        found
    }

    pub fn start_dream(&mut self) -> bool {
        self.start_job(run::Job::Dream)
    }

    pub fn start_schedule_install(&mut self) -> bool {
        self.start_job(run::Job::ScheduleInstall)
    }

    fn start_job(&mut self, job: run::Job) -> bool {
        if self.refuse() {
            return false;
        }
        let Some(bin) = self.cyber_binary() else {
            return false;
        };
        match self.runner.start(job, bin, self.home.clone()) {
            run::Started::Yes => true,
            run::Started::AlreadyRunning => {
                self.toast(ui::toast::Toast::info(run::ALREADY_RUNNING));
                false
            }
        }
    }

    pub fn open_init_in_terminal(&mut self) -> bool {
        if self.refuse() {
            return false;
        }
        let Some(bin) = self.cyber_binary() else {
            return false;
        };
        match run::open_in_terminal(&bin, &self.home, &["init"]) {
            Ok(()) => {
                self.toast(
                    ui::toast::Toast::done("Opened cyber init in Terminal")
                        .detail("It asks you there."),
                );
                true
            }
            Err(e) => {
                let error = ui::error::AppError::new(
                    ui::error::ErrorCode::CommandFailed {
                        args: "init".to_owned(),
                        code: None,
                    },
                    e,
                );
                self.toast(ui::toast::Toast::failure(error, None));
                false
            }
        }
    }

    pub fn land_runs(&mut self) -> bool {
        let done = self.runner.finished();
        let changed = !done.is_empty();
        for outcome in done {
            if outcome.job == run::Job::ScheduleInstall {
                self.land_schedule(&outcome);
                continue;
            }
            if outcome.succeeded {
                self.toast(ui::toast::Toast::done("The nightly run finished"));
            } else {
                let error = ui::error::AppError::new(
                    ui::error::ErrorCode::CommandFailed {
                        args: outcome.job.words(),
                        code: outcome.code,
                    },
                    outcome.details(),
                );
                self.toast(ui::toast::Toast::failure(error, None));
            }
        }
        if changed {
            self.reload_after_write();
        }
        changed
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    shell::window(s, cx)
}

pub const FONTS: &[&[u8]] = &[
    include_bytes!("../fonts/Geist-Regular.ttf"),
    include_bytes!("../fonts/Geist-Medium.ttf"),
    include_bytes!("../fonts/Geist-SemiBold.ttf"),
    include_bytes!("../fonts/GeistMono-Regular.ttf"),
    include_bytes!("../fonts/GeistMono-Medium.ttf"),
];

pub const FAMILIES: (&str, &str) = ("Geist", "Geist Mono");

pub fn spec() -> AppSpec<State> {
    AppSpec {
        min_size: Some(tokens::space::WINDOW_MIN),
        fonts: FONTS,
        families: FAMILIES,
        scenes: &[
            ("home", |s| {
                s.section = Section::Home;
                s.load_now();
            }),
            ("home-needs", |s| home_tab_scene(s, home::Tab::NeedsYou)),
            ("home-week", |s| home_tab_scene(s, home::Tab::ThisWeek)),
            ("home-start", |s| home_tab_scene(s, home::Tab::StartBlock)),
            ("home-hooks", |s| home_tab_scene(s, home::Tab::Hooks)),
            ("home-empty", scenes::empty),
            ("home-repository", scenes::repository_panel),
            ("home-checks", scenes::checks),
            ("home-rules", scenes::rules),
            ("home-rules-empty", scenes::rules_empty),
            ("home-rules-toast", scenes::rules_toast),
            ("home-hooks-missing", |s| scenes::code(s, "hooks-missing")),
            ("home-nightly-missed", |s| scenes::code(s, "nightly-missed")),
            ("home-nightly-failed", |s| scenes::code(s, "nightly-failed")),
            ("home-usage-limit", |s| scenes::code(s, "usage-limit")),
            ("home-hook-failing", |s| scenes::code(s, "hook-failing")),
            ("home-nightly-late", |s| scenes::code(s, "nightly-late")),
            ("parts", |s| {
                s.parts = true;
                parts::raise_toasts(s);
            }),
            ("home-small", |s| {
                s.section = Section::Home;
                s.load_now();
            }),
            ("search", |s| {
                s.section = Section::Home;
                s.load_now();
                s.search.open = true;
                let q = std::env::var("CYBER_APP_QUERY").unwrap_or_else(|_| "hook".to_owned());
                s.ask_now(&q);
            }),
            ("search-empty", |s| {
                s.section = Section::Home;
                s.load_now();
                s.search.open = true;
                s.ask_now("zebra crossing");
            }),
            ("search-loading", |s| {
                s.section = Section::Home;
                s.load_now();
                s.search.open = true;
                s.search.query = TextEdit::new("hook");
                s.search.results = Loadable::Loading {
                    since: Instant::now() - Duration::from_secs(1),
                };
            }),
            ("search-error", |s| {
                s.section = Section::Home;
                s.load_now();
                s.search.open = true;
                s.search.query = TextEdit::new("hook");
                s.search.results = Loadable::Failed(ui::error::AppError::new(
                    ui::error::ErrorCode::SearchFailed,
                    "Sessions can't be searched: the index is locked",
                ));
            }),
            ("home-loading", |s| {
                s.section = Section::Home;
                s.paused = true;
                s.skeleton = true;
                s.data = Loadable::Loading {
                    since: Instant::now() - Duration::from_secs(1),
                };
            }),
            ("home-error", |s| failed_scene(s, Section::Home)),
            ("loadout-loading", |s| {
                s.section = Section::Loadout;
                s.paused = true;
                s.skeleton = true;
                s.data = Loadable::Loading {
                    since: Instant::now() - Duration::from_secs(1),
                };
            }),
            ("loadout-empty", |s| {
                s.person = loadout_edit::Person::present();
                s.section = Section::Loadout;
                s.load_now();
            }),
            ("loadout-error", |s| failed_scene(s, Section::Loadout)),
            ("settings-error", |s| {
                failed_scene(s, Section::Settings);
                s.pane = crate::settings_view::Pane::Agents;
            }),
            ("memory", |s| {
                s.section = Section::Memory;
                s.load_now();
            }),
            ("loadout", |s| {
                s.section = Section::Loadout;
                s.load_now();
            }),
            ("loadout-edit", |s| {
                loadout_scene(s, "craft");
                type_into(s, "craft", "Sheets leave in 150 ms.\n");
            }),
            ("loadout-overcap", |s| {
                loadout_scene(s, "migrations");
            }),
            ("loadout-sheet-save", |s| {
                loadout_scene(s, "craft");
                type_into(s, "craft", "Sheets leave in 150 ms.\n");
                s.open_save_sheet();
            }),
            ("loadout-sheet-fit", |s| {
                loadout_scene(s, "migrations");
                cut_to_lines(s, "migrations", 60);
                s.open_save_sheet();
            }),
            ("loadout-sheet-undo", |s| {
                loadout_scene(s, "craft");
                s.open_undo_sheet("craft");
            }),
            ("loadout-sheet-undo-new", |s| {
                loadout_scene(s, "ops");
                s.open_undo_sheet("ops");
            }),
            ("loadout-toast", |s| {
                loadout_scene(s, "craft");
                s.push_toast("Saved craft".to_owned(), None, Some("craft".to_owned()));
            }),
            ("loadout-sheet-on", |s| {
                s.person = loadout_edit::Person::present();
                s.section = Section::Loadout;
                s.load_now();
                s.open_turn_on_sheet();
            }),
            ("loadout-new", |s| {
                loadout_scene(s, "craft");
                s.start_new_chip();
                if let Some(n) = s.new_chip.as_mut() {
                    n.name = TextEdit::new("ci");
                }
            }),
            ("settings", |s| {
                settings_scene(s, settings_view::Pane::General)
            }),
            ("settings-agents", |s| {
                settings_scene(s, settings_view::Pane::Agents)
            }),
            ("settings-learning", |s| {
                settings_scene(s, settings_view::Pane::Learning);
                s.fields.model.error = Some(settings_edit::MODEL_SENTENCE.to_owned());
            }),
            ("settings-schedule", |s| {
                settings_scene(s, settings_view::Pane::Schedule)
            }),
            ("settings-schedule-invalid", |s| {
                settings_scene(s, settings_view::Pane::Schedule);
                s.fields.dream.edit = TextEdit::new("2am".to_owned());
                s.fields.dream.error = Some(settings_edit::CLOCK_SENTENCE.to_owned());
            }),
            ("settings-schedule-failed", |s| {
                settings_scene(s, settings_view::Pane::Schedule);
                s.schedule.failed = Some("Exit code 1".to_owned());
            }),
            ("settings-login-failed", |s| {
                settings_scene(s, settings_view::Pane::General);
                s.login.sw.press();
                s.login.sw.fail(
                    ui::error::AppError::new(
                        ui::error::ErrorCode::WriteFailed,
                        "Operation not permitted.",
                    ),
                    |_| {},
                );
            }),
            ("settings-loading", |s| {
                s.section = Section::Settings;
                s.paused = true;
                s.skeleton = true;
                s.data = Loadable::Loading {
                    since: Instant::now() - Duration::from_secs(1),
                };
            }),
            ("settings-empty", |s| {
                settings_scene(s, settings_view::Pane::Agents);
                if let Some(Ok(d)) = s.home_data_mut().map(|d| &mut d.settings) {
                    d.agents.clear();
                }
            }),
            ("settings-instincts", instincts_scene),
            ("welcome-hello", scenes::welcome_hello),
            ("welcome-arriving", scenes::welcome_arriving),
            ("welcome-install", scenes::welcome_install),
            ("welcome-detect", scenes::welcome_detect),
            ("welcome-detect-none", scenes::welcome_detect_none),
            ("welcome-counting", scenes::welcome_counting),
            ("welcome-ranked", scenes::welcome_ranked),
            ("home-zoom-out", |s| zoomed(s, 75, scenes::repository_panel)),
            ("home-zoom-in", |s| zoomed(s, 200, scenes::repository_panel)),
            ("settings-zoom-out", |s| {
                zoomed(s, 75, settings_general_scene)
            }),
            ("settings-zoom-in", |s| {
                zoomed(s, 200, settings_general_scene)
            }),
            ("loadout-zoom-out", |s| zoomed(s, 75, loadout_craft_scene)),
            ("loadout-zoom-in", |s| zoomed(s, 200, loadout_craft_scene)),
            ("search-zoom-out", |s| zoomed(s, 75, search_scene)),
            ("search-zoom-in", |s| zoomed(s, 200, search_scene)),
            ("sheet-zoom-out", |s| zoomed(s, 75, save_sheet_scene)),
            ("sheet-zoom-in", |s| zoomed(s, 200, save_sheet_scene)),
            ("settings-instincts-sheet", |s| {
                instincts_scene(s);
                s.open_skill_sheet("default", "design", true);
            }),
            ("settings-instincts-undo", |s| {
                instincts_scene(s);
                s.open_skill_undo_sheet("default");
            }),
            ("settings-advanced", |s| {
                settings_scene(s, settings_view::Pane::Advanced)
            }),
        ],
        setup: Some(|s: &mut State, waker| s.start(waker)),
        on_key: Some(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            if let Some(change) = zoom::change_of(ev) {
                s.change_zoom(change, tx);
                return true;
            }
            let used = s.key(ev);
            if used {
                s.reveal(tx);
            }
            used
        }),
        poll: Some(|s: &mut State, now, tx: &mut Tx| s.tick(now, tx)),
        ..AppSpec::new("Cyber", tokens::space::WINDOW, State::default, view)
    }
}

fn zoomed(s: &mut State, percent: i64, base: fn(&mut State)) {
    base(s);
    s.zoom = zoom::Zoom::from_percent(percent);
}

fn home_scene(s: &mut State) {
    s.section = Section::Home;
    s.load_now();
}

fn settings_general_scene(s: &mut State) {
    settings_scene(s, settings_view::Pane::General);
}

fn loadout_craft_scene(s: &mut State) {
    loadout_scene(s, "craft");
}

fn search_scene(s: &mut State) {
    home_scene(s);
    s.search.open = true;
    s.ask_now("hook");
}

fn save_sheet_scene(s: &mut State) {
    loadout_scene(s, "craft");
    type_into(s, "craft", "Sheets leave in 150 ms.\n");
    s.open_save_sheet();
}

fn settings_scene(s: &mut State, pane: settings_view::Pane) {
    s.section = Section::Settings;
    s.pane = pane;
    s.person = loadout_edit::Person::present();
    s.load_now();
}

fn home_tab_scene(s: &mut State, tab: home::Tab) {
    s.section = Section::Home;
    s.load_now();
    s.home_view.tab = Some(tab);
}

fn loadout_scene(s: &mut State, chip: &str) {
    s.section = Section::Loadout;
    s.person = loadout_edit::Person::present();
    s.load_now();
    s.select_chip(chip);
    s.ensure_editor_now();
}

fn instincts_scene(s: &mut State) {
    s.section = Section::Settings;
    s.pane = settings_view::Pane::Instincts;
    s.person = loadout_edit::Person::present();
    s.lookup = cyber_core::skills::Lookup {
        user_home: s.dirs.user_home.clone(),
        fixed: Vec::new(),
        shell: None,
        timeout: Duration::from_secs(2),
    };
    s.load_now();
    s.check_claude_now();
}

fn type_into(s: &mut State, chip: &str, more: &str) {
    if let Some(e) = s.editor_mut(chip) {
        e.edit.text.push_str(more);
    }
}

fn cut_to_lines(s: &mut State, chip: &str, n: usize) {
    if let Some(e) = s.editor_mut(chip) {
        let kept: Vec<&str> = e.edit.text.lines().take(n).collect();
        e.edit.text = format!("{}\n", kept.join("\n"));
    }
}

static FIRST_APPEARANCE: std::sync::OnceLock<prefs::Appearance> = std::sync::OnceLock::new();

pub fn run() {
    rune::prewarm_gpu();
    rune::set_app_id("dev.cyber.app");
    let mut spec = spec();
    spec.init = State::on_this_mac;
    let scheme = FIRST_APPEARANCE
        .get_or_init(|| prefs::Defaults.appearance())
        .scheme();
    let mut app = App::new(spec)
        .titlebar(Titlebar::new(shell::TOP_BAR))
        .color_scheme(scheme);
    for item in menu_for(prefs::Defaults.zoom()) {
        app = app.menu_item(item);
    }
    let _ = MENU_HANDLE.set(app.handle());
    app.run();
}

static MENU_HANDLE: std::sync::OnceLock<rune::AppHandle<State>> = std::sync::OnceLock::new();

pub(crate) fn refresh_menu(zoom: zoom::Zoom) {
    if let Some(handle) = MENU_HANDLE.get() {
        let _ = handle.set_menu(menu_for(zoom));
    }
}

fn key(shortcut: &str) -> rune::Shortcut {
    shortcut.parse().expect("a valid shortcut")
}

pub fn menu() -> Vec<MenuItem<State>> {
    menu_for(zoom::Zoom::default())
}

pub fn menu_for(zoom: zoom::Zoom) -> Vec<MenuItem<State>> {
    vec![
        MenuItem::new("Settings…", |s: &mut State, _| {
            if s.modal_open() {
                return;
            }
            s.go(Section::Settings);
            s.search.open = false;
        })
        .id("settings")
        .key_equivalent(key("cmd+comma")),
        MenuItem::new("Home", |s: &mut State, _| {
            if s.modal_open() {
                return;
            }
            s.go(Section::Home);
            s.search.open = false;
        })
        .id("go-home")
        .menu("View")
        .key_equivalent(key("cmd+1")),
        MenuItem::new("Loadout", |s: &mut State, _| {
            if s.modal_open() {
                return;
            }
            s.go(Section::Loadout);
            s.search.open = false;
        })
        .id("go-loadout")
        .menu("View")
        .key_equivalent(key("cmd+3")),
        MenuItem::separator().menu("View"),
        MenuItem::new("Search", |s: &mut State, _| {
            if !s.modal_open() {
                s.toggle_search();
            }
        })
        .id("search")
        .menu("View")
        .key_equivalent(key("cmd+k")),
        MenuItem::new("Read again", |s: &mut State, _| {
            s.asked_read = true;
            s.reload();
        })
        .id("read-again")
        .menu("View")
        .key_equivalent(key("cmd+r")),
        MenuItem::separator().menu("View"),
        MenuItem::new("Toggle Sidebar", |s: &mut State, _| {
            if !s.modal_open() {
                s.toggle_sidebar();
            }
        })
        .id("toggle-sidebar")
        .menu("View")
        .key_equivalent(key("ctrl+cmd+s")),
        MenuItem::separator().menu("View"),
        MenuItem::new("Actual Size", |s: &mut State, tx| {
            s.change_zoom(zoom::Change::Actual, tx);
        })
        .id("zoom-actual")
        .menu("View")
        .key_equivalent(key("cmd+0"))
        .enabled(!zoom.is_actual()),
        MenuItem::new("Zoom In", |s: &mut State, tx| {
            s.change_zoom(zoom::Change::In, tx);
        })
        .id("zoom-in")
        .menu("View")
        .key_equivalent(key("cmd+="))
        .enabled(zoom.can_zoom_in()),
        MenuItem::new("Zoom Out", |s: &mut State, tx| {
            s.change_zoom(zoom::Change::Out, tx);
        })
        .id("zoom-out")
        .menu("View")
        .key_equivalent(key("cmd+minus"))
        .enabled(zoom.can_zoom_out()),
        MenuItem::new("New Chip", |s: &mut State, _| {
            if s.modal_open() {
                return;
            }
            s.go(Section::Loadout);
            s.search.open = false;
            s.start_new_chip();
        })
        .id("new-chip")
        .menu("Chip")
        .key_equivalent(key("cmd+n")),
        MenuItem::new("Save Chip…", |s: &mut State, _| {
            if s.section == Section::Loadout && !s.modal_open() {
                s.open_save_sheet();
            }
        })
        .id("save-chip")
        .menu("Chip")
        .key_equivalent(key("cmd+s")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_bar_holds_every_shortcut_the_window_answers() {
        assert_eq!(menu().len(), 14);
    }
    use std::time::Instant;

    fn slow_read() -> Read {
        std::thread::sleep(Duration::from_millis(300));
        let mut d = data::load(
            std::path::Path::new("/nonexistent-cyber-home"),
            &AgentDirs::default(),
            OffsetDateTime::now_utc(),
        )
        .unwrap();
        if let Ok(o) = d.overview.as_mut() {
            o.dream_at = "slow".to_owned();
        }
        Ok(d)
    }

    #[test]
    fn a_read_the_same_as_the_last_still_lands_after_the_app_changed_its_copy() {
        let disk = data::load(
            std::path::Path::new("/nonexistent-cyber-home"),
            &AgentDirs::default(),
            OffsetDateTime::now_utc(),
        )
        .unwrap();
        let mut s = State {
            home: "/nonexistent-cyber-home".into(),
            dirs: AgentDirs::default(),
            ..State::default()
        };
        s.data = Loadable::Ready(disk.clone());
        *s.last_read.lock().unwrap() = Some(disk.clone());
        if let Some(o) = s.home_data_mut().and_then(|d| d.overview_mut()) {
            o.dream_at = "changed here".to_owned();
        }
        let landed = Landed::of(Ok(disk.clone()), &s.editor_wants(), &s.last_read);
        assert!(!landed.same);
        s.take_read(landed);
        assert_eq!(s.home_data(), Some(&disk));
    }

    #[test]
    fn a_read_slower_than_the_interval_still_lands() {
        let s = State {
            home: "/nonexistent-cyber-home".into(),
            dirs: AgentDirs::default(),
            ..State::default()
        };
        s.read_with(slow_read);
        assert!(s.loader.is_pending());
        for _ in 0..3 {
            s.reload();
        }
        let until = Instant::now() + Duration::from_secs(5);
        let landed = loop {
            if let Some(d) = s.loader.take() {
                break d.read;
            }
            assert!(Instant::now() < until, "the slow read never landed");
            std::thread::sleep(Duration::from_millis(20));
        };
        let dream_at = landed.unwrap().overview.unwrap().dream_at;
        assert_eq!(dream_at, "slow", "the answer is the running read's");
        s.reload();
        assert!(s.loader.is_pending());
    }

    #[test]
    fn a_write_during_a_read_drops_that_read_and_reads_again() {
        let mut s = State {
            home: "/nonexistent-cyber-home".into(),
            dirs: AgentDirs::default(),
            ..State::default()
        };
        s.read_with(slow_read);
        s.reload_after_write();
        assert!(s.reread);
        let until = Instant::now() + Duration::from_secs(5);
        while s.reread {
            assert!(
                !s.land_read_answer(),
                "the read from before the write is dropped"
            );
            assert!(Instant::now() < until, "the slow read never landed");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(s.home_data().is_none(), "nothing stale landed");
        let until = Instant::now() + Duration::from_secs(5);
        while !s.land_read_answer() {
            assert!(Instant::now() < until, "the second read never landed");
            std::thread::sleep(Duration::from_millis(20));
        }
        let dream_at = &s.overview().unwrap().dream_at;
        assert_ne!(dream_at, "slow", "what lands is the read after the write");
    }

    #[test]
    fn the_size_is_due_only_while_shown_and_a_minute_after_the_last() {
        let t0 = Instant::now();
        let later = t0 + SIZE_EVERY;
        assert!(!size_due(false, false, None, t0), "not shown");
        assert!(!size_due(true, true, None, t0), "one is running");
        assert!(size_due(true, false, None, t0), "never measured");
        assert!(!size_due(
            true,
            false,
            Some(t0),
            later - Duration::from_secs(1)
        ));
        assert!(size_due(true, false, Some(t0), later));
    }

    #[test]
    fn the_home_is_walked_only_while_the_advanced_pane_is_open_and_then_once() {
        let tmp = std::env::temp_dir();
        let mut s = State {
            home: tmp.join("cyber-app-size-test-never-written"),
            dirs: AgentDirs::default(),
            ..State::default()
        };
        assert!(!s.measure_size());
        assert!(!s.size_loader.is_pending());
        s.section = Section::Settings;
        s.measure_size();
        assert!(!s.size_loader.is_pending());
        s.pane = settings_view::Pane::Advanced;
        s.measure_size();
        assert!(s.size_loader.is_pending());
        let until = Instant::now() + Duration::from_secs(5);
        while s.size.is_none() {
            assert!(Instant::now() < until, "the walk never landed");
            std::thread::sleep(Duration::from_millis(20));
            s.measure_size();
        }
        assert_eq!(
            s.size.map(|s| s.1),
            Some(Some(0)),
            "a home that is not there is empty"
        );
        s.measure_size();
        assert!(!s.size_loader.is_pending());
    }
}
