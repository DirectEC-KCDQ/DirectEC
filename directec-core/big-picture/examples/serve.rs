// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_big_picture::{
    bridge, Battery, Game, GameState, Header, Host, Letter, Link, LogoPlace, Look, Machine,
    Network, Pad, Played, Player, Storage,
};
use directec_steam_network::{Interface, Place, Progress, Web};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tungstenite::Message;

const PAGES: &str = "127.0.0.1:8137";
const CHANNEL: &str = "127.0.0.1:8138";

const CHANNEL_SCRIPT: &str = r#"
(() => {
  if (window !== window.top) return;
  const socket = new WebSocket("ws://127.0.0.1:8138/");
  const early = [];
  window.directec = { postMessage: (text) => (socket.readyState === 1 ? socket.send(text) : early.push(text)) };
  socket.onopen = () => early.splice(0).forEach((text) => socket.send(text));
  socket.onmessage = (event) => window.directec.onmessage?.(event);
})();
"#;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let folder = PathBuf::from(arguments.next().expect("the folder of the pages"));
    let interface = Interface::new(&folder);
    if !interface.is_there() {
        let web = Web::new(2);
        interface
            .download(&web, &Progress::default())
            .expect("the pages of Valve");
    }
    let memory = PathBuf::from(arguments.next().expect("the file of the settings"));
    let network = arguments.next().unwrap_or_default();
    let host = Arc::new(Host::new(machine(), memory));
    host.set_storage(Storage {
        all: 512_000_000_000,
        free: 301_000_000_000,
    });
    host.set_battery(Battery {
        level: Some(64),
        ..Default::default()
    });
    host.set_network(Network {
        link: Link::Wifi,
        is_online: true,
        strength: 3,
        name: "Wi-Fi".into(),
        has_wifi: true,
        ..Default::default()
    });
    host.set_pads(vec![Pad {
        vendor: 0x045E,
        product: 0x028E,
        name: "Xbox 360 Controller".into(),
        battery: Some(80),
        trembles: true,
        ..Default::default()
    }]);
    if network != "signed-out" {
        host.add_played(played());
        host.set_games(games(), 42_000_000);
        let friends = Letter {
            kind: 767,
            header: Header::default(),
            body: vec![1 << 3, 0],
        };
        host.steam_says(friends, None);
        let player = Player {
            account: "otter".into(),
            steam_id: 76_561_197_960_265_729,
            country: "FR".into(),
            is_online: network.is_empty(),
            is_offline: false,
        };
        host.set_player(Some(player.clone()));
        let own = Arc::clone(&host);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(4));
            match &*network {
                "slow" => own.set_player(Some(Player {
                    is_online: true,
                    ..player
                })),
                "offline" => own.lose_steam(),
                _ => {}
            }
        });
    }
    let shown = Arc::clone(&host);
    let pages = TcpListener::bind(PAGES).expect("the port of the pages");
    std::thread::spawn(move || {
        for stream in pages.incoming().flatten() {
            let (interface, host) = (interface.clone(), Arc::clone(&shown));
            std::thread::spawn(move || serve(&stream, &interface, &host));
        }
    });
    println!("{PAGES}");
    let channel = TcpListener::bind(CHANNEL).expect("the port of the channel");
    for stream in channel.incoming().flatten() {
        talk(stream, &host);
    }
}

fn machine() -> Machine {
    Machine {
        language: "french".into(),
        version: "2.7.2".into(),
        name: "Otter".into(),
        system: "Android 16".into(),
        processor: "Otter SoC".into(),
        cores: 8,
        megahertz: 4600,
        memory: 24_000,
        graphics: "Otter GPU".into(),
        graphics_driver: "Turnip".into(),
        graphics_memory: 8192,
        vulkan: "1.4".into(),
        width: 1280,
        height: 720,
        refresh_rate: 60,
        time_zone: "Europe/Paris".into(),
    }
}

