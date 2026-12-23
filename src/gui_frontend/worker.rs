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

//! Background worker thread handling blocking Steam IPC requests.

use crate::backend::app_lister::AppModel;
use crate::backend::stat_definitions::{AchievementInfo, StatInfo};
use crate::gui_frontend::request::{
    GetAchievements, GetStats, GetSubscribedAppList, LaunchApp, Request, ResetStats,
    SetAchievement, SetFloatStat, SetIntStat, Shutdown, StopApp, StoreStatsAndAchievements,
    UnlockAllAchievements,
};
use crate::text::Id;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender};

pub enum Job {
    Shutdown,
    LoadApps,
    OpenApp {
        app_id: u32,
        previous: Option<u32>,
    },
    Close(u32),
    Reload(u32),
    SetAchievement {
        app_id: u32,
        achievement_id: String,
        unlocked: bool,
    },
    UnlockAll(u32),
    Reset(u32),
    SaveStat {
        app_id: u32,
        stat_id: String,
        value: StatValue,
    },
}

pub enum StatValue {
    Int(i32),
    Float(f32),
}

pub enum UiEvent {
    Apps(Result<Vec<AppModel>, String>),
    Details {
        app_id: u32,
        achievements: Result<Vec<AchievementInfo>, String>,
        stats: Result<Vec<StatInfo>, String>,
        message: Option<Id>,
    },
    Achievements {
        app_id: u32,
        achievements: Result<Vec<AchievementInfo>, String>,
        message: Id,
    },
    Stats {
        app_id: u32,
        stats: Result<Vec<StatInfo>, String>,
        message: Id,
    },
    Closed,
    Notice(Result<String, String>),
}

pub fn sorted_apps(mut apps: Vec<AppModel>) -> Vec<AppModel> {
    apps.sort_by_cached_key(|app| app.app_name.to_lowercase());
    apps
}

pub fn drafts_from(stats: &[StatInfo]) -> HashMap<String, String> {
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

pub fn steam_worker(jobs: Receiver<Job>, events: Sender<UiEvent>, shutdown_done: Sender<()>) {
    while let Ok(job) = jobs.recv() {
        let event = match job {
            Job::Shutdown => {
                let _ = Shutdown.request();
                let _ = shutdown_done.send(());
                break;
            }
            Job::LoadApps => UiEvent::Apps(
                GetSubscribedAppList
                    .request()
                    .map_err(|err| err.to_string()),
            ),
            Job::OpenApp { app_id, previous } => open_app(app_id, previous),
            Job::Close(app_id) => {
                let _ = (StopApp { app_id }).request();
                UiEvent::Closed
            }
            Job::Reload(app_id) => load_details(app_id, None),
            Job::SetAchievement {
                app_id,
                achievement_id,
                unlocked,
            } => set_achievement(app_id, achievement_id, unlocked),
            Job::UnlockAll(app_id) => unlock_all(app_id),
            Job::Reset(app_id) => reset_app(app_id),
            Job::SaveStat {
                app_id,
                stat_id,
                value,
            } => save_stat(app_id, stat_id, value),
        };

        if events.send(event).is_err() {
            break;
        }
    }
}

fn open_app(app_id: u32, previous: Option<u32>) -> UiEvent {
    if let Some(previous) = previous
        && previous != app_id
        && let Err(err) = (StopApp { app_id: previous }).request()
    {
        return UiEvent::Notice(Err(err.to_string()));
    }

    if let Err(err) = (LaunchApp { app_id }).request() {
        return UiEvent::Notice(Err(err.to_string()));
    }
    load_details(app_id, None)
}

fn load_details(app_id: u32, message: Option<Id>) -> UiEvent {
    UiEvent::Details {
        app_id,
        achievements: GetAchievements { app_id }
            .request()
            .map_err(|err| err.to_string()),
        stats: GetStats { app_id }.request().map_err(|err| err.to_string()),
        message,
    }
}

fn set_achievement(app_id: u32, achievement_id: String, unlocked: bool) -> UiEvent {
    let result = SetAchievement {
        app_id,
        achievement_id,
        unlocked,
        store: true,
    }
    .request();

    if let Err(err) = result {
        return UiEvent::Notice(Err(err.to_string()));
    }

    match (GetAchievements { app_id }.request()) {
        Ok(achievements) => UiEvent::Achievements {
            app_id,
            achievements: Ok(achievements),
            message: Id::AchievementUpdated,
        },
        Err(err) => UiEvent::Notice(Err(err.to_string())),
    }
}

fn unlock_all(app_id: u32) -> UiEvent {
    if let Err(err) = (UnlockAllAchievements { app_id }).request() {
        return UiEvent::Notice(Err(err.to_string()));
    }

    match (GetAchievements { app_id }.request()) {
        Ok(achievements) => UiEvent::Achievements {
            app_id,
            achievements: Ok(achievements),
            message: Id::AchievementsUnlocked,
        },
        Err(err) => UiEvent::Notice(Err(err.to_string())),
    }
}

fn reset_app(app_id: u32) -> UiEvent {
    if let Err(err) = (ResetStats {
        app_id,
        achievements_too: true,
    }
    .request())
    {
        return UiEvent::Notice(Err(err.to_string()));
    }
    load_details(app_id, Some(Id::StatsReset))
}

fn save_stat(app_id: u32, stat_id: String, value: StatValue) -> UiEvent {
    let saved = match value {
        StatValue::Int(value) => SetIntStat {
            app_id,
            stat_id,
            value,
        }
        .request(),
        StatValue::Float(value) => SetFloatStat {
            app_id,
            stat_id,
            value,
        }
        .request(),
    };

    if let Err(err) = saved {
        return UiEvent::Notice(Err(err.to_string()));
    }
    if let Err(err) = (StoreStatsAndAchievements { app_id }).request() {
        return UiEvent::Notice(Err(err.to_string()));
    }

    match (GetStats { app_id }.request()) {
        Ok(stats) => UiEvent::Stats {
            app_id,
            stats: Ok(stats),
            message: Id::StatSaved,
        },
        Err(err) => UiEvent::Notice(Err(err.to_string())),
    }
}
