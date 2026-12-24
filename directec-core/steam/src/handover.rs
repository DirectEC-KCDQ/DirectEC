// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::downloads::replace;
use crate::secret::protected;
use crate::vdf;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

const SECRETS: &str = "local.vdf";
const SIGN_INS: [&str; 5] = [
    "MachineUserConfigStore",
    "Software",
    "Valve",
    "Steam",
    "ConnectCache",
];
pub(crate) const ACCOUNTS: &str = "config/loginusers.vdf";
const NUMBERS: &str = "config/config.vdf";
const KNOWN: [&str; 5] = [
    "InstallConfigStore",
    "Software",
    "Valve",
    "Steam",
    "Accounts",
];

pub struct Account<'a> {
    pub name: &'a str,
    pub id: u64,
    pub token: &'a str,
}

pub fn hand_over(
    root: &Path,
    local: &Path,
    account: &Account,
    salt: &[u8; 16],
    now: u64,
) -> io::Result<bool> {
    let path = local.join(SECRETS);
    let name = name_of(account.name);
    let text = with_tables(&path, &SIGN_INS)?;
    let known = vdf::Table::parse(&text);
    let is_missing = known.at(&SIGN_INS).and_then(|t| t.text(&name)).is_none();
    if is_missing {
        let secret = protected(account.token.as_bytes(), account.name.as_bytes(), salt);
        let digits: String = secret.iter().map(|byte| format!("{byte:02x}")).collect();
        let mut place = SIGN_INS.to_vec();
        place.push(&name);
        fs::create_dir_all(local)?;
        replace(&path, &changed(&text, &place, Some(&digits))?)?;
    }
    number(&root.join(NUMBERS), account)?;
    remember(&root.join(ACCOUNTS), account, now)?;
    Ok(is_missing)
}

fn number(path: &Path, account: &Account) -> io::Result<()> {
    let id = account.id.to_string();
    let mut place = KNOWN.to_vec();
    place.push(account.name);
    let text = with_tables(path, &place)?;
    let known = vdf::Table::parse(&text);
    if known.at(&place).and_then(|t| t.text("SteamID")) == Some(&id) {
        return Ok(());
    }
    place.push("SteamID");
    save(path, &changed(&text, &place, Some(&id))?)
}

fn save(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    replace(path, text)
}

pub fn forget(local: &Path, account: &str) -> io::Result<()> {
    let path = local.join(SECRETS);
    let text = read(&path)?;
    let name = name_of(account);
    let known = vdf::Table::parse(&text);
    if known.at(&SIGN_INS).and_then(|t| t.text(&name)).is_none() {
        return Ok(());
    }
    let mut place = SIGN_INS.to_vec();
    place.push(&name);
    replace(&path, &changed(&text, &place, None)?)
}

fn name_of(account: &str) -> String {
    format!("{:x}1", crc32fast::hash(account.as_bytes()))
}

fn remember(path: &Path, account: &Account, now: u64) -> io::Result<()> {
    let id = account.id.to_string();
    let before = read(path)?;
    let mut text = with_tables(path, &["users", &id])?;
    let known = vdf::Table::parse(&text);
    let users = known.at(&["users"]).cloned().unwrap_or_default();
    for (other, user) in users.tables() {
        if other != id && user.text("MostRecent") == Some("1") {
            text = changed(&text, &["users", other, "MostRecent"], Some("0"))?;
        }
    }
    let user = users.at(&[&id]).cloned().unwrap_or_default();
    let now = now.to_string();
    let wanted = [
        ("AccountName", account.name),
        ("RememberPassword", "1"),
        ("AllowAutoLogin", "1"),
        ("MostRecent", "1"),
    ];
    for (name, value) in wanted {
        if user.text(name) != Some(value) {
            text = changed(&text, &["users", &id, name], Some(value))?;
        }
    }
    for (name, value) in [("PersonaName", account.name), ("Timestamp", &now)] {
        if user.text(name).is_none() {
            text = changed(&text, &["users", &id, name], Some(value))?;
        }
    }
    if text == before {
        return Ok(());
    }
    save(path, &text)
}

