// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Paul <abonnementspaul (at) gmail.com>
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program. If not, see <https://www.gnu.org/licenses/>.

//! Main TUI shell:
//! - 1-row top bar (`● Sam / <Game>` breadcrumb + tab pills)
//! - Left rounded library dock (`GAMES`)
//! - Central `#08090B` stage with hero card, progress bar, achievements & stats
//! - 2-row bottom status bar with semantic dot & accented key hints

use super::theme::{Palette, Theme};
use super::widgets::{
    action_button, badge, card_block, centered, modal_block, panel_block, progress_spans,
    query_span, tab_pill,
};
use super::worker::{self, Job, StatValue, UiEvent};
use crate::backend::app_lister::{AppModel, AppModelType, cached_owned_apps};
use crate::backend::stat_definitions::{AchievementInfo, StatInfo};
use crate::text::{self, Id, Language, Message};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::{Frame, Terminal};
use std::collections::HashMap;
use std::io::{self, stdout};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
enum UpdateCheck {
    Idle,
    Checking,
    Current,
    Available,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pane {
    Library,
    Game,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GameTab {
    Achievements,
    Stats,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Typing {
    Search,
    AchievementFilter,
    StatFilter,
    StatValue,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Confirm {
    UnlockAll,
    Reset,
}

struct GameView {
    app_id: u32,
    name: String,
    developer: String,
    kind: AppModelType,
    tab: GameTab,
    loading: bool,
    achievements: Vec<AchievementInfo>,
    stats: Vec<StatInfo>,
    drafts: HashMap<String, String>,
    achievement_query: String,
    stat_query: String,
    achievement_index: usize,
    stat_index: usize,
}

struct App {
    jobs: Sender<Job>,
    events: Receiver<UiEvent>,
    worker: Option<JoinHandle<()>>,
    inflight: u32,
    loading_apps: bool,
    apps: Vec<AppModel>,
    search: String,
    hide_junk: bool,
    library_index: usize,
    game: Option<GameView>,
    pane: Pane,
    typing: Option<Typing>,
    settings: bool,
    settings_index: usize,
    help: bool,
    confirm: Option<Confirm>,
    confirm_accept: bool,
    notice: Option<Result<Message, Message>>,
    language: Language,
    theme: Theme,
    appearance: bool,
    theme_query: String,
    theme_index: usize,
    theme_saved: Theme,
    update_tx: Sender<UpdateCheck>,
    update_rx: Receiver<UpdateCheck>,
    update_check: UpdateCheck,
    quit: bool,
}

pub fn run() -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(ratatui::backend::CrosstermBackend::new(stdout))?;
    let result = {
        let (jobs, events, worker) = worker::spawn();
        let mut app = App::new(jobs, events, worker);
        app.restore();
        app.load_apps();
        let result = event_loop(&mut terminal, &mut app);
        app.store();
        let _ = app.jobs.send(Job::Shutdown);
        if let Some(worker) = app.worker.take() {
            let _ = worker.join();
        }
        result
    };
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}

fn event_loop(
    terminal: &mut Terminal<ratatui::backend::CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    while !app.quit {
        app.poll();
        terminal.draw(|frame| app.draw(frame))?;
        if event::poll(Duration::from_millis(50))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            app.on_key(key);
        }
    }
    Ok(())
}

impl App {
    fn new(jobs: Sender<Job>, events: Receiver<UiEvent>, worker: JoinHandle<()>) -> Self {
        let (update_tx, update_rx) = mpsc::channel();
        let default_theme = Theme::default();
        Self {
            jobs,
            events,
            worker: Some(worker),
            inflight: 0,
            loading_apps: false,
            apps: cached_owned_apps().map(sorted_apps).unwrap_or_default(),
            search: String::new(),
            hide_junk: true,
            library_index: 0,
            game: None,
            pane: Pane::Library,
            typing: None,
            settings: false,
            settings_index: 0,
            help: false,
            confirm: None,
            confirm_accept: false,
            notice: Some(Ok(Message::Phrase(Id::LoadingLibrary))),
            language: Language::from_locale(),
            theme: default_theme,
            appearance: false,
            theme_query: String::new(),
            theme_index: Theme::ALL
                .iter()
                .position(|theme| *theme == default_theme)
                .unwrap_or(0),
            theme_saved: default_theme,
            update_tx,
            update_rx,
            update_check: UpdateCheck::Idle,
            quit: false,
        }
    }

    fn load_apps(&mut self) {
        self.loading_apps = true;
        self.send(Job::LoadApps);
    }

    fn send(&mut self, job: Job) {
        self.inflight += 1;
        if self.jobs.send(job).is_err() {
            self.inflight = self.inflight.saturating_sub(1);
            self.notice = Some(Err(Message::Phrase(Id::WorkerStopped)));
        }
    }

    fn poll(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            self.inflight = self.inflight.saturating_sub(1);
            self.handle(event);
        }
        while let Ok(update) = self.update_rx.try_recv() {
            self.update_check = update;
        }
    }

    fn handle(&mut self, event: UiEvent) {
        match event {
            UiEvent::Apps(result) => match result {
                Ok(apps) => {
                    self.loading_apps = false;
                    let selected = self
                        .visible_apps()
                        .get(self.library_index)
                        .map(|app| app.app_id);
                    let count = apps.len();
                    self.apps = sorted_apps(apps);
                    self.library_index = selected
                        .and_then(|id| self.visible_apps().iter().position(|app| app.app_id == id))
                        .unwrap_or(0);
                    self.notice = Some(Ok(Message::Games(count)));
                }
                Err(err) => {
                    self.loading_apps = false;
                    self.notice = Some(Err(Message::Own(err)));
                }
            },
            UiEvent::Details {
                app_id,
                achievements,
                stats,
                message,
            } => self.apply_details(app_id, achievements, stats, message),
            UiEvent::Achievements {
                app_id,
                achievements,
                message,
            } => {
                if let Some(game) = self.game.as_mut().filter(|game| game.app_id == app_id) {
                    game.loading = false;
                    match achievements {
                        Ok(list) => {
                            game.achievements = list;
                            self.notice = Some(Ok(Message::Phrase(message)));
                        }
                        Err(err) => self.notice = Some(Err(Message::Own(err))),
                    }
                }
            }
            UiEvent::Stats {
                app_id,
                stats,
                message,
            } => {
                if let Some(game) = self.game.as_mut().filter(|game| game.app_id == app_id) {
                    game.loading = false;
                    match stats {
                        Ok(list) => {
                            game.drafts = drafts_from(&list);
                            game.stats = list;
                            self.notice = Some(Ok(Message::Phrase(message)));
                        }
                        Err(err) => self.notice = Some(Err(Message::Own(err))),
                    }
                }
            }
            UiEvent::Notice(result) => {
                if let Some(game) = self.game.as_mut() {
                    game.loading = false;
                }
                self.notice = Some(match result {
                    Ok(text) => Ok(Message::Own(text)),
                    Err(text) => Err(Message::Own(text)),
                });
            }
        }
    }

    fn apply_details(
        &mut self,
        app_id: u32,
        achievements: Result<Vec<AchievementInfo>, String>,
        stats: Result<Vec<StatInfo>, String>,
        message: Option<Id>,
    ) {
        let Some(game) = self.game.as_mut().filter(|game| game.app_id == app_id) else {
            return;
        };
        game.loading = false;
        let mut error = None;
        match achievements {
            Ok(list) => game.achievements = list,
            Err(err) => error = Some(err),
        }
        match stats {
            Ok(list) => {
                game.drafts = drafts_from(&list);
                game.stats = list;
            }
            Err(err) => error = Some(err),
        }
        let name = game.name.clone();
        self.notice = Some(match (error, message) {
            (Some(err), _) => Err(Message::Own(err)),
            (None, Some(message)) => Ok(Message::Phrase(message)),
            (None, None) => Ok(Message::Loaded(name)),
        });
    }

    fn on_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        if self.confirm.is_some() {
            self.on_confirm_key(key);
            return;
        }
        if self.settings {
            self.on_settings_key(key);
            return;
        }
        if self.help {
            self.on_help_key(key);
            return;
        }
        if let Some(typing) = self.typing {
            self.on_typing_key(typing, key);
            return;
        }
        match key.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('?') => self.help = true,
            KeyCode::Char('s') => self.open_settings(),
            KeyCode::Char('h') if self.pane == Pane::Library => self.hide_junk = !self.hide_junk,
            KeyCode::Char('r') if self.inflight == 0 => self.refresh(),
            KeyCode::Char('/') => {
                self.typing = Some(match self.pane {
                    Pane::Library => Typing::Search,
                    Pane::Game => match self.game.as_ref().map(|game| game.tab) {
                        Some(GameTab::Stats) => Typing::StatFilter,
                        _ => Typing::AchievementFilter,
                    },
                })
            }
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::PageUp => self.move_selection(-8),
            KeyCode::PageDown => self.move_selection(8),
            KeyCode::Home => self.move_selection(isize::MIN),
            KeyCode::End => self.move_selection(isize::MAX),
            KeyCode::Enter => self.activate(),
            KeyCode::Esc | KeyCode::Backspace if self.pane == Pane::Game => self.close_game(),
            KeyCode::Tab | KeyCode::BackTab if self.pane == Pane::Game => self.switch_tab(),
            KeyCode::Char(' ') if self.pane == Pane::Game => self.toggle_selected_achievement(),
            KeyCode::Char('u') if self.pane == Pane::Game => self.ask(Confirm::UnlockAll),
            KeyCode::Char('x') if self.pane == Pane::Game => self.ask(Confirm::Reset),
            KeyCode::Char('l') if self.pane == Pane::Game => self.launch(),
            KeyCode::Left if self.pane == Pane::Game => self.pane = Pane::Library,
            KeyCode::Right if self.game.is_some() => self.pane = Pane::Game,
            _ => {}
        }
    }

    fn ask(&mut self, confirm: Confirm) {
        self.confirm = Some(confirm);
        self.confirm_accept = false;
    }

    fn on_confirm_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('q') => self.confirm = None,
            KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::BackTab => {
                self.confirm_accept = !self.confirm_accept;
            }
            KeyCode::Char('y') => self.accept_confirm(),
            KeyCode::Enter => {
                if self.confirm_accept {
                    self.accept_confirm();
                } else {
                    self.confirm = None;
                }
            }
            _ => {}
        }
    }

    fn accept_confirm(&mut self) {
        let confirm = self.confirm.take();
        if self.inflight == 0
            && let Some(game) = self.game.as_mut()
        {
            let app_id = game.app_id;
            game.loading = true;
            match confirm {
                Some(Confirm::UnlockAll) => self.send(Job::UnlockAll(app_id)),
                Some(Confirm::Reset) => self.send(Job::Reset(app_id)),
                None => {}
            }
        }
    }

    fn on_help_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('?') => self.help = false,
            KeyCode::Char('q') => self.quit = true,
            _ => {}
        }
    }

    fn open_settings(&mut self) {
        self.settings_index = 0;
        self.appearance = false;
        self.settings = true;
    }

    fn on_settings_key(&mut self, key: KeyEvent) {
        if self.appearance {
            self.on_appearance_key(key);
            return;
        }
        let last = Language::ALL.len() + 1;
        match key.code {
            KeyCode::Esc | KeyCode::Char('s') => self.settings = false,
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Up | KeyCode::Char('k') => {
                self.settings_index = self.settings_index.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.settings_index < last {
                    self.settings_index += 1;
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => self.apply_settings_row(),
            _ => {}
        }
    }

    fn apply_settings_row(&mut self) {
        if self.settings_index == 0 {
            self.open_appearance();
            return;
        }
        if self.settings_index == Language::ALL.len() + 1 {
            self.check_for_update();
            return;
        }
        let index = self.settings_index - 1;
        if let Some(language) = Language::ALL.get(index) {
            self.language = *language;
            self.store();
        }
    }

    fn restore(&mut self) {
        let Some(path) = settings_path() else {
            return;
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return;
        };
        let Ok(saved) = serde_json::from_str::<TuiSettings>(&raw) else {
            return;
        };
        if let Some(theme) = Theme::from_name(&saved.theme) {
            self.theme = theme;
            self.theme_saved = theme;
            self.theme_index = Theme::ALL
                .iter()
                .position(|item| *item == theme)
                .unwrap_or(0);
        }
        if let Some(language) = Language::from_code(&saved.language) {
            self.language = language;
        }
    }

    fn store(&self) {
        let Some(path) = settings_path() else {
            return;
        };
        let theme = if self.appearance {
            self.theme_saved
        } else {
            self.theme
        };
        let saved = TuiSettings {
            theme: theme.name().to_owned(),
            language: self.language.code().to_owned(),
        };
        if let Ok(raw) = serde_json::to_string(&saved) {
            let _ = std::fs::write(path, raw);
        }
    }

    fn check_for_update(&mut self) {
        if self.update_check == UpdateCheck::Checking {
            return;
        }
        self.update_check = UpdateCheck::Checking;
        let tx = self.update_tx.clone();
        thread::spawn(move || {
            let _ = tx.send(query_update());
        });
    }

    fn open_appearance(&mut self) {
        self.theme_saved = self.theme;
        self.theme_query.clear();
        self.theme_index = Theme::ALL
            .iter()
            .position(|theme| *theme == self.theme)
            .unwrap_or(0);
        self.appearance = true;
    }

    fn on_appearance_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.theme = self.theme_saved;
                self.appearance = false;
            }
            KeyCode::Enter => {
                self.theme_saved = self.theme;
                self.appearance = false;
                self.store();
            }
            KeyCode::Up => self.move_theme(-1),
            KeyCode::Down => self.move_theme(1),
            KeyCode::PageUp => self.move_theme(-10),
            KeyCode::PageDown => self.move_theme(10),
            KeyCode::Home => self.move_theme(isize::MIN),
            KeyCode::End => self.move_theme(isize::MAX),
            KeyCode::Backspace => {
                self.theme_query.pop();
                self.sync_theme_filter();
            }
            KeyCode::Char(ch) => {
                self.theme_query.push(ch);
                self.sync_theme_filter();
            }
            _ => {}
        }
    }

    fn filtered_themes(&self) -> Vec<Theme> {
        let query = self.theme_query.to_lowercase();
        Theme::ALL
            .into_iter()
            .filter(|theme| query.is_empty() || theme.name().contains(&query))
            .collect()
    }

    fn move_theme(&mut self, delta: isize) {
        let themes = self.filtered_themes();
        if themes.is_empty() {
            return;
        }
        let len = themes.len() as isize;
        let next = if delta == isize::MIN {
            0
        } else if delta == isize::MAX {
            len - 1
        } else {
            (self.theme_index as isize + delta).rem_euclid(len)
        } as usize;
        self.theme_index = next;
        self.theme = themes[next];
    }

    fn sync_theme_filter(&mut self) {
        let themes = self.filtered_themes();
        if self.theme_query.is_empty() {
            self.theme = self.theme_saved;
            self.theme_index = themes
                .iter()
                .position(|theme| *theme == self.theme_saved)
                .unwrap_or(0);
            return;
        }
        if let Some(theme) = themes.first().copied() {
            self.theme_index = 0;
            self.theme = theme;
        }
    }

    fn on_typing_key(&mut self, typing: Typing, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Enter => {
                if typing == Typing::StatValue && key.code == KeyCode::Enter {
                    self.save_selected_stat();
                }
                self.typing = None;
            }
            KeyCode::Backspace => {
                self.buffer_mut(typing).pop();
            }
            KeyCode::Char(ch) => self.buffer_mut(typing).push(ch),
            _ => {}
        }
    }

    fn buffer_mut(&mut self, typing: Typing) -> &mut String {
        match typing {
            Typing::Search => &mut self.search,
            Typing::AchievementFilter => {
                &mut self
                    .game
                    .as_mut()
                    .expect("achievement filter without a game")
                    .achievement_query
            }
            Typing::StatFilter => {
                &mut self
                    .game
                    .as_mut()
                    .expect("stat filter without a game")
                    .stat_query
            }
            Typing::StatValue => {
                let game = self.game.as_mut().expect("stat edit without a game");
                let id = visible_stats(game)
                    .get(game.stat_index)
                    .map(|index| game.stats[*index].id().to_string())
                    .unwrap_or_default();
                game.drafts.entry(id).or_default()
            }
        }
    }

    fn refresh(&mut self) {
        if self.pane == Pane::Game
            && let Some(game) = self.game.as_mut()
        {
            let app_id = game.app_id;
            game.loading = true;
            self.send(Job::Reload(app_id));
        } else {
            self.load_apps();
        }
    }

    fn move_selection(&mut self, delta: isize) {
        if self.pane == Pane::Library {
            let len = self.visible_apps().len() as isize;
            if len == 0 {
                return;
            }
            let next = (self.library_index as isize)
                .saturating_add(delta)
                .clamp(0, len - 1);
            self.library_index = next as usize;
            return;
        }
        let Some(game) = self.game.as_mut() else {
            return;
        };
        let len = match game.tab {
            GameTab::Achievements => visible_achievements(game).len(),
            GameTab::Stats => visible_stats(game).len(),
        } as isize;
        if len == 0 {
            return;
        }
        let index = match game.tab {
            GameTab::Achievements => &mut game.achievement_index,
            GameTab::Stats => &mut game.stat_index,
        };
        *index = (*index as isize).saturating_add(delta).clamp(0, len - 1) as usize;
    }

    fn activate(&mut self) {
        if self.pane == Pane::Library {
            if self.inflight > u32::from(self.loading_apps) {
                return;
            }
            let Some(app) = self.visible_apps().get(self.library_index).cloned() else {
                return;
            };
            self.open_app(app);
            return;
        }
        if self.inflight > 0 {
            return;
        }
        if self
            .game
            .as_ref()
            .is_some_and(|game| game.tab == GameTab::Stats)
        {
            self.typing = Some(Typing::StatValue);
        } else {
            self.toggle_selected_achievement();
        }
    }

    fn open_app(&mut self, app: AppModel) {
        if self
            .game
            .as_ref()
            .is_some_and(|game| game.app_id == app.app_id)
        {
            self.pane = Pane::Game;
            return;
        }
        self.game = Some(GameView {
            app_id: app.app_id,
            name: app.app_name,
            developer: app.developer,
            kind: app.app_type,
            tab: GameTab::Achievements,
            loading: true,
            achievements: Vec::new(),
            stats: Vec::new(),
            drafts: HashMap::new(),
            achievement_query: String::new(),
            stat_query: String::new(),
            achievement_index: 0,
            stat_index: 0,
        });
        self.pane = Pane::Game;
        self.send(Job::Open(app.app_id));
    }

    fn close_game(&mut self) {
        self.game = None;
        self.pane = Pane::Library;
        self.typing = None;
    }

    fn switch_tab(&mut self) {
        if let Some(game) = self.game.as_mut() {
            game.tab = match game.tab {
                GameTab::Achievements => GameTab::Stats,
                GameTab::Stats => GameTab::Achievements,
            };
        }
    }

    fn toggle_selected_achievement(&mut self) {
        if self.inflight > 0 {
            return;
        }
        let Some(game) = self.game.as_mut() else {
            return;
        };
        if game.tab != GameTab::Achievements || game.loading {
            return;
        }
        let Some(index) = visible_achievements(game)
            .get(game.achievement_index)
            .copied()
        else {
            return;
        };
        let achievement = &game.achievements[index];
        if achievement.permission != 0 {
            return;
        }
        let id = achievement.id.clone();
        let unlocked = !achievement.is_achieved;
        let app_id = game.app_id;
        game.loading = true;
        self.send(Job::SetAchievement {
            app_id,
            id,
            unlocked,
        });
    }

    fn save_selected_stat(&mut self) {
        if self.inflight > 0 {
            return;
        }
        let Some(game) = self.game.as_ref() else {
            return;
        };
        let Some(index) = visible_stats(game).get(game.stat_index).copied() else {
            return;
        };
        let stat = &game.stats[index];
        if stat.permission() & 2 != 0 {
            return;
        }
        let id = stat.id().to_string();
        let draft = game.drafts.get(&id).cloned().unwrap_or_default();
        let value = match stat {
            StatInfo::Integer(_) => match draft.trim().parse::<i32>() {
                Ok(value) => StatValue::Int(value),
                Err(_) => {
                    self.notice = Some(Err(Message::NotInteger(draft.trim().to_string())));
                    return;
                }
            },
            StatInfo::Float(_) => match draft.trim().parse::<f32>() {
                Ok(value) => StatValue::Float(value),
                Err(_) => {
                    self.notice = Some(Err(Message::NotNumber(draft.trim().to_string())));
                    return;
                }
            },
        };
        let app_id = game.app_id;
        if let Some(game) = self.game.as_mut() {
            game.loading = true;
        }
        self.send(Job::SaveStat { app_id, id, value });
    }

    fn launch(&mut self) {
        let Some(app_id) = self.game.as_ref().map(|game| game.app_id) else {
            return;
        };
        let url = format!("steam://run/{app_id}");
        let spawned = Command::new("open").arg(&url).spawn();
        self.notice = Some(match spawned {
            Ok(_) => Ok(Message::Phrase(Id::OpeningGame)),
            Err(err) => Err(Message::OpenFailed(err.to_string())),
        });
    }

    fn visible_apps(&self) -> Vec<AppModel> {
        let query = self.search.to_lowercase();
        self.apps
            .iter()
            .filter(|app| {
                if self.hide_junk && matches!(app.app_type, AppModelType::Junk) {
                    return false;
                }
                query.is_empty()
                    || app.app_name.to_lowercase().contains(&query)
                    || app.app_id.to_string().contains(&query)
                    || app.developer.to_lowercase().contains(&query)
            })
            .cloned()
            .collect()
    }

    fn overlay(&self) -> bool {
        self.settings || self.help || self.confirm.is_some()
    }

    fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        let palette = self.theme.palette();
        frame.render_widget(
            Block::default().style(Style::default().bg(palette.background)),
            area,
        );

        let rows = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(3),
        ])
        .split(area);

        self.draw_title_bar(frame, rows[0], &palette);

        let library_width = (area.width as u32 * 30 / 100).clamp(28, 40) as u16;
        let columns = Layout::horizontal([
            Constraint::Length(library_width.min(area.width.saturating_sub(26))),
            Constraint::Min(26),
        ])
        .split(rows[1]);

        self.draw_library(frame, columns[0], &palette);
        self.draw_game(frame, columns[1], &palette);
        self.draw_status(frame, rows[2], &palette);

        if self.help {
            self.draw_help(frame, area, &palette);
        }
        if self.settings {
            if self.appearance {
                self.draw_appearance(frame, area, &palette);
            } else {
                self.draw_settings(frame, area, &palette);
            }
        }
        if self.confirm.is_some() {
            self.draw_confirm(frame, area, &palette);
        }
    }

    fn draw_title_bar(&self, frame: &mut Frame, area: Rect, palette: &Palette) {
        frame.render_widget(
            Block::default().style(palette.title_style),
            area,
        );
        let mut left = vec![
            Span::styled(" ● ", Style::default().fg(palette.accent_color).bg(palette.title_bar)),
            Span::styled(
                "Sam",
                Style::default()
                    .fg(palette.text_color)
                    .bg(palette.title_bar)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" / ", Style::default().fg(palette.muted_color).bg(palette.title_bar)),
        ];
        if let Some(game) = self.game.as_ref() {
            left.push(Span::styled(
                game.name.clone(),
                Style::default()
                    .fg(palette.text_color)
                    .bg(palette.title_bar)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            left.push(Span::styled(
                text::t(self.language, Id::Library),
                Style::default().fg(palette.muted_color).bg(palette.title_bar),
            ));
        }

        let cols = Layout::horizontal([Constraint::Min(1), Constraint::Length(34)]).split(area);
        frame.render_widget(Paragraph::new(Line::from(left)), cols[0]);

        let right = if let Some(game) = self.game.as_ref() {
            Line::from(vec![
                tab_pill(
                    text::t(self.language, Id::Achievements),
                    game.tab == GameTab::Achievements,
                    palette,
                ),
                Span::styled(" ", palette.title_style),
                tab_pill(
                    text::t(self.language, Id::Stats),
                    game.tab == GameTab::Stats,
                    palette,
                ),
                Span::styled(" ", palette.title_style),
            ])
        } else {
            Line::from(Span::styled(
                format!("v{} ", env!("CARGO_PKG_VERSION")),
                Style::default().fg(palette.muted_color).bg(palette.title_bar),
            ))
        };
        frame.render_widget(
            Paragraph::new(right).alignment(Alignment::Right),
            cols[1],
        );
    }

    fn draw_library(&mut self, frame: &mut Frame, area: Rect, palette: &Palette) {
        let focused = self.pane == Pane::Library && !self.overlay();
        let block = panel_block(text::t(self.language, Id::Library), focused, palette);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let parts = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
        ])
        .split(inner);

        frame.render_widget(
            Paragraph::new(Line::from(query_span(
                text::t(self.language, Id::SearchGames),
                &self.search,
                self.typing == Some(Typing::Search),
                palette.muted_bg,
                palette,
            )))
            .style(Style::default().bg(palette.muted_bg)),
            parts[0],
        );

        let apps = self.visible_apps();
        let mark = if self.hide_junk { "●" } else { "○" };
        let mark_color = if self.hide_junk {
            palette.accent_color
        } else {
            palette.muted_color
        };
        let meta_cols = Layout::horizontal([Constraint::Min(1), Constraint::Length(14)]).split(parts[1]);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(mark, Style::default().fg(mark_color).bg(palette.panel)),
                Span::styled(
                    format!(" {}", text::t(self.language, Id::HideJunk)),
                    palette.dim,
                ),
            ])),
            meta_cols[0],
        );
        frame.render_widget(
            Paragraph::new(text::shown(self.language, apps.len()))
                .style(palette.dim)
                .alignment(Alignment::Right),
            meta_cols[1],
        );

        if self.library_index >= apps.len() {
            self.library_index = apps.len().saturating_sub(1);
        }
        let open_id = self.game.as_ref().map(|game| game.app_id);
        if apps.is_empty() {
            let message = if self.inflight > 0 {
                text::t(self.language, Id::LoadingLibrary)
            } else {
                ""
            };
            frame.render_widget(
                Paragraph::new(message)
                    .style(palette.dim)
                    .wrap(Wrap { trim: true }),
                parts[2],
            );
        } else {
            let items: Vec<ListItem> = apps
                .iter()
                .map(|app| {
                    let is_open = open_id == Some(app.app_id);
                    let marker = if is_open {
                        Span::styled("● ", Style::default().fg(palette.accent_color))
                    } else {
                        Span::raw("  ")
                    };
                    let mut spans = vec![marker, Span::raw(app.app_name.clone())];
                    if !matches!(app.app_type, AppModelType::App) {
                        spans.push(Span::styled(
                            format!(" · {}", text::t(self.language, kind_id(app.app_type))),
                            Style::default().fg(palette.muted_color),
                        ));
                    }
                    ListItem::new(Line::from(spans))
                })
                .collect();
            let mut state = ListState::default();
            state.select(Some(self.library_index));
            frame.render_stateful_widget(
                List::new(items)
                    .style(palette.fg)
                    .highlight_style(palette.selected)
                    .highlight_symbol(""),
                parts[2],
                &mut state,
            );
        }
    }

    fn draw_game(&mut self, frame: &mut Frame, area: Rect, palette: &Palette) {
        let focused = self.pane == Pane::Game && !self.overlay();
        let stage_border = if focused {
            palette.accent_color
        } else {
            palette.border_color
        };
        let stage = card_block(palette.stage, stage_border, 1);
        let inner = stage.inner(area);
        frame.render_widget(stage, area);

        let Some(game) = self.game.as_mut() else {
            let body = Layout::vertical([
                Constraint::Percentage(38),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Min(1),
            ])
            .split(inner);
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("● ", Style::default().fg(palette.accent_color)),
                    Span::styled(
                        "Sam",
                        Style::default()
                            .fg(palette.text_color)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]))
                .style(palette.stage_style)
                .alignment(Alignment::Center),
                body[1],
            );
            frame.render_widget(
                Paragraph::new(text::t(self.language, Id::SelectGame))
                    .style(Style::default().fg(palette.muted_color).bg(palette.stage))
                    .alignment(Alignment::Center)
                    .wrap(Wrap { trim: true }),
                body[3],
            );
            return;
        };

        let language = self.language;
        let unlocked = game.achievements.iter().filter(|a| a.is_achieved).count();
        let total = game.achievements.len();
        let tab = game.tab;
        let detail_height = match tab {
            GameTab::Achievements => 4,
            GameTab::Stats => 3,
        };

        let parts = Layout::vertical([
            Constraint::Length(4),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(detail_height),
        ])
        .split(inner);

        // Hero header card inside the central stage.
        let hero_block = card_block(palette.panel, palette.border_color, 1);
        let hero_inner = hero_block.inner(parts[0]);
        frame.render_widget(hero_block, parts[0]);
        let hero_rows =
            Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).split(hero_inner);

        let mut meta = format!("{} · {}", game.app_id, text::t(language, kind_id(game.kind)));
        if !game.developer.is_empty() {
            meta.push_str(" · ");
            meta.push_str(&game.developer);
        }
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    game.name.clone(),
                    Style::default()
                        .fg(palette.text_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!("  {meta}"), Style::default().fg(palette.muted_color)),
            ])),
            hero_rows[0],
        );

        let mut progress_line = Vec::new();
        if total > 0 {
            let pct = (unlocked as f32 / total as f32 * 100.0).round();
            progress_line.extend(progress_spans(unlocked, total, 18, palette));
            progress_line.push(Span::styled(
                format!("  {unlocked}/{total} ({pct:.0}%)"),
                Style::default().fg(palette.muted_color),
            ));
        } else {
            progress_line.push(Span::styled(
                text::unlocked(language, unlocked, total),
                Style::default().fg(palette.muted_color),
            ));
        }
        frame.render_widget(Paragraph::new(Line::from(progress_line)), hero_rows[1]);

        match tab {
            GameTab::Achievements => {
                frame.render_widget(
                    Paragraph::new(Line::from(query_span(
                        text::t(language, Id::FilterAchievements),
                        &game.achievement_query,
                        self.typing == Some(Typing::AchievementFilter),
                        palette.muted_bg,
                        palette,
                    )))
                    .style(Style::default().bg(palette.muted_bg)),
                    parts[1],
                );
                let visible = visible_achievements(game);
                if game.achievement_index >= visible.len() {
                    game.achievement_index = visible.len().saturating_sub(1);
                }
                let items: Vec<ListItem> = visible
                    .iter()
                    .map(|index| {
                        let achievement = &game.achievements[*index];
                        let (mark, mark_color) = if achievement.permission != 0 {
                            ("⊘ ", palette.warn_color)
                        } else if achievement.is_achieved {
                            ("✓ ", palette.ok_color)
                        } else {
                            ("○ ", palette.muted_color)
                        };
                        let name = if achievement.name.is_empty() {
                            achievement.id.as_str()
                        } else {
                            achievement.name.as_str()
                        };
                        let mut spans = vec![
                            Span::styled(mark, Style::default().fg(mark_color)),
                            Span::raw(name.to_string()),
                        ];
                        if let Some(percent) = achievement.global_achieved_percent {
                            spans.push(Span::styled(
                                format!("  {percent:.0}%"),
                                Style::default().fg(palette.muted_color),
                            ));
                        }
                        ListItem::new(Line::from(spans))
                    })
                    .collect();
                let mut state = ListState::default();
                if !visible.is_empty() {
                    state.select(Some(game.achievement_index));
                }
                frame.render_stateful_widget(
                    List::new(items)
                        .style(palette.stage_style)
                        .highlight_style(palette.selected)
                        .highlight_symbol(""),
                    parts[2],
                    &mut state,
                );
                let detail_block = card_block(palette.panel, palette.border_color, 1);
                let detail_inner = detail_block.inner(parts[3]);
                frame.render_widget(detail_block, parts[3]);
                let detail = visible
                    .get(game.achievement_index)
                    .map(|index| achievement_detail_lines(&game.achievements[*index], language, palette))
                    .unwrap_or_default();
                frame.render_widget(
                    Paragraph::new(detail).wrap(Wrap { trim: true }),
                    detail_inner,
                );
            }
            GameTab::Stats => {
                frame.render_widget(
                    Paragraph::new(Line::from(query_span(
                        text::t(language, Id::FilterStats),
                        &game.stat_query,
                        self.typing == Some(Typing::StatFilter),
                        palette.muted_bg,
                        palette,
                    )))
                    .style(Style::default().bg(palette.muted_bg)),
                    parts[1],
                );
                let visible = visible_stats(game);
                if game.stat_index >= visible.len() {
                    game.stat_index = visible.len().saturating_sub(1);
                }
                let editing = self.typing == Some(Typing::StatValue);
                let items: Vec<ListItem> = visible
                    .iter()
                    .enumerate()
                    .map(|(row, index)| {
                        let stat = &game.stats[*index];
                        let id = stat.id();
                        let name = if stat.display_name().is_empty() {
                            id
                        } else {
                            stat.display_name()
                        };
                        let draft = game.drafts.get(id).map(String::as_str).unwrap_or("");
                        let protected = stat.permission() & 2 != 0;
                        let cursor = if editing && row == game.stat_index {
                            "▍"
                        } else {
                            ""
                        };
                        let value_span = if protected {
                            Span::styled(
                                format!(" {draft} "),
                                Style::default().fg(palette.warn_color),
                            )
                        } else {
                            Span::styled(
                                format!(" {draft}{cursor} "),
                                Style::default()
                                    .fg(palette.text_color)
                                    .bg(palette.muted_bg),
                            )
                        };
                        ListItem::new(Line::from(vec![
                            Span::raw(format!("{name}  ")),
                            value_span,
                        ]))
                    })
                    .collect();
                let mut state = ListState::default();
                if !visible.is_empty() {
                    state.select(Some(game.stat_index));
                }
                frame.render_stateful_widget(
                    List::new(items)
                        .style(palette.stage_style)
                        .highlight_style(palette.selected)
                        .highlight_symbol(""),
                    parts[2],
                    &mut state,
                );
                let detail_block = card_block(palette.panel, palette.border_color, 1);
                let detail_inner = detail_block.inner(parts[3]);
                frame.render_widget(detail_block, parts[3]);
                let detail = visible
                    .get(game.stat_index)
                    .map(|index| stat_detail_lines(&game.stats[*index], language, palette))
                    .unwrap_or_default();
                frame.render_widget(
                    Paragraph::new(detail).wrap(Wrap { trim: true }),
                    detail_inner,
                );
            }
        }
    }

    fn draw_status(&self, frame: &mut Frame, area: Rect, palette: &Palette) {
        let block = Block::default()
            .borders(Borders::TOP)
            .border_style(Style::default().fg(palette.border_color).bg(palette.title_bar))
            .style(palette.title_style);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let rows = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).split(inner);

        let (dot_color, message) = if self.inflight > 0 && !matches!(self.notice, Some(Err(_))) {
            (
                palette.warn_color,
                text::t(self.language, Id::TalkingToSteam).to_string(),
            )
        } else {
            match &self.notice {
                Some(Ok(message)) => (palette.ok_color, message.text(self.language)),
                Some(Err(message)) => (palette.error_color, message.text(self.language)),
                None => (palette.ok_color, text::t(self.language, Id::Ready).to_string()),
            }
        };

        let status_cols = Layout::horizontal([Constraint::Min(1), Constraint::Length(16)]).split(rows[0]);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(" ● ", Style::default().fg(dot_color).bg(palette.title_bar)),
                Span::styled(
                    message,
                    Style::default()
                        .fg(palette.text_color)
                        .bg(palette.title_bar),
                ),
            ])),
            status_cols[0],
        );
        frame.render_widget(
            Paragraph::new(format!("Sam {} ", env!("CARGO_PKG_VERSION")))
                .style(Style::default().fg(palette.muted_color).bg(palette.title_bar))
                .alignment(Alignment::Right),
            status_cols[1],
        );
        frame.render_widget(
            Paragraph::new(self.hint_line(palette)),
            rows[1],
        );
    }

    fn hint_line(&self, palette: &Palette) -> Line<'static> {
        let language = self.language;
        let commands: Vec<(&str, String)> = if self.confirm.is_some() {
            vec![
                ("←→", String::new()),
                ("enter", String::new()),
                ("esc", text::t(language, Id::Cancel).to_string()),
            ]
        } else if self.appearance || self.settings || self.help {
            vec![
                ("↑↓", String::new()),
                ("enter", String::new()),
                ("esc", text::t(language, Id::Cancel).to_string()),
            ]
        } else if self.typing == Some(Typing::StatValue) {
            vec![
                ("enter", text::t(language, Id::Save).to_string()),
                ("esc", text::t(language, Id::Cancel).to_string()),
            ]
        } else if self.typing.is_some() {
            vec![("esc", text::t(language, Id::Cancel).to_string())]
        } else if self.pane == Pane::Library {
            vec![
                ("?", text::t(language, Id::Help).to_string()),
                ("/", text::t(language, Id::SearchGames).to_string()),
                ("r", text::t(language, Id::Refresh).to_string()),
                ("h", text::t(language, Id::HideJunk).to_string()),
                ("s", text::t(language, Id::Settings).to_string()),
                ("q", text::t(language, Id::Quit).to_string()),
            ]
        } else if self
            .game
            .as_ref()
            .is_some_and(|game| game.tab == GameTab::Stats)
        {
            vec![
                ("esc", text::t(language, Id::BackLibrary).to_string()),
                ("tab", text::t(language, Id::Achievements).to_string()),
                ("enter", text::t(language, Id::Save).to_string()),
                ("/", text::t(language, Id::FilterStats).to_string()),
                ("r", text::t(language, Id::Refresh).to_string()),
                ("?", text::t(language, Id::Help).to_string()),
            ]
        } else {
            vec![
                ("esc", text::t(language, Id::BackLibrary).to_string()),
                ("tab", text::t(language, Id::Stats).to_string()),
                ("space", String::new()),
                ("u", text::t(language, Id::UnlockAll).to_string()),
                ("x", text::t(language, Id::ResetAll).to_string()),
                ("l", text::t(language, Id::Launch).to_string()),
                ("?", text::t(language, Id::Help).to_string()),
            ]
        };

        let mut spans = vec![Span::styled(" ", palette.title_style)];
        for (index, (key, label)) in commands.iter().enumerate() {
            if index > 0 {
                spans.push(Span::styled("  ", palette.title_style));
            }
            spans.push(Span::styled(
                format!(" {key} "),
                Style::default()
                    .fg(palette.accent_color)
                    .bg(palette.muted_bg)
                    .add_modifier(Modifier::BOLD),
            ));
            if !label.is_empty() {
                spans.push(Span::styled(
                    format!(" {label}"),
                    Style::default().fg(palette.muted_color).bg(palette.title_bar),
                ));
            }
        }
        Line::from(spans)
    }

    fn draw_settings(&self, frame: &mut Frame, area: Rect, palette: &Palette) {
        let popup = centered(area, 60, 20);
        frame.render_widget(Clear, popup);
        let block = modal_block(text::t(self.language, Id::Settings), palette);
        let inner = block.inner(popup);
        frame.render_widget(block, popup);

        let mut lines = vec![
            menu_row(
                self.settings_index == 0,
                text::t(self.language, Id::Appearance),
                self.theme.name(),
                palette,
            ),
            Line::from(""),
            Line::from(Span::styled(
                text::t(self.language, Id::Language).to_uppercase(),
                Style::default()
                    .fg(palette.muted_color)
                    .add_modifier(Modifier::BOLD),
            )),
        ];
        for (index, language) in Language::ALL.iter().enumerate() {
            lines.push(settings_row(
                self.settings_index == index + 1,
                self.language == *language,
                language.native_name(),
                palette,
            ));
        }
        lines.push(Line::from(""));
        lines.push(menu_row(
            self.settings_index == Language::ALL.len() + 1,
            text::t(self.language, Id::CheckUpdates),
            self.update_label(),
            palette,
        ));

        let languages = Language::ALL.len();
        let cursor = if self.settings_index == 0 {
            0
        } else if self.settings_index <= languages {
            self.settings_index + 2
        } else {
            self.settings_index + 3
        };
        let height = inner.height as usize;
        let offset = cursor.saturating_sub(height.saturating_sub(1));
        let visible: Vec<Line> = lines.into_iter().skip(offset).collect();
        frame.render_widget(Paragraph::new(visible), inner);
    }

    fn update_label(&self) -> &'static str {
        let id = match self.update_check {
            UpdateCheck::Idle => return env!("CARGO_PKG_VERSION"),
            UpdateCheck::Checking => Id::CheckingUpdates,
            UpdateCheck::Current => Id::UpToDate,
            UpdateCheck::Available => Id::UpdateAvailable,
            UpdateCheck::Failed => Id::UpdateCheckFailed,
        };
        text::t(self.language, id)
    }

    fn draw_appearance(&self, frame: &mut Frame, area: Rect, palette: &Palette) {
        let popup = centered(area, 42, 22);
        frame.render_widget(Clear, popup);
        let block = modal_block(text::t(self.language, Id::Appearance), palette);
        let inner = block.inner(popup);
        frame.render_widget(block, popup);
        let parts = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).split(inner);

        frame.render_widget(
            Paragraph::new(Line::from(query_span(
                text::t(self.language, Id::Search),
                &self.theme_query,
                true,
                palette.muted_bg,
                palette,
            )))
            .style(Style::default().bg(palette.muted_bg)),
            parts[0],
        );

        let themes = self.filtered_themes();
        let height = parts[1].height as usize;
        let offset = self.theme_index.saturating_sub(height.saturating_sub(1));
        let lines: Vec<Line> = themes
            .iter()
            .enumerate()
            .skip(offset)
            .take(height)
            .map(|(index, theme)| {
                let active = index == self.theme_index;
                let current = *theme == self.theme_saved;
                let style = if active {
                    palette.selected
                } else if current {
                    Style::default().fg(palette.accent_color)
                } else {
                    Style::default().fg(palette.text_color)
                };
                let dot = if active || current { "●" } else { "○" };
                Line::from(format!(" {dot} {}", theme.name())).style(style)
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), parts[1]);
    }

    fn draw_help(&self, frame: &mut Frame, area: Rect, palette: &Palette) {
        let popup = centered(area, 58, 22);
        frame.render_widget(Clear, popup);
        let block = modal_block(text::t(self.language, Id::Help), palette);
        let inner = block.inner(popup);
        frame.render_widget(block, popup);
        let language = self.language;
        let section = Style::default()
            .fg(palette.accent_color)
            .add_modifier(Modifier::BOLD);
        let lines = vec![
            Line::from(text::t(language, Id::Library).to_uppercase()).style(section),
            help_row("?", text::t(language, Id::Help), palette),
            help_row("/", text::t(language, Id::SearchGames), palette),
            help_row("↑↓", "j k", palette),
            help_row("r", text::t(language, Id::Refresh), palette),
            help_row("h", text::t(language, Id::HideJunk), palette),
            help_row("s", text::t(language, Id::Settings), palette),
            help_row("q", text::t(language, Id::Quit), palette),
            Line::from(""),
            Line::from(text::t(language, Id::Achievements).to_uppercase()).style(section),
            help_row("esc", text::t(language, Id::BackLibrary), palette),
            help_row("tab", text::t(language, Id::Stats), palette),
            help_row("space", "✓ / ○", palette),
            help_row("u", text::t(language, Id::UnlockAll), palette),
            help_row("x", text::t(language, Id::ResetAll), palette),
            help_row("l", text::t(language, Id::Launch), palette),
            help_row("enter", text::t(language, Id::Save), palette),
        ];
        let height = inner.height as usize;
        frame.render_widget(
            Paragraph::new(lines.into_iter().take(height).collect::<Vec<_>>()),
            inner,
        );
    }

    fn draw_confirm(&self, frame: &mut Frame, area: Rect, palette: &Palette) {
        let Some(confirm) = self.confirm else {
            return;
        };
        let popup = centered(area, 58, 9);
        frame.render_widget(Clear, popup);
        let block = modal_block(text::t(self.language, Id::Confirm), palette);
        let inner = block.inner(popup);
        frame.render_widget(block, popup);

        let question = match confirm {
            Confirm::UnlockAll => text::t(self.language, Id::UnlockPrompt),
            Confirm::Reset => text::t(self.language, Id::ResetPrompt),
        };
        let parts = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(inner);
        frame.render_widget(
            Paragraph::new(question)
                .style(Style::default().fg(palette.text_color))
                .wrap(Wrap { trim: true }),
            parts[0],
        );
        let cancel = action_button(
            text::t(self.language, Id::Cancel),
            !self.confirm_accept,
            false,
            palette,
        );
        let continue_label = action_button(
            text::t(self.language, Id::Continue),
            self.confirm_accept,
            confirm == Confirm::Reset,
            palette,
        );
        frame.render_widget(
            Paragraph::new(Line::from(vec![cancel, Span::raw("  "), continue_label]))
                .alignment(Alignment::Right),
            parts[1],
        );
    }
}

