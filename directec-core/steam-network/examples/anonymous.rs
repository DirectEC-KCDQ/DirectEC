// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_content::{Pace, Progress};
use directec_steam_network::{Choice, Client, Depots, Error, Installation};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

fn main() -> Result<(), Error> {
    let mut arguments = std::env::args().skip(1);
    let app = arguments.next().and_then(|app| app.parse().ok());
    let (Some(app), Some(folder)) = (app, arguments.next()) else {
        eprintln!("usage: anonymous <app> <folder> [connections]");
        std::process::exit(2);
    };
    let connections = arguments.next().and_then(|count| count.parse().ok());
    let connections = connections.unwrap_or(16);
    let start = Instant::now();
    let mut client = Client::connect()?;
    client.sign_in_as_nobody()?;
    println!("connected in {:.1} s", start.elapsed().as_secs_f32());
    let game = client.game(app)?.expect("known to Steam");
    println!("{game:#?}");
    let choice = Choice {
        language: "french".into(),
    };
    let depots = Depots::prepare(&mut client, &game, &choice, connections)?;
    drop(client);
    println!("{} bytes to have", depots.size());
    let progress = Progress::default();
    let pace = Pace {
        connections,
        limit: None,
    };
    let place = Installation::new(Path::new(&folder), app, &game.folder)?;
    std::thread::scope(|scope| {
        let work = scope.spawn(|| depots.install(&place, pace, false, &progress));
        let mut before = 0;
        while !work.is_finished() {
            std::thread::sleep(Duration::from_secs(1));
            let read = |bytes: &AtomicU64| bytes.load(Ordering::Relaxed);
            let received = read(&progress.received);
            println!(
                "{:.1} s: {} MB/s, {} of {}, {} written",
                start.elapsed().as_secs_f32(),
                (received - before) / 1_000_000,
                read(&progress.done),
                read(&progress.total),
                read(&progress.written),
            );
            before = received;
        }
        println!("{}", work.join().expect("no panic")?.display());
        Ok(())
    })
}