pub(crate) fn read(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        text => text,
    }
}

fn damaged() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "damaged settings")
}

pub(crate) fn with_tables(path: &Path, tables: &[&str]) -> io::Result<String> {
    vdf::with_table(&read(path)?, tables).ok_or_else(damaged)
}

pub(crate) fn changed(text: &str, path: &[&str], value: Option<&str>) -> io::Result<String> {
    vdf::with_text(text, path, value).ok_or_else(damaged)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: u64 = 76_561_197_960_265_729;

    fn account(name: &str) -> Account<'_> {
        Account {
            name,
            id: ID + name.len() as u64,
            token: "a.token.signed",
        }
    }

    #[test]
    fn the_client_finds_the_account_and_its_own_sign_ins_stay() {
        let folder = tempfile::tempdir().unwrap();
        let (root, local) = (folder.path().join("Steam"), folder.path().join("Local"));
        let secrets = || fs::read_to_string(local.join(SECRETS)).unwrap();
        assert!(hand_over(&root, &local, &account("me"), &[1; 16], 5).unwrap());
        let first = secrets();
        assert!(!first.contains("a.token"));
        assert!(!hand_over(&root, &local, &account("me"), &[2; 16], 6).unwrap());
        assert_eq!(secrets(), first);

        assert!(hand_over(&root, &local, &account("other"), &[3; 16], 7).unwrap());
        let users = fs::read_to_string(root.join(ACCOUNTS)).unwrap();
        let users = vdf::Table::parse(&users);
        let user = |name: &str| {
            let id = account(name).id.to_string();
            users.at(&["users", &id]).unwrap().clone()
        };
        assert_eq!(user("me").text("AccountName"), Some("me"));
        assert_eq!(user("me").text("Timestamp"), Some("5"));
        assert_eq!(user("me").text("MostRecent"), Some("0"));
        assert_eq!(user("other").text("MostRecent"), Some("1"));
        assert_eq!(user("other").text("AllowAutoLogin"), Some("1"));

        forget(&local, "me").unwrap();
        forget(&local, "nobody").unwrap();
        let left = vdf::Table::parse(&secrets());
        let left = left.at(&SIGN_INS).unwrap();
        assert!(left.text(&name_of("me")).is_none());
        assert!(left.text(&name_of("other")).is_some());
    }

    #[test]
    fn the_client_knows_the_number_of_the_account() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(NUMBERS);
        let number_of = |name: &str| {
            let known = vdf::Table::parse(&fs::read_to_string(&path).unwrap());
            let accounts = known.at(&KNOWN).unwrap();
            accounts
                .at(&[name])
                .unwrap()
                .text("SteamID")
                .map(str::to_owned)
        };
        let give = |name: &str| {
            hand_over(folder.path(), folder.path(), &account(name), &[0; 16], 5).unwrap();
        };
        give("me");
        assert_eq!(number_of("me"), Some(account("me").id.to_string()));

        let text = fs::read_to_string(&path).unwrap();
        let text = with_text_in(&text, "CellIDServerOverride", "14");
        fs::write(&path, &text).unwrap();
        give("me");
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        give("other");
        assert_eq!(number_of("me"), Some(account("me").id.to_string()));
        assert_eq!(number_of("other"), Some(account("other").id.to_string()));
        assert!(fs::read_to_string(&path)
            .unwrap()
            .contains("CellIDServerOverride"));
    }

    fn with_text_in(text: &str, name: &str, value: &str) -> String {
        let place = [&KNOWN[..4], &[name]].concat();
        vdf::with_text(text, &place, Some(value)).unwrap()
    }

    #[test]
    fn a_file_that_was_not_understood_is_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(SECRETS);
        fs::write(&path, "\"MachineUserConfigStore\" { \"Software\"").unwrap();
        assert!(hand_over(folder.path(), folder.path(), &account("me"), &[0; 16], 5).is_err());
        assert!(fs::read_to_string(&path).unwrap().ends_with("Software\""));
    }
}
