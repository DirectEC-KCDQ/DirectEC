# Direct Shaders Delivery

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
- `shaders/<translator>-<version>/used.<n>.foz`: the names of the pipelines of a session, then
  `score.json`: how many of them were compiled before it started.
- `shaders/<translator>-<version>/revision`: of the last manifest that was taken.
- `gpu/prepared/<translator>-<version>.json`: what the current driver compiled or refused.

One process writes at a time: the session holds `shaders.lock` until the game ends, and the
application tells the player to come back later. Reading needs nothing. Files are written
aside, sent to the storage, then renamed; a pack that is not whole is downloaded again. The
recipes of a version of DXVK or VKD3D-Proton that was not used for 30 days are deleted.

For tests, the variable `DSD_OVERRIDE_DB` of a game names a folder of
`<translator>-<version>/*.foz` to use instead of what the library gave.

The preparation never prevents a game from starting: an error is noted in Direct Debug,
and "Passer" starts the game at once. The driver of a new system or of another component is
recognised, and everything is then compiled again.

## The shared library

It is the branch `dsd` of this repository, read without an account from
`https://raw.githubusercontent.com/DirectEC-KCDQ/DirectEC/dsd/`:

- `keys.json`: the keys that may sign the manifests, signed by the root key.
- `<game>/<version>/<translator>.json`: the signed manifest. Its first line is
  `ed25519 <signature>`, which covers the JSON after it.
- `<game>/packs/<sha256>.foz`: the packs.
- `<game>/votes/<version>/<translator>.json`: how many people sent what is not published yet.

`<game>` is `steam-<number>` for the games of Steam, `exe-<fingerprint>` for the others.
`<version>` is the fingerprint of the program.

A manifest says, for each offer, the generation of the chip, the driver with its version,
and the versions of Android it was met on. The application compares them with the phone
**before** any download of shaders:

| Chip and driver | What happens |
|---|---|
| the same | the packs are received |
| the same generation of chips, or another version of the same driver | received, and the player is told that some may be refused |
| both different | nothing is downloaded, and the player is told what the library has |

The version of Android is only informative: what counts is the driver, which changes with
it. A manifest older than the last one that was taken is refused.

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
  never shows it again.
- The **root key** never goes on a server: it only signs `keys.json`. The application knows
  its public half, `ROOT` in `shader-delivery/src/keyring.rs`. Without the root, no key can
  be changed for the applications that are already installed: keep two copies, offline.
- **To replace the key**, or if it leaked: make another one, then run
  `dsd keys <revision> <new public key> > keys.json` with the root in `DSD_ROOT_KEY` and a
  revision larger than the last one, and `dsd renew <folder> <old public key>` with the new
  key in `DSD_SIGNING_KEY`. Push both at once, and change the secret. Applications take the
  list before they use a manifest, a day later at most, and never go back to an older one.
  Votes start again.
- `cargo run -p directec-shader-delivery --bin dsd -- verify <folder>` checks a copy of the
  branch.
- **To remove a game**, for instance when its publisher asks for it: delete its folder and
  push the branch again as a single commit, so that nothing stays in the history. The
  `.zip` files attached to issues are deleted with their issue.
  Known gap: a game published again after that starts at revision 1, which phones that
  hold a larger one refuse.
- An offer holds at most 256 MiB. GitHub advises to keep a repository under 5 GB: watch the
  size of the branch.
