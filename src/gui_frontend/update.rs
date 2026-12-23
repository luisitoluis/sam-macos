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

//! Background update checker against the upstream GitHub repository.

use crate::text::{self, Id, Language};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateCheck {
    Idle,
    Checking,
    Current,
    Available,
    Failed,
}

impl UpdateCheck {
    pub fn label(self, language: Language) -> String {
        let id = match self {
            UpdateCheck::Idle => return env!("CARGO_PKG_VERSION").to_owned(),
            UpdateCheck::Checking => Id::CheckingUpdates,
            UpdateCheck::Current => Id::UpToDate,
            UpdateCheck::Available => Id::UpdateAvailable,
            UpdateCheck::Failed => Id::UpdateCheckFailed,
        };
        text::t(language, id).to_owned()
    }
}

pub fn query_update() -> UpdateCheck {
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
