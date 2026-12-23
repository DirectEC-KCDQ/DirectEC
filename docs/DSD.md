# Direct Shader Delivery

Prepares the shaders of a game before it starts, and lets players share them. The reasons
are in [ADR 5](adr/0005-shaders-are-shared-as-recipes.md).

## On the phone

| Step | Where |
|---|---|
| The Vulkan loader records each pipeline the game creates | `icd-loader/src/recording.rs`, `shader-engine/native/recorder.cpp` |
| Before the next start, those the driver does not know are compiled | `session/src/shaders.rs`, `shader-delivery/src/runner.rs`, `shader-engine/src/bin/replay.rs` |
| The player exports, receives or deletes them | `android-bridge/src/shaders.rs`, `ui/ShadersScreen.kt` |

Files, in the cache of each game:

- `shaders/<translator>-<version>/recorded.foz`: what this player met.
- `shaders/<translator>-<version>/shared/*.foz`: what the library gave.
- `shaders/<translator>-<version>/device.txt`: the chip and the driver.
- `gpu/prepared/<translator>-<version>.json`: what the current driver compiled or refused.

The preparation never prevents a game from starting: an error is noted in Direct Debug,
and "Passer" starts the game at once. The driver of a new system or of another component is
recognised, and everything is then compiled again.

## The shared library

It is the branch `dsd` of this repository, read without an account from
`https://raw.githubusercontent.com/DirectEC-KCDQ/DirectEC/dsd/`:

- `<game>/<version>/<translator>.json`: the signed manifest. Its first line is
  `ed25519 <signature>`, which covers the JSON after it.
- `<game>/packs/<sha256>.foz`: the packs.
- `<game>/votes/<version>/<translator>.json`: how many people sent what is not published yet.

`<game>` is `steam-<number>` for the games of Steam, `exe-<fingerprint>` for the others.
`<version>` is the fingerprint of the program.

The application asks once a day for each game whose page is opened, on a network that is
not metered, and only after the player agreed. It only answers while the repository is
public.

## From a player to the library

1. "Envoyer à la bibliothèque" writes a `.zip` and opens the form of a new issue. It holds
   `dsd.json` (game, chip, driver, version of Android) and the packs.
2. The workflow `DSD` takes the file. The job `check` has no secret: it refuses accounts
   younger than 30 days, checks every byte of the archive, and validates each shader with
   the `spirv-val` of Khronos.
3. The job `publish` counts the votes, publishes what has three of them, signs, checks the
   whole library again and replaces the branch. Then it answers in the issue.

Issues start workflows of the default branch only: this works once `dsd.yml` is in `main`.

## For the maintainer

- The key is the secret `DSD_SIGNING_KEY` of the repository. Keep a copy elsewhere: GitHub
  never shows it again. With another key, change `PUBLIC_KEY` in
  `shader-delivery/src/manifest.rs`; older applications then refuse the library.
- `cargo run -p directec-shader-delivery --bin dsd -- verify <folder>` checks a copy of the
  branch.
- **To remove a game**, for instance when its publisher asks for it: delete its folder and
  push the branch again as a single commit, so that nothing stays in the history. The
  `.zip` files attached to issues are deleted with their issue.
- An offer holds at most 256 MiB. GitHub advises to keep a repository under 5 GB: watch the
  size of the branch.
