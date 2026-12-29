use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SHIPPING: &str = "Dungeons/Binaries/WinGDK/Dungeons-WinGDK-Shipping.exe";

fn shipping_path(folder: &Path, executable: &str) -> Option<PathBuf> {
    let relative = executable.replace('\\', "/");
    let name = relative.rsplit('/').next()?;
    if !name.eq_ignore_ascii_case("Dungeons.exe")
        && !name.eq_ignore_ascii_case("Dungeons-WinGDK-Shipping.exe")
    {
        return None;
    }
    let file = folder.join(relative.trim_start_matches('/'));
    let root = if name.eq_ignore_ascii_case("Dungeons.exe") {
        file.parent()?
    } else {
        file.ancestors().nth(4)?
    };
    let shipping = root.join(SHIPPING);
    if !file.is_file()
        || !shipping.is_file()
        || (file != root.join("Dungeons.exe") && file != shipping)
    {
        return None;
    }
    let config = root.join("MicrosoftGame.config");
    if config.metadata().ok()?.len() > 262144
        || !std::fs::read_to_string(config)
            .ok()?
            .contains("AppMinecraftDungeonsIIShipping")
    {
        return None;
    }
    Some(shipping)
}

#[cfg(unix)]
fn write_module(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::File::create_new(path)?.write_all(bytes)
}

#[cfg(unix)]
fn stage_xuser(bin: &Path) -> std::io::Result<()> {
    let files: [(&str, &[u8]); 2] = [
        (
            "directec-xodus-base.dll",
            include_bytes!("../modules/directec-xodus-base.dll"),
        ),
        (
            "xgameruntime.dll",
            include_bytes!("../modules/xgameruntime.dll"),
        ),
    ];
    for entry in std::fs::read_dir(bin)? {
        let name = entry?.file_name();
        if files
            .iter()
            .any(|(file, _)| name.eq_ignore_ascii_case(file))
        {
            return Ok(());
        }
    }
    for (name, bytes) in files {
        write_module(&bin.join(name), bytes)?;
    }
    Ok(())
}

#[cfg(unix)]
pub(crate) fn view(
    folder: &Path,
    executable: &str,
    prefix: &Path,
) -> std::io::Result<Option<tempfile::TempDir>> {
    let Some(shipping) = shipping_path(folder, executable) else {
        return Ok(None);
    };
    let bin = shipping.parent().unwrap();
    if !folder.is_absolute() || !bin.starts_with(folder) {
        return Ok(None);
    }
    let hidden = |name: &std::ffi::OsStr| {
        name.eq_ignore_ascii_case("winmm.dll") || name.eq_ignore_ascii_case("onlinefix64.dll")
    };
    let use_curl = directec_components::sha256_file(&bin.join("XCurl.dll")).is_ok_and(|hash| {
        hash.eq_ignore_ascii_case(
            "29ae237aba416485e5d432f4d230e76e788b389cee56e8a4f1e50d057f1e622c",
        )
    });
    let view = tempfile::Builder::new()
        .prefix("dungeons-ii-")
        .tempdir_in(prefix)?;
    let mut source = folder.to_owned();
    let mut dest = view.path().to_owned();
    loop {
        let next = bin
            .strip_prefix(&source)
            .ok()
            .and_then(|path| path.iter().next());
        for entry in std::fs::read_dir(&source)? {
            let item = entry?;
            let name = item.file_name();
            if hidden(&name) || Some(name.as_os_str()) == next {
                continue;
            }
            let target = dest.join(&name);
            if use_curl && source == bin && name == "XCurl.dll" {
                write_module(&target, include_bytes!("../modules/libcurl-x64.dll"))?;
                continue;
            }
            if item.path() == shipping || name.eq_ignore_ascii_case("Dungeons.exe") {
                std::fs::copy(item.path(), target)?;
            } else {
                std::os::unix::fs::symlink(item.path(), target)?;
            }
        }
        let Some(child) = next else { break };
        source.push(child);
        dest.push(child);
        std::fs::create_dir(&dest)?;
    }
    stage_xuser(&dest)?;
    if let Some(project) = dest
        .ancestors()
        .nth(2)
        .filter(|path| path.starts_with(view.path()))
    {
        let saved = project.join("Saved");
        if !saved.try_exists()? {
            let private = prefix.join("dungeons-ii-saved");
            std::fs::create_dir_all(&private)?;
            std::os::unix::fs::symlink(private, saved)?;
        }
    }
    Ok(Some(view))
}