fn query_update() -> UpdateCheck {
    let local = env!("SAM_GIT_COMMIT");
    if local.is_empty() {
        return UpdateCheck::Failed;
    }
    let output = Command::new("git")
        .args([
            "ls-remote",
            "git@github.com:luisitoluis/sam-macos-rs.git",
            "refs/heads/master",
        ])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env(
            "GIT_SSH_COMMAND",
            "ssh -o BatchMode=yes -o ConnectTimeout=8",
        )
        .output();
    match output {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            let remote = text.split_whitespace().next().unwrap_or("");
            if remote.is_empty() {
                UpdateCheck::Failed
            } else if remote == local {
                UpdateCheck::Current
            } else {
                UpdateCheck::Available
            }
        }
        _ => UpdateCheck::Failed,
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct TuiSettings {
    theme: String,
    language: String,
}

fn settings_path() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME")?;
    let dir = std::path::PathBuf::from(home).join("Library/Application Support/Sam");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("tui-settings.json"))
}

fn settings_row(cursor: bool, selected: bool, label: &str, palette: &Palette) -> Line<'static> {
    let mark = if selected { "●" } else { "○" };
    let pointer = if cursor { "▸" } else { " " };
    let style = if cursor {
        palette.selected
    } else if selected {
        Style::default().fg(palette.accent_color)
    } else {
        Style::default().fg(palette.text_color)
    };
    Line::from(format!("{pointer} {mark} {label}")).style(style)
}

