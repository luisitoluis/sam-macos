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

//! Main window shell:
//! - 40px top title bar (`Sam / <Game>`) with quick controls
//! - Left library dock (`GAMES`)
//! - Deep `#08090B` stage & active game view
//! - 28px bottom status bar with semantic status indicator dot

use super::dialogs;
use super::game_view;
use super::install_look;
use super::library_panel;
use super::settings;
use super::theme::{GuiTheme, Palette};
use super::update::{UpdateCheck, query_update};
use super::widgets::{icon_button, segment, segment_group, status_dot};
use super::worker::{Job, StatValue, UiEvent, drafts_from, sorted_apps, steam_worker};
use crate::backend::app_lister::{AppModel, AppModelType, cached_owned_apps};
use crate::backend::stat_definitions::{AchievementInfo, StatInfo};
use crate::text::{self, Id, Language, Message};
use eframe::egui;
use std::collections::HashMap;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Title bar height (`40px`).
pub const TOP_HEIGHT: f32 = 40.0;
/// Status bar height (`28px`).
pub const STATUS_HEIGHT: f32 = 28.0;

pub enum UiAction {
    RefreshApps,
    Open(u32),
    Close,
    Reload,
    SetAchievement { id: String, unlocked: bool },
    AskUnlockAll,
    AskReset,
    UnlockAll,
    Reset,
    SaveStat(String),
    Launch,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GameTab {
    Achievements,
    Stats,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    UnlockAll,
    Reset,
}

pub struct GameView {
    pub app_id: u32,
    pub name: String,
    pub developer: String,
    pub image_url: Option<String>,
    pub kind: AppModelType,
    pub tab: GameTab,
    pub loading: bool,
    pub achievements: Vec<AchievementInfo>,
    pub stats: Vec<StatInfo>,
    pub stat_drafts: HashMap<String, String>,
    pub achievement_query: String,
    pub stat_query: String,
}

pub struct SamApp {
    jobs: Sender<Job>,
    events: Receiver<UiEvent>,
    shutdown_done: Receiver<()>,
    worker: Option<JoinHandle<()>>,
    inflight: u32,
    apps: Vec<AppModel>,
    search: String,
    hide_junk: bool,
    game: Option<GameView>,
    notice: Option<Result<Message, Message>>,
    confirm: Option<ConfirmAction>,
    auto_open: Option<u32>,
    pub theme: GuiTheme,
    theme_query: String,
    language: Language,
    settings_open: bool,
    update_tx: Sender<UpdateCheck>,
    update_rx: Receiver<UpdateCheck>,
    update_check: UpdateCheck,
    loading_apps: bool,
}

impl SamApp {
    pub fn new(auto_open: Option<u32>) -> Self {
        let (job_tx, job_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let (shutdown_tx, shutdown_rx) = mpsc::channel();
        let (update_tx, update_rx) = mpsc::channel();
        let worker = thread::spawn(move || steam_worker(job_rx, event_tx, shutdown_tx));

        let mut app = Self {
            jobs: job_tx,
            events: event_rx,
            shutdown_done: shutdown_rx,
            worker: Some(worker),
            inflight: 0,
            apps: Vec::new(),
            search: String::new(),
            hide_junk: true,
            game: None,
            notice: Some(Ok(Message::Phrase(Id::LoadingLibrary))),
            confirm: None,
            auto_open,
            theme: GuiTheme::default(),
            theme_query: String::new(),
            language: Language::from_locale(),
            settings_open: false,
            update_tx,
            update_rx,
            update_check: UpdateCheck::Idle,
            loading_apps: false,
        };
        if let Some(apps) = cached_owned_apps() {
            app.apps = sorted_apps(apps);
        }
        app.load_apps();
        if let Some(app_id) = app
            .auto_open
            .filter(|id| app.apps.iter().any(|a| a.app_id == *id))
        {
            app.auto_open = None;
            app.open_app(app_id);
        }
        app
    }

    pub fn restore(&mut self) {
        let (theme, language) = settings::load_settings();
        if let Some(theme) = theme {
            self.theme = theme;
        }
        if let Some(language) = language {
            self.language = language;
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

    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.events.try_recv() {
            self.inflight = self.inflight.saturating_sub(1);
            self.handle(event);
        }
        while let Ok(update) = self.update_rx.try_recv() {
            self.update_check = update;
        }
        if self.inflight > 0 || self.update_check == UpdateCheck::Checking {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn handle(&mut self, event: UiEvent) {
        match event {
            UiEvent::Apps(result) => match result {
                Ok(apps) => {
                    self.loading_apps = false;
                    let count = apps.len();
                    self.apps = sorted_apps(apps);
                    self.notice = Some(Ok(Message::Games(count)));
                    if let Some(app_id) = self.auto_open.take() {
                        self.open_app(app_id);
                    }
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
                            game.stat_drafts = drafts_from(&list);
                            game.stats = list;
                            self.notice = Some(Ok(Message::Phrase(message)));
                        }
                        Err(err) => self.notice = Some(Err(Message::Own(err))),
                    }
                }
            }
            UiEvent::Closed => {}
            UiEvent::Notice(notice) => {
                if let Some(game) = self.game.as_mut() {
                    game.loading = false;
                }
                self.notice = Some(match notice {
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
                game.stat_drafts = drafts_from(&list);
                game.stats = list;
            }
            Err(err) => error = Some(err),
        }
        let loaded_name = game.name.clone();
        self.notice = Some(match (error, message) {
            (Some(err), _) => Err(Message::Own(err)),
            (None, Some(message)) => Ok(Message::Phrase(message)),
            (None, None) => Ok(Message::Loaded(loaded_name)),
        });
    }

    fn open_app(&mut self, app_id: u32) {
        if self.game.as_ref().is_some_and(|game| game.app_id == app_id) {
            return;
        }
        let previous = self.game.as_ref().map(|game| game.app_id);
        let app = self.apps.iter().find(|app| app.app_id == app_id);
        self.game = Some(GameView {
            app_id,
            name: app
                .map(|app| app.app_name.clone())
                .unwrap_or_else(|| format!("{} {app_id}", text::t(self.language, Id::AppWord))),
            developer: app.map(|app| app.developer.clone()).unwrap_or_default(),
            image_url: app.and_then(|app| app.image_url.clone()),
            kind: app.map(|app| app.app_type).unwrap_or(AppModelType::App),
            tab: GameTab::Achievements,
            loading: true,
            achievements: Vec::new(),
            stats: Vec::new(),
            stat_drafts: HashMap::new(),
            achievement_query: String::new(),
            stat_query: String::new(),
        });
        self.confirm = None;
        self.send(Job::OpenApp { app_id, previous });
    }

    fn apply(&mut self, action: UiAction) {
        match action {
            UiAction::RefreshApps => self.load_apps(),
            UiAction::Open(app_id) => self.open_app(app_id),
            UiAction::Close => {
                if let Some(game) = self.game.take() {
                    self.confirm = None;
                    self.send(Job::Close(game.app_id));
                }
            }
            UiAction::Reload => {
                if let Some(game) = self.game.as_mut() {
                    let app_id = game.app_id;
                    game.loading = true;
                    self.send(Job::Reload(app_id));
                }
            }
            UiAction::SetAchievement { id, unlocked } => {
                if let Some(game) = self.game.as_ref() {
                    self.send(Job::SetAchievement {
                        app_id: game.app_id,
                        achievement_id: id,
                        unlocked,
                    });
                }
            }
            UiAction::AskUnlockAll => self.confirm = Some(ConfirmAction::UnlockAll),
            UiAction::AskReset => self.confirm = Some(ConfirmAction::Reset),
            UiAction::UnlockAll => {
                if let Some(game) = self.game.as_mut() {
                    let app_id = game.app_id;
                    game.loading = true;
                    self.send(Job::UnlockAll(app_id));
                }
            }
            UiAction::Reset => {
                if let Some(game) = self.game.as_mut() {
                    let app_id = game.app_id;
                    game.loading = true;
                    self.send(Job::Reset(app_id));
                }
            }
            UiAction::SaveStat(stat_id) => self.save_stat(stat_id),
            UiAction::Launch => self.launch_current_game(),
        }
    }

    fn save_stat(&mut self, stat_id: String) {
        let Some(game) = self.game.as_ref() else {
            return;
        };
        let Some(draft) = game.stat_drafts.get(&stat_id) else {
            return;
        };
        let Some(stat) = game.stats.iter().find(|stat| stat.id() == stat_id) else {
            return;
        };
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
        self.send(Job::SaveStat {
            app_id: game.app_id,
            stat_id,
            value,
        });
    }

    fn launch_current_game(&mut self) {
        let Some(app_id) = self.game.as_ref().map(|game| game.app_id) else {
            return;
        };
        match Command::new("open")
            .arg(format!("steam://run/{app_id}"))
            .spawn()
        {
            Ok(_) => self.notice = Some(Ok(Message::Phrase(Id::OpeningGame))),
            Err(err) => self.notice = Some(Err(Message::OpenFailed(err.to_string()))),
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

    /// 40px top bar (`Sam / <Game>` breadcrumb on left,
    /// segmented switcher + settings on right).
    fn top_bar(&mut self, ui: &mut egui::Ui, palette: &Palette) -> Vec<UiAction> {
        let mut actions = Vec::new();
        let language = self.language;
        let busy = self.inflight > 0;

        // Allow dragging the window from empty title bar space.
        let bar_rect = ui.max_rect();
        let drag_resp = ui.interact(
            bar_rect,
            egui::Id::unique("titlebar-drag"),
            egui::Sense::drag(),
        );
        if drag_resp.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        ui.horizontal_centered(|ui| {
            // Reserve space for native macOS traffic lights.
            ui.add_space(74.0);

            if self.game.is_some() {
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(
                            egui::RichText::new("Sam")
                                .size(13.0)
                                .strong()
                                .color(palette.muted),
                        )
                        .frame(false),
                    )
                    .on_hover_text(text::t(language, Id::BackLibrary))
                    .clicked()
                {
                    actions.push(UiAction::Close);
                }
                ui.label(egui::RichText::new("/").size(13.0).color(palette.muted));
                if let Some(game) = self.game.as_ref() {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&game.name)
                                .size(13.0)
                                .strong()
                                .color(palette.text),
                        )
                        .truncate(),
                    );
                }
            } else {
                ui.label(
                    egui::RichText::new("Sam")
                        .size(13.0)
                        .strong()
                        .color(palette.text),
                );
                ui.label(egui::RichText::new("/").size(13.0).color(palette.muted));
                ui.label(
                    egui::RichText::new(text::t(language, Id::Library))
                        .size(13.0)
                        .color(palette.muted),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if icon_button(
                    ui,
                    palette,
                    true,
                    "⚙",
                    text::t(language, Id::Settings),
                )
                .clicked()
                {
                    self.settings_open = true;
                }
                if self.game.is_some() {
                    if icon_button(
                        ui,
                        palette,
                        !busy,
                        "↻",
                        text::t(language, Id::Refresh),
                    )
                    .clicked()
                    {
                        actions.push(UiAction::Reload);
                    }
                    if let Some(game) = self.game.as_mut() {
                        segment_group(ui, palette, |ui| {
                            if segment(
                                ui,
                                palette,
                                game.tab == GameTab::Stats,
                                text::t(language, Id::Stats),
                            )
                            .clicked()
                            {
                                game.tab = GameTab::Stats;
                            }
                            if segment(
                                ui,
                                palette,
                                game.tab == GameTab::Achievements,
                                text::t(language, Id::Achievements),
                            )
                            .clicked()
                            {
                                game.tab = GameTab::Achievements;
                            }
                        });
                    }
                }
            });
        });

        actions
    }

    /// 28px bottom status bar (`dot + status` on left,
    /// tabular metadata on right).
    fn status_bar(&self, ui: &mut egui::Ui, palette: &Palette) {
        let language = self.language;
        let (dot_color, message) = if self.inflight > 0 {
            let text = match &self.notice {
                Some(Ok(message)) => message.text(language),
                _ => text::t(language, Id::TalkingToSteam).to_owned(),
            };
            (palette.warn, text)
        } else {
            match &self.notice {
                Some(Err(message)) => (palette.error, message.text(language)),
                Some(Ok(message)) => (palette.ok, message.text(language)),
                None => (palette.ok, text::t(language, Id::Ready).to_owned()),
            }
        };

        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            if self.inflight > 0 {
                ui.spinner();
            } else {
                status_dot(ui, dot_color, 7.0);
            }
            ui.add(
                egui::Label::new(
                    egui::RichText::new(message)
                        .size(11.5)
                        .color(palette.muted),
                )
                .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.label(
                    egui::RichText::new(format!("Sam {}", env!("CARGO_PKG_VERSION")))
                        .size(11.5)
                        .monospace()
                        .color(palette.muted),
                );
                if !self.apps.is_empty() {
                    ui.label(
                        egui::RichText::new(text::shown(language, self.apps.len()))
                            .size(11.5)
                            .monospace()
                            .color(palette.muted),
                    );
                }
            });
        });
    }
}

