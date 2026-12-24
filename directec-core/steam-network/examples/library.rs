// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_steam_network::{Client, Error, Library, SignIn, Step};
use std::time::{Duration, Instant};

fn main() -> Result<(), Error> {
    let seconds = std::env::args().nth(1).and_then(|text| text.parse().ok());
    let end = Instant::now() + Duration::from_secs(seconds.unwrap_or(120));
    let mut sign_in = SignIn::by_application(Client::connect()?, "DirectEC")?;
    println!("open {}", sign_in.address.as_deref().unwrap_or_default());
    let session = loop {
        match sign_in.step()? {
            Step::Done(session) => break session,
            Step::Waiting { address, is_seen } => {
                println!("waiting, seen: {is_seen}, {}", address.unwrap_or_default());
            }
        }
        if Instant::now() > end {
            println!("nobody answered");
            return Ok(());
        }
        std::thread::sleep(sign_in.interval);
    };
    let start = Instant::now();
    let mut client = Client::connect()?;
    client.sign_in(&session, "DirectEC")?;
    let library = Library::read(&mut client)?;
    let games = library.games(&mut client)?;
    println!(
        "{} games in {:.1} s",
        games.len(),
        start.elapsed().as_secs_f32()
    );
    for game in games {
        let size: u64 = game
            .depots_for("french")
            .iter()
            .map(|depot| depot.size)
            .sum();
        println!("{:>8}  {:>7} MB  {}", game.id, size >> 20, game.name);
    }
    Ok(())
}
