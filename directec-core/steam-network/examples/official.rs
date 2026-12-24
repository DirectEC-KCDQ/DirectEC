// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_content::Progress;
use directec_steam_network::{Error, Official, Web};
use std::path::Path;
use std::time::Instant;

fn main() -> Result<(), Error> {
    let Some(folder) = std::env::args().nth(1) else {
        eprintln!("usage: official <folder of steam.exe>");
        std::process::exit(2);
    };
    let start = Instant::now();
    let web = Web::new(1);
    let official = Official::find(&web)?;
    println!("version {}, {} bytes", official.version, official.size());
    official.download(&web, Path::new(&folder), &Progress::default())?;
    println!("complete in {:.1} s", start.elapsed().as_secs_f32());
    Ok(())
}
