// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
use directec_components::{InstallRequest, Progress, Store};
use std::{path::PathBuf, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let store = Store::open(args.next().ok_or("usage: import <store> <archive>...")?)?;
    for archive in args {
        let start = Instant::now();
        let request = InstallRequest {
            archive: &archive,
            expected_sha256: None,
            name: archive.file_name().and_then(|name| name.to_str()),
            label: None,
            kind_hint: None,
        };
        let c = store.install(&request, &mut |p: Progress| {
            let _ = p;
            true
        })?;
        println!(
            "{:<11} {:<44} {:>5} files mapped {:>7.1} MB in {:>6.2} s",
            c.info.kind.slug(),
            c.id,
            c.info.files.len(),
            c.unpacked_bytes as f64 / 1e6,
            start.elapsed().as_secs_f64()
        );
    }
    Ok(())
}