fn games() -> Vec<Game> {
    let known = [
        (620, "Portal 2", GameState::Ready),
        (400, "Portal", GameState::Ready),
        (70, "Half-Life", GameState::Absent),
        (220, "Half-Life 2", GameState::Downloading),
        (550, "Left 4 Dead 2", GameState::Absent),
        (730, "Counter-Strike 2", GameState::Waiting),
        (570, "Dota 2", GameState::Absent),
        (440, "Team Fortress 2", GameState::Ready),
    ];
    let game = |(id, name, state): (u32, &str, GameState)| Game {
        id,
        name: name.into(),
        state,
        bought: 1_700_000_000 + id,
        bytes: 12_000_000_000,
        progress: if state == GameState::Downloading {
            37
        } else {
            0
        },
        cover: Some("library_600x900.jpg".into()),
        banner: Some("header.jpg".into()),
        look: Some(Look {
            released: 1_300_000_000,
            categories: vec![2, 28],
            hero: Some("library_hero.jpg".into()),
            logo: Some("logo.png".into()),
            logo_place: Some(LogoPlace {
                corner: "BottomLeft".into(),
                width: 50.0,
                height: 50.0,
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    known.map(game).into()
}

fn played() -> BTreeMap<u32, Played> {
    let played = |minutes, last| Played {
        minutes,
        minutes_lately: minutes / 4,
        last,
    };
    BTreeMap::from([
        (620, played(812, 1_798_100_000)),
        (440, played(95, 1_797_000_000)),
    ])
}

fn talk(stream: TcpStream, host: &Host) {
    let Ok(mut socket) = tungstenite::accept(stream) else {
        return;
    };
    let soon = Duration::from_millis(5);
    let _ = socket.get_ref().set_read_timeout(Some(soon));
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => {
                for outgoing in host.receive(&text) {
                    let question = outgoing.letter;
                    println!("to Steam: {} {:?}", question.kind, question.header.method);
                    if outgoing.ticket.is_some() {
                        host.steam_says(answer(&question), outgoing.ticket);
                    }
                }
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(error))
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return,
        }
        let out = host.next(Duration::ZERO);
        for name in host.unknown() {
            println!("unknown: {name}");
        }
        for wish in &out.wishes {
            println!("wish: {wish:?}");
        }
        if !out.page.is_empty() {
            let text = serde_json::to_string(&out.page).expect("values are text");
            if socket.send(Message::text(text)).is_err() {
                return;
            }
        }
    }
}

fn answer(question: &Letter) -> Letter {
    const CLOCK: u32 = 9802;
    const CALL_ANSWER: u32 = 147;
    let clock = |now: Duration| {
        let mut body = vec![2 << 3];
        let mut milliseconds = now.as_millis() as u64;
        while milliseconds >= 0x80 {
            body.push(milliseconds as u8 | 0x80);
            milliseconds >>= 7;
        }
        body.push(milliseconds as u8);
        body
    };
    let (kind, body) = match question.kind {
        CLOCK => {
            let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
            (CLOCK + 1, [question.body.clone(), clock(now)].concat())
        }
        _ => match question.header.method.as_deref() {
            Some("CloudConfigStore.Download#1") => {
                let mut left = &question.body[..];
                let mut lists = Vec::new();
                while let [0x0A, length, 0x08, list, ..] = *left {
                    lists.extend([0x0A, 6, 0x08, list, 0x10, 1, 0x20, 0]);
                    left = left.get(2 + usize::from(length)..).unwrap_or_default();
                }
                (CALL_ANSWER, lists)
            }
            Some("FriendsList.GetFriendsList#1") => (CALL_ANSWER, vec![0x0A, 2, 0x08, 0]),
            _ => (CALL_ANSWER, Vec::new()),
        },
    };
    Letter {
        kind,
        header: Header {
            result: Some(1),
            answered_job: question.header.job,
            ..Default::default()
        },
        body,
    }
}

fn read(place: &Place) -> Option<Vec<u8>> {
    let mut file = File::open(&place.file).ok()?;
    let mut content = Vec::new();
    match &place.entry {
        Some(entry) => {
            let mut archive = zip::ZipArchive::new(file).ok()?;
            archive
                .by_name(entry)
                .ok()?
                .read_to_end(&mut content)
                .ok()?;
        }
        None => drop(file.read_to_end(&mut content).ok()?),
    }
    Some(content)
}

fn serve(stream: &TcpStream, interface: &Interface, host: &Host) -> Option<()> {
    let mut lines = BufReader::new(stream).lines();
    let request = lines.next()?.ok()?;
    while !lines.next()?.ok()?.is_empty() {}
    let address = request.split(' ').nth(1)?;
    let path = address.split('?').next()?;
    if let Some(buttons) = path.strip_prefix("/hold/") {
        host.hold(0, buttons.parse().ok()?, [0; 6]);
        return None;
    }
    if let Some(buttons) = path.strip_prefix("/press/") {
        host.hold(0, buttons.parse().ok()?, [0; 6]);
        std::thread::sleep(Duration::from_millis(100));
        host.hold(0, 0, [0; 6]);
    }
    let (kind, content) = match path {
        "/address" => {
            let address = directec_big_picture::address(&format!("http://{PAGES}"), "french", "FR");
            ("text/plain", address.into())
        }
        "/directec.js" => (
            "text/javascript",
            (CHANNEL_SCRIPT.to_owned() + &bridge("Retour Direct'EC")).into(),
        ),
        path => match host.file(path) {
            Some(text) => ("application/json", text.into_bytes()),
            None => {
                let place = interface.place(address)?;
                (place.kind, read(&place).unwrap_or_default())
            }
        },
    };
    let status = if content.is_empty() {
        "404 Not Found"
    } else {
        "200 OK"
    };
    let mut stream = stream;
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        content.len()
    );
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(&content).ok()
}
