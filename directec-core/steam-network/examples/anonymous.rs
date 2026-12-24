// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_content::{Pace, Progress};
use directec_steam_network::{Choice, Client, Depots, Error};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

fn main() -> Result<(), Error> {
    let mut arguments = std::env::args().skip(1);
    let app = arguments.next().and_then(|app| app.parse().ok());
    let (Some(app), Some(folder)) = (app, arguments.next()) else {
        eprintln!("usage: anonymous <app> <folder>");
        std::process::exit(2);
    };
    let start = Instant::now();
    let mut client = Client::connect()?;
    client.sign_in_as_nobody()?;
    println!("connected in {:.1} s", start.elapsed().as_secs_f32());
    let game = client.game(app)?.expect("known to Steam");
    println!("{game:#?}");
    let choice = Choice {
        language: "french".into(),
    };
    let depots = Depots::prepare(&mut client, &game, &choice, 16)?;
    drop(client);
    println!("{} bytes to have", depots.size());
    let progress = Progress::default();
    let pace = Pace {
        connections: 16,
        limit: None,
    };
    std::thread::scope(|scope| {
        let work = scope.spawn(|| depots.install(Path::new(&folder), pace, false, &progress));
        while !work.is_finished() {
            std::thread::sleep(Duration::from_millis(500));
            let (done, total) = (&progress.done, &progress.total);
            let (done, total) = (done.load(Ordering::Relaxed), total.load(Ordering::Relaxed));
            println!("{:.1} s: {done} of {total}", start.elapsed().as_secs_f32());
        }
        println!("{}", work.join().expect("no panic")?.display());
        Ok(())
    })
}