pub(crate) fn apply(
    folder: &Path,
    executable: &str,
    prefix: &Path,
    env: &mut BTreeMap<String, String>,
) -> Option<String> {
    let shipping = shipping_path(folder, executable)?;
    for key in ["XODUS_DEVICE", "XODUS_X_USER", "XODUS_S_USER"] {
        env.remove(key);
    }
    let xuser = prefix
        .join("dosdevices/g:")
        .join(shipping.strip_prefix(folder).ok()?)
        .with_file_name("directec-xodus-base.dll");
    let staged = xuser.is_file() && !xuser.is_symlink();
    env.remove("DIRECTEC_DUNGEONS_GUEST");
    let guest = staged
        && shipping
            .ancestors()
            .nth(4)
            .and_then(|root| std::fs::read_to_string(root.join("MicrosoftGame.config")).ok())
            .is_some_and(|xml| xml.contains("<RequiresXboxLive>false</RequiresXboxLive>"));
    if guest {
        env.insert("DIRECTEC_DUNGEONS_GUEST".into(), "1".into());
    }
    let overrides = env.entry("WINEDLLOVERRIDES".into()).or_default();
    let mut rules = Vec::new();
    for rule in overrides.split(';') {
        let Some((names, order)) = rule.split_once('=') else {
            continue;
        };
        let names = names
            .split(',')
            .filter(|name| {
                let lower = name.trim().to_ascii_lowercase();
                let module = lower.trim_start_matches('*').trim_end_matches(".dll");
                !matches!(module, "winmm" | "onlinefix64") && !(staged && module == "xgameruntime")
            })
            .collect::<Vec<_>>();
        if !names.is_empty() {
            rules.push(format!("{}={order}", names.join(",")));
        }
    }
    rules.push("winmm=b;onlinefix64,*onlinefix64=d".into());
    if staged {
        rules.push("xgameruntime=n".into());
    }
    *overrides = rules.join(";");
    if let Some(debug) = env.get_mut("WINEDEBUG") {
        if debug != "-all" && !debug.contains("+loaddll") {
            debug.push_str(",+loaddll");
        }
    }
    let system = prefix.join("drive_c/windows/system32");
    let bin = shipping.parent()?;
    let present = |name: &str| system.join(name).is_file() || bin.join(name).is_file();
    let vc = [
        "vcruntime140.dll",
        "vcruntime140_1.dll",
        "msvcp140.dll",
        "msvcp140_2.dll",
    ]
    .iter()
    .all(|dll| present(dll));
    let gdk = present("xgameruntime.dll") || present("XGameRuntime.dll");
    Some(format!(
        "dungeons-ii wingdk winmm=b onlinefix64=d vc14_files={vc} xgameruntime_file={gdk} xodus_staged={staged} guest_enabled={guest}"
    ))
}

pub(crate) fn crash(prefix: &Path) -> Option<(std::time::SystemTime, String)> {
    let users = prefix.join("drive_c/users");
    let homes = std::fs::read_dir(users)
        .into_iter()
        .flatten()
        .flatten()
        .take(32)
        .map(|user| user.path())
        .chain([prefix.join("home")]);
    let mut latest = None;
    let mut roots = vec![
        prefix.join("dungeons-ii-saved/Crashes"),
        prefix.join("dosdevices/g:/Dungeons/Saved/Crashes"),
    ];
    for home in homes {
        let local = home.join("AppData/Local");
        let titles = std::fs::read_dir(local)
            .into_iter()
            .flatten()
            .flatten()
            .take(256);
        for title in titles {
            let name = title.file_name().to_string_lossy().to_ascii_lowercase();
            if name.contains("dungeons") || name.contains("spicewood") {
                roots.push(title.path().join("Saved/Crashes"));
            }
        }
    }
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten().take(256) {
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let xml = entry.path().join("CrashContext.runtime-xml");
            let Ok(meta) = xml.symlink_metadata() else {
                continue;
            };
            if !meta.is_file() || meta.len() > 4194304 {
                continue;
            }
            let Ok(time) = meta.modified() else { continue };
            if latest.as_ref().is_some_and(|(last, _)| *last >= time) {
                continue;
            }
            let Ok(raw) = std::fs::read(xml) else {
                continue;
            };
            let data = if raw.starts_with(&[255, 254]) || raw.starts_with(&[60, 0]) {
                let wide = raw
                    .chunks_exact(2)
                    .map(|p| u16::from_le_bytes([p[0], p[1]]))
                    .collect::<Vec<_>>();
                String::from_utf16_lossy(&wide)
            } else {
                String::from_utf8_lossy(&raw).into_owned()
            };
            let Some((_, tail)) = data.split_once("<ErrorMessage>") else {
                continue;
            };
            let Some((error, _)) = tail.split_once("</ErrorMessage>") else {
                continue;
            };
            let detail = error
                .chars()
                .take(600)
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if !detail.is_empty() {
                latest = Some((time, detail));
            }
        }
    }
    latest
}
