// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::downloads::replace;
use crate::handover::{changed, read, with_tables, ACCOUNTS};
use crate::vdf::Table;
use std::fs;
use std::io;
use std::path::Path;

const INDIVIDUAL: u64 = 76_561_197_960_265_728;
const STORES: [(&str, &str); 2] = [
    ("7/remote/sharedconfig.vdf", "UserRoamingConfigStore"),
    ("config/localconfig.vdf", "UserLocalConfigStore"),
];
const CLOUD: &str = "cloudenabled";

pub fn set_offline(root: &Path, is_offline: bool) -> io::Result<()> {
    let path = root.join(ACCOUNTS);
    let before = read(&path)?;
    let mut text = before.clone();
    let Some(id) = last_account(&before) else {
        return Ok(());
    };
    let is_already = Table::parse(&before)
        .at(&["users", &id])
        .and_then(|user| user.text("WantsOfflineMode"))
        == Some("1");
    if is_offline == is_already {
        return Ok(());
    }
    let value = if is_offline { "1" } else { "0" };
    for name in ["WantsOfflineMode", "SkipOfflineModeWarning"] {
        text = changed(&text, &["users", &id, name], Some(value))?;
    }
    replace(&path, &text)
}

pub fn set_cloud(root: &Path, app: u32, is_on: bool) -> io::Result<()> {
    let accounts = read(&root.join(ACCOUNTS))?;
    let number = last_account(&accounts)
        .and_then(|id| id.parse::<u64>().ok()?.checked_sub(INDIVIDUAL))
        .filter(|number| *number > 0);
    let Some(number) = number else { return Ok(()) };
    let app = app.to_string();
    for (file, store) in STORES {
        let path = root.join("userdata").join(number.to_string()).join(file);
        let table = [store, "Software", "Valve", "Steam", "apps", &app];
        let text = read(&path)?;
        let known = Table::parse(&text);
        let is_off = known.at(&table).and_then(|game| game.text(CLOUD)) == Some("0");
        if is_on != is_off {
            continue;
        }
        let place = [&table[..], &[CLOUD]].concat();
        let text = with_tables(&path, &table)?;
        let text = changed(&text, &place, (!is_on).then_some("0"))?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        replace(&path, &text)?;
    }
    Ok(())
}

fn last_account(accounts: &str) -> Option<String> {
    let accounts = Table::parse(accounts);
    let users = accounts.at(&["users"])?;
    let last = users
        .tables()
        .find(|(_, user)| user.text("MostRecent") == Some("1"));
    last.or_else(|| users.tables().next())
        .map(|(id, _)| id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const USERS: &str = "\"users\"\n{\n\t\"76561197960265735\"\n\t{\n\t\t\"AccountName\"\t\t\"other\"\n\t\t\"WantsOfflineMode\"\t\t\"1\"\n\t\t\"MostRecent\"\t\t\"0\"\n\t}\n\t\"76561197960265738\"\n\t{\n\t\t\"AccountName\"\t\t\"me\"\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}\n";

    fn client() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("config")).unwrap();
        fs::write(root.path().join(ACCOUNTS), USERS).unwrap();
        root
    }

    #[test]
    fn the_account_in_use_goes_offline_and_comes_back() {
        let root = client();
        let user = |id: &str, name: &str| {
            let text = fs::read_to_string(root.path().join(ACCOUNTS)).unwrap();
            let table = Table::parse(&text);
            let user = table.at(&["users", id]).unwrap();
            user.text(name).map(str::to_owned)
        };
        set_offline(root.path(), false).unwrap();
        let text = fs::read_to_string(root.path().join(ACCOUNTS)).unwrap();
        assert_eq!(text, USERS);
        for (is_offline, value) in [(true, "1"), (false, "0")] {
            set_offline(root.path(), is_offline).unwrap();
            for name in ["WantsOfflineMode", "SkipOfflineModeWarning"] {
                assert_eq!(user("76561197960265738", name).as_deref(), Some(value));
            }
            assert_eq!(
                user("76561197960265735", "WantsOfflineMode").as_deref(),
                Some("1")
            );
        }
    }

    #[test]
    fn the_cloud_is_cut_for_one_game_only() {
        let root = client();
        let folder = root.path().join("userdata/10");
        let shared = folder.join("7/remote/sharedconfig.vdf");
        fs::create_dir_all(shared.parent().unwrap()).unwrap();
        let before = "\"UserRoamingConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"20\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"cloudenabled\"\t\t\"0\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
        fs::write(&shared, before).unwrap();
        set_cloud(root.path(), 10, true).unwrap();
        assert_eq!(fs::read_to_string(&shared).unwrap(), before);
        assert!(!folder.join("config").exists());

        let is_off = |file: &str, app: &str| {
            let store = STORES.iter().find(|(name, _)| *name == file).unwrap().1;
            let table = Table::parse(&fs::read_to_string(folder.join(file)).unwrap());
            let path = [store, "Software", "Valve", "Steam", "apps", app];
            table.at(&path).and_then(|game| game.text(CLOUD)) == Some("0")
        };
        set_cloud(root.path(), 10, false).unwrap();
        assert!(STORES.iter().all(|(file, _)| is_off(file, "10")));
        assert!(is_off(STORES[0].0, "20"));
        set_cloud(root.path(), 10, true).unwrap();
        assert!(!STORES.iter().any(|(file, _)| is_off(file, "10")));
        assert!(is_off(STORES[0].0, "20"));
    }

    #[test]
    fn nothing_is_written_before_the_first_sign_in() {
        let root = tempfile::tempdir().unwrap();
        set_offline(root.path(), true).unwrap();
        set_cloud(root.path(), 10, false).unwrap();
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }
}
