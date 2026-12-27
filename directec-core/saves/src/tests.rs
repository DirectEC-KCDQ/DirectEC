// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
use super::*;
use std::io::Cursor;

const PROFILE: &str = "user/Documents/My Games/DMC4/save.dat";

struct Fixture {
    _directory: tempfile::TempDir,
    place: Place,
    vault: Vault,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let place = Place {
            prefix: directory.path().join("prefix"),
            game: Some(directory.path().join("game")),
        };
        for folder in ["prefix/drive_c", "game"] {
            fs::create_dir_all(directory.path().join(folder)).unwrap();
        }
        let vault = Vault::new(directory.path().join("saves"));
        Self {
            _directory: directory,
            place,
            vault,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.place.path_of(name).unwrap()
    }

    fn write(&self, name: &str, text: &str) {
        write(&self.path(name), text);
    }

    fn read(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.path(name)).ok()
    }

    fn keep(&self) -> Option<Summary> {
        self.vault.keep(&self.place, Reason::Session).unwrap()
    }

    fn contents(&self) -> usize {
        fs::read_dir(self.vault.contents()).unwrap().count()
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn saves_are_found_and_the_rest_is_left() {
    let f = Fixture::new();
    let user = f.place.prefix.join("drive_c/users/steamuser");
    for name in [
        "Documents/My Games/DMC4/save.dat",
        "Saved Games/a.sav",
        "AppData/Local/Game/Saved/SaveGames/slot.sav",
        "AppData/Local/Game/Saved/Logs/game.txt",
        "AppData/Local/Temp/x.dat",
        "AppData/Local/Microsoft/Windows/y.dat",
        "AppData/Roaming/Game/ShaderCache/z.bin",
        "AppData/Roaming/Game/crash.dmp",
        "Desktop/note.txt",
    ] {
        write(&user.join(name), name);
    }
    let game = f.place.game.clone().unwrap();
    for name in [
        "Save/1.sav",
        "bin/SaveData/2.sav",
        "data/a/b/save/3.sav",
        "game.exe",
    ] {
        write(&game.join(name), name);
    }
    let names: Vec<_> = f
        .place
        .scan()
        .files
        .into_iter()
        .map(|file| file.name)
        .collect();
    assert_eq!(
        names,
        [
            "game/Save/1.sav",
            "game/bin/SaveData/2.sav",
            "user/Documents/My Games/DMC4/save.dat",
            "user/Local/Game/Saved/SaveGames/slot.sav",
            "user/Saved Games/a.sav",
        ]
    );
    for name in names {
        assert!(f.path(&name).is_file(), "{name}");
    }
}

#[test]
fn the_player_has_the_name_this_wine_gave() {
    let f = Fixture::new();
    let users = f.place.prefix.join("drive_c/users");
    write(&users.join("Public/Documents/a.sav"), "shared");
    write(&users.join("u0_a123/Saved Games/a.sav"), "mine");
    assert_eq!(f.read("user/Saved Games/a.sav").unwrap(), "mine");
    assert_eq!(f.keep().unwrap().files, 2);
    fs::create_dir(users.join("steamuser")).unwrap();
    assert_eq!(f.read("user/Saved Games/a.sav"), None);
}

#[test]
fn nothing_is_copied_twice() {
    let f = Fixture::new();
    assert_eq!(f.keep(), None);
    f.write(PROFILE, "one");
    let first = f.keep().unwrap();
    assert_eq!((first.files, first.bytes), (1, 3));
    assert_eq!(f.keep(), None);
    f.write(PROFILE, "one");
    let later = SystemTime::now() + Duration::from_secs(60);
    let file = File::options().write(true).open(f.path(PROFILE)).unwrap();
    file.set_modified(later).unwrap();
    assert_eq!(f.keep(), None);
    f.write("user/Saved Games/other.sav", "one");
    assert_eq!(f.keep().unwrap().files, 2);
    assert_eq!(f.contents(), 1);
}

#[test]
fn going_back_can_be_undone() {
    let f = Fixture::new();
    f.write(PROFILE, "mission 1");
    let first = f.keep().unwrap();
    f.write(PROFILE, "mission 9");
    f.write("game/save/new.sav", "new");
    f.vault.restore(&f.place, first.id).unwrap();
    assert_eq!(f.read(PROFILE).unwrap(), "mission 1");
    assert_eq!(f.read("game/save/new.sav"), None);
    let modified = fs::metadata(f.path(PROFILE)).unwrap().modified().unwrap();
    assert_eq!(milliseconds(modified), first.modified);

    let undo = &f.vault.list()[0];
    assert_eq!(undo.reason, Reason::BeforeRestore);
    f.vault.restore(&f.place, undo.id).unwrap();
    assert_eq!(f.read(PROFILE).unwrap(), "mission 9");
    assert_eq!(f.read("game/save/new.sav").unwrap(), "new");
    assert!(matches!(
        f.vault.restore(&f.place, 1),
        Err(Error::Unknown(1))
    ));
}

#[test]
fn a_damaged_copy_changes_nothing() {
    let f = Fixture::new();
    f.write(PROFILE, "good");
    let copy = f.keep().unwrap();
    f.write(PROFILE, "current");
    let content = fs::read_dir(f.vault.contents()).unwrap().next().unwrap();
    fs::write(content.unwrap().path(), "evil").unwrap();
    let result = f.vault.restore(&f.place, copy.id);
    assert!(matches!(result, Err(Error::Damaged(_))), "{result:?}");
    assert_eq!(f.read(PROFILE).unwrap(), "current");
}

#[test]
fn a_change_right_after_a_copy_is_seen() {
    let f = Fixture::new();
    let now = std::time::SystemTime::now();
    for state in ["state 1", "state 2"] {
        f.write(PROFILE, state);
        let file = File::options().write(true).open(f.path(PROFILE));
        file.unwrap().set_modified(now).unwrap();
        assert!(f.keep().is_some(), "{state}");
    }
}

#[test]
fn only_the_last_copies_are_kept() {
    let f = Fixture::new();
    f.write("user/Saved Games/settings.ini", "always the same");
    for i in 0..KEPT + 5 {
        f.write(PROFILE, &format!("state {i}"));
        f.keep().unwrap();
    }
    let copies = f.vault.list();
    assert_eq!(copies.len(), KEPT);
    assert!(copies.windows(2).all(|pair| pair[0].id > pair[1].id));
    assert_eq!(f.contents(), KEPT + 1);
    f.vault.restore(&f.place, copies[KEPT - 1].id).unwrap();
    assert_eq!(f.read(PROFILE).unwrap(), "state 5");

    let before = f.contents();
    write(&f.vault.root.join("7.json"), "{");
    f.write(PROFILE, "another");
    f.keep().unwrap();
    assert_eq!(f.contents(), before + 1);
}

#[test]
fn each_game_leaves_a_single_copy() {
    let f = Fixture::new();
    for i in 0..12 {
        f.write(PROFILE, &format!("state {i}"));
        f.keep().unwrap();
        assert_eq!((f.vault.list().len(), f.contents()), (1, 1));
    }
}

#[test]
fn going_back_never_loses_a_state_before_the_next_game() {
    let f = Fixture::new();
    f.write(PROFILE, "mission 1");
    let first = f.keep().unwrap();
    f.write(PROFILE, "mission 9");
    f.vault.restore(&f.place, first.id).unwrap();
    assert_eq!(f.read(PROFILE).unwrap(), "mission 1");
    for state in ["mission 9", "mission 1", "mission 9"] {
        let copies = f.vault.list();
        assert_eq!(copies.len(), 2, "{state}");
        f.vault.restore(&f.place, copies[0].id).unwrap();
        assert_eq!(f.read(PROFILE).unwrap(), state);
    }
    f.write(PROFILE, "played");
    f.keep().unwrap();
    assert_eq!((f.vault.list().len(), f.contents()), (1, 1));
}

#[test]
fn going_back_twice_to_the_same_copy_loses_nothing() {
    let f = Fixture::new();
    f.write(PROFILE, "mission 1");
    let first = f.keep().unwrap();
    f.write(PROFILE, "mission 9");
    f.vault.restore(&f.place, first.id).unwrap();
    f.vault.restore(&f.place, first.id).unwrap();
    let copies = f.vault.list();
    assert_eq!(copies.len(), 2);
    f.vault.restore(&f.place, copies[0].id).unwrap();
    assert_eq!(f.read(PROFILE).unwrap(), "mission 9");
    f.keep().unwrap();
    assert_eq!((f.vault.list().len(), f.contents()), (1, 1));
    assert_eq!(f.vault.list()[0].reason, Reason::Session);
    assert_eq!(f.keep(), None);
}

#[test]
fn the_times_of_another_phone_are_not_trusted() {
    let export = |vault: &Vault, id| {
        let mut archive = Cursor::new(Vec::new());
        vault.export(id, &mut archive).unwrap();
        archive
    };
    let then = SystemTime::now() - Duration::from_secs(3_600);
    let dated = |f: &Fixture, text: &str| {
        f.write(PROFILE, text);
        let file = File::options().write(true).open(f.path(PROFILE)).unwrap();
        file.set_modified(then).unwrap();
    };
    let old = Fixture::new();
    dated(&old, "theirs");
    let mut archive = export(&old.vault, old.keep().unwrap().id);
    let new = Fixture::new();
    dated(&new, "mine!!");
    let own = new.keep().unwrap();
    new.vault.import(&mut archive).unwrap();
    new.vault.import(&mut archive).unwrap();
    assert!(new.vault.list().iter().any(|copy| copy.id == own.id));
    new.write("user/Saved Games/other.sav", "played");
    let kept = new.keep().unwrap();
    new.write(PROFILE, "lost");
    new.vault.restore(&new.place, kept.id).unwrap();
    assert_eq!(new.read(PROFILE).unwrap(), "mine!!");
}

#[test]
fn a_state_that_was_imported_then_played_is_one_of_this_phone() {
    let archive = |text: &str| {
        let f = Fixture::new();
        f.write(PROFILE, text);
        let mut archive = Cursor::new(Vec::new());
        let id = f.keep().unwrap().id;
        f.vault.export(id, &mut archive).unwrap();
        archive
    };
    let f = Fixture::new();
    let imported = f.vault.import(&mut archive("mission 5")).unwrap();
    f.vault.restore(&f.place, imported.id).unwrap();
    f.keep();
    let own = f.vault.list();
    assert_eq!((own.len(), own[0].reason), (1, Reason::Session));
    f.vault.import(&mut archive("mission 7")).unwrap();
    assert!(f.vault.list().iter().any(|copy| copy.id == own[0].id));
}

#[test]
fn the_copies_of_the_former_versions_are_told_apart() {
    let f = Fixture::new();
    let then = SystemTime::now() - Duration::from_secs(3_600);
    let play = |text: &str| {
        f.write(PROFILE, text);
        let file = File::options().write(true).open(f.path(PROFILE)).unwrap();
        file.set_modified(then).unwrap();
    };
    play("state B");
    let older = f.keep().unwrap();
    let text = fs::read(f.vault.root.join(format!("{}.json", older.id))).unwrap();
    let content = fs::read_dir(f.vault.contents())
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let (name, kept) = (content.file_name(), fs::read(content.path()).unwrap());
    play("state A");
    f.keep().unwrap();
    fs::write(f.vault.root.join(format!("{}.json", older.id)), text).unwrap();
    fs::write(f.vault.contents().join(name), kept).unwrap();
    assert_eq!(f.vault.list().len(), 2);
    f.vault.restore(&f.place, older.id).unwrap();
    assert_eq!(f.read(PROFILE).unwrap(), "state B");
    let last = f.keep().unwrap();
    f.write(PROFILE, "lost");
    f.vault.restore(&f.place, last.id).unwrap();
    assert_eq!(f.read(PROFILE).unwrap(), "state B");
}

#[test]
fn what_is_imported_stands_beside_the_last_game() {
    let old = Fixture::new();
    old.write(PROFILE, "mission 9");
    let copy = old.keep().unwrap();
    let mut archive = Cursor::new(Vec::new());
    old.vault.export(copy.id, &mut archive).unwrap();

    let new = Fixture::new();
    new.write(PROFILE, "mission 1");
    let own = new.keep().unwrap();
    let imported = new.vault.import(&mut archive).unwrap();
    let ids: Vec<u64> = new.vault.list().iter().map(|copy| copy.id).collect();
    assert_eq!(ids, [imported.id, own.id]);
    new.vault.restore(&new.place, imported.id).unwrap();
    assert_eq!(new.read(PROFILE).unwrap(), "mission 9");
    let undo = new.vault.list()[0].id;
    new.vault.restore(&new.place, undo).unwrap();
    assert_eq!(new.read(PROFILE).unwrap(), "mission 1");
}

#[test]
fn saves_move_to_another_phone() {
    let old = Fixture::new();
    old.write(PROFILE, "mission 9");
    old.write("game/Save/été.sav", "slot");
    let copy = old.keep().unwrap();
    let mut archive = Cursor::new(Vec::new());
    old.vault.export(copy.id, &mut archive).unwrap();

    let new = Fixture::new();
    new.write(PROFILE, "mission 1");
    let imported = new.vault.import(&mut archive).unwrap();
    assert_eq!((imported.files, imported.modified), (2, copy.modified));
    assert_eq!(new.read(PROFILE).unwrap(), "mission 1");
    new.vault.restore(&new.place, imported.id).unwrap();
    assert_eq!(new.read(PROFILE).unwrap(), "mission 9");
    assert_eq!(new.read("game/Save/été.sav").unwrap(), "slot");
}

fn archive(files: &[(&str, &str)], change: impl Fn(&mut Copy)) -> Cursor<Vec<u8>> {
    let entry = |(name, text): &(&str, &str)| Entry {
        name: (*name).to_owned(),
        bytes: text.len() as u64,
        modified: 0,
        sha256: format!("{:x}", Sha256::digest(text)),
    };
    let mut copy = Copy {
        schema: SCHEMA,
        id: 1,
        reason: Reason::Session,
        files: files.iter().map(entry).collect(),
    };
    change(&mut copy);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file(LIST, options).unwrap();
    zip.write_all(&serde_json::to_vec(&copy).unwrap()).unwrap();
    for (name, text) in files {
        zip.start_file(*name, options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap()
}

#[test]
fn archives_of_others_are_not_trusted() {
    let f = Fixture::new();
    let import =
        |files: &[(&str, &str)], change: &dyn Fn(&mut Copy)| f.vault.import(archive(files, change));
    assert!(import(&[(PROFILE, "x")], &|_| ()).is_ok());
    for name in [
        "../x",
        "/etc/x",
        "user/Documents/../../x",
        "user/Documents/a\\..\\x",
        "user/Documents",
        "user/Desktop/x",
        "user/Roaming/Microsoft/Windows/Start Menu/Programs/Startup/x.exe",
        "programdata/Microsoft/x",
        "game/game.exe",
        "game/data/a/save/x",
        "drive_c/windows/x",
        "user/Documents/a:b",
        "",
    ] {
        let result = import(&[(name, "x")], &|_| ());
        assert!(
            matches!(result, Err(Error::BadArchive(_))),
            "{name}: {result:?}"
        );
    }
    let twice = import(
        &[
            (PROFILE, "x"),
            (
                &PROFILE
                    .to_uppercase()
                    .replace("USER/DOCUMENTS", "user/Documents"),
                "y",
            ),
        ],
        &|_| (),
    );
    assert!(matches!(twice, Err(Error::BadArchive(_))));
    let one = [(PROFILE, "x")];
    let lies: [&dyn Fn(&mut Copy); 5] = [
        &|copy| copy.schema = 2,
        &|copy| copy.files.clear(),
        &|copy| copy.files[0].bytes = u64::MAX,
        &|copy| copy.files[0].sha256 = "../../x".into(),
        &|copy| copy.files[0].bytes = 2,
    ];
    for (i, lie) in lies.iter().enumerate() {
        assert!(import(&one, lie).is_err(), "{i}");
    }
    assert!(f.vault.import(Cursor::new(b"hello".to_vec())).is_err());
    assert_eq!(f.vault.list().len(), 1);
}

#[cfg(unix)]
#[test]
fn links_are_followed_only_inside_of_the_game() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new();
    let user = f.place.prefix.join("drive_c/users/steamuser");
    let photos = f.place.prefix.with_file_name("photos");
    write(&photos.join("me.jpg"), "photo");
    write(&f.place.prefix.join("home/Documents/a.sav"), "save");
    fs::create_dir_all(user.join("AppData")).unwrap();
    symlink("../../../home/Documents", user.join("Documents")).unwrap();
    symlink(&photos, user.join("Saved Games")).unwrap();
    symlink(&photos, f.place.prefix.join("home/Documents/photos")).unwrap();
    let copy = f.keep().unwrap();
    assert_eq!(copy.files, 1);
    f.write("user/Documents/a.sav", "later");
    f.vault.restore(&f.place, copy.id).unwrap();
    assert_eq!(f.read("user/Documents/a.sav").unwrap(), "save");
    for name in ["user/Saved Games/x", "user/Documents/photos/x"] {
        let imported = f.vault.import(archive(&[(name, "x")], |_| ())).unwrap();
        assert!(f.vault.restore(&f.place, imported.id).is_err(), "{name}");
    }
    assert_eq!(fs::read_dir(&photos).unwrap().count(), 1);
}