impl Drop for SamApp {
    fn drop(&mut self) {
        settings::store_settings(self.theme, self.language);
        let _ = self.jobs.send(Job::Shutdown);
        if self
            .shutdown_done
            .recv_timeout(Duration::from_secs(20))
            .is_ok()
            && let Some(handle) = self.worker.take()
        {
            let _ = handle.join();
        }
    }
}

impl eframe::App for SamApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let palette = self.theme.palette();
        let theme_before = self.theme;
        let language_before = self.language;
        let mut actions = Vec::new();

        // Top 40px studio title bar.
        let top = egui::Panel::top("title-bar")
            .exact_size(TOP_HEIGHT)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(palette.title_bar)
                    .inner_margin(egui::Margin::symmetric(10, 0)),
            )
            .show(ui, |ui| actions.extend(self.top_bar(ui, &palette)));
        ui.painter().hline(
            ui.ctx().viewport_rect().x_range(),
            top.response.rect.bottom(),
            egui::Stroke::new(1.0, palette.border),
        );

        // Bottom 28px status bar.
        let bottom = egui::Panel::bottom("status-bar")
            .exact_size(STATUS_HEIGHT)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(palette.title_bar)
                    .inner_margin(egui::Margin::symmetric(12, 0)),
            )
            .show(ui, |ui| self.status_bar(ui, &palette));
        ui.painter().hline(
            ui.ctx().viewport_rect().x_range(),
            bottom.response.rect.top(),
            egui::Stroke::new(1.0, palette.border),
        );

        // Left library dock (`GAMES`).
        let selected_app_id = self.game.as_ref().map(|game| game.app_id);
        let library = egui::Panel::left("library")
            .resizable(true)
            .default_size(240.0)
            .min_size(190.0)
            .max_size(380.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(palette.panel)
                    .inner_margin(egui::Margin::symmetric(10, 12)),
            )
            .show(ui, |ui| {
                actions.extend(library_panel::show(
                    ui,
                    &palette,
                    library_panel::LibraryPanelProps {
                        apps: &self.apps,
                        search: &mut self.search,
                        hide_junk: &mut self.hide_junk,
                        selected_app_id,
                        inflight: self.inflight,
                        loading_apps: self.loading_apps,
                        language: self.language,
                    },
                ));
            });
        ui.painter().vline(
            library.response.rect.right(),
            egui::Rangef::new(top.response.rect.bottom(), bottom.response.rect.top()),
            egui::Stroke::new(1.0, palette.border),
        );

        // Central stage.
        let busy = self.inflight > 0;
        let error = match &self.notice {
            Some(Err(message)) => Some(message.text(self.language)),
            _ => None,
        };
        let app_count = self.apps.len();
        let language = self.language;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.stage)
                    .inner_margin(egui::Margin::symmetric(18, 16)),
            )
            .show(ui, |ui| {
                if let Some(message) = error.as_deref() {
                    dialogs::problem_banner(ui, &palette, message);
                    ui.add_space(12.0);
                }
                match self.game.as_mut() {
                    Some(game) => {
                        actions.extend(game_view::show_game(ui, &palette, game, busy, language));
                    }
                    None => {
                        game_view::show_empty(ui, &palette, language, app_count);
                    }
                }
            });

        if let Some(action) =
            dialogs::confirm_window(ui.ctx(), &palette, self.language, &mut self.confirm)
        {
            actions.push(action);
        }

        if self.settings_open {
            let check_updates = settings::show(
                ui.ctx(),
                &palette,
                settings::SettingsState {
                    open: &mut self.settings_open,
                    theme: &mut self.theme,
                    theme_query: &mut self.theme_query,
                    language: &mut self.language,
                    update_check: self.update_check,
                },
            );
            if check_updates {
                self.check_for_update();
            }
        }

        if self.theme != theme_before {
            install_look(ui.ctx(), self.theme);
        }

        for action in actions {
            self.apply(action);
        }

        if self.theme != theme_before || self.language != language_before {
            settings::store_settings(self.theme, self.language);
        }
    }
}