fn menu_row(cursor: bool, label: &str, value: &str, palette: &Palette) -> Line<'static> {
    let pointer = if cursor { "▸" } else { " " };
    let style = if cursor {
        palette.selected
    } else {
        Style::default().fg(palette.text_color)
    };
    Line::from(format!("{pointer} {label}   {value}")).style(style)
}

fn achievement_detail_lines(
    achievement: &AchievementInfo,
    language: Language,
    palette: &Palette,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if !achievement.description.is_empty() {
        lines.push(Line::from(Span::styled(
            achievement.description.clone(),
            Style::default().fg(palette.text_color),
        )));
    }
    let mut meta = vec![Span::styled(
        achievement.id.clone(),
        Style::default().fg(palette.muted_color),
    )];
    if achievement.permission != 0 {
        meta.push(Span::raw("  "));
        meta.push(badge(
            text::t(language, Id::Protected),
            palette.warn_color,
            palette.muted_bg,
        ));
    }
    if let Some(percent) = achievement.global_achieved_percent {
        meta.push(Span::styled(
            format!("  · {}", text::of_players(language, percent)),
            Style::default().fg(palette.muted_color),
        ));
    }
    lines.push(Line::from(meta));
    lines
}

fn stat_detail_lines(stat: &StatInfo, language: Language, palette: &Palette) -> Vec<Line<'static>> {
    let mut meta = vec![Span::styled(
        stat.id().to_string(),
        Style::default().fg(palette.muted_color),
    )];
    if stat.permission() & 2 != 0 {
        meta.push(Span::raw("  "));
        meta.push(badge(
            text::t(language, Id::Protected),
            palette.warn_color,
            palette.muted_bg,
        ));
    }
    let increment_only = match stat {
        StatInfo::Integer(stat) => stat.is_increment_only,
        StatInfo::Float(stat) => stat.is_increment_only,
    };
    if increment_only {
        meta.push(Span::raw("  "));
        meta.push(badge(
            text::t(language, Id::IncrementOnly),
            palette.accent_color,
            palette.muted_bg,
        ));
    }
    vec![Line::from(meta)]
}

fn help_row(key: &str, label: &str, palette: &Palette) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("  {key:<7}"),
            Style::default()
                .fg(palette.accent_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(label.to_string(), Style::default().fg(palette.muted_color)),
    ])
}

fn sorted_apps(mut apps: Vec<AppModel>) -> Vec<AppModel> {
    apps.sort_by_cached_key(|app| app.app_name.to_lowercase());
    apps
}

fn kind_id(kind: AppModelType) -> Id {
    match kind {
        AppModelType::App => Id::KindApp,
        AppModelType::Mod => Id::KindMod,
        AppModelType::Demo => Id::KindDemo,
        AppModelType::Junk => Id::KindJunk,
    }
}

fn visible_achievements(game: &GameView) -> Vec<usize> {
    let query = game.achievement_query.to_lowercase();
    game.achievements
        .iter()
        .enumerate()
        .filter(|(_, achievement)| {
            query.is_empty()
                || achievement.name.to_lowercase().contains(&query)
                || achievement.id.to_lowercase().contains(&query)
                || achievement.description.to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect()
}

fn visible_stats(game: &GameView) -> Vec<usize> {
    let query = game.stat_query.to_lowercase();
    game.stats
        .iter()
        .enumerate()
        .filter(|(_, stat)| {
            query.is_empty()
                || stat.id().to_lowercase().contains(&query)
                || stat.display_name().to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect()
}

fn drafts_from(stats: &[StatInfo]) -> HashMap<String, String> {
    stats
        .iter()
        .map(|stat| {
            let value = match stat {
                StatInfo::Integer(stat) => stat.int_value.to_string(),
                StatInfo::Float(stat) => stat.float_value.to_string(),
            };
            (stat.id().to_string(), value)
        })
        .collect()
}
