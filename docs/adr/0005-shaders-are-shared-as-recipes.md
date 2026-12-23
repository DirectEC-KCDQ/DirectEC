# 5. Shaders are shared as recipes, never as compiled code

Date: 2026-12-22. Status: accepted.

## Context

Games made for PC compile their shaders while they are being played. Each compilation can
freeze the image, and phones are slow at it. *Direct Shader Delivery* (DSD) prepares them
before the game starts, as Advanced Shader Delivery does on PC, and lets players exchange
them. Three things stand in the way:

- what a driver compiled only suits that chip with that version of that driver;
- a shader runs on the graphics processor, whose drivers have had holes (CVE-2025-13952);
- the shaders of one game can weigh hundreds of megabytes.

## Decision

- **What is exchanged is the recipe**: the SPIR-V and the state of each pipeline, in the
  `.foz` format of Fossilize (MIT), which this repository compiles unmodified. The driver
  of each phone compiles them again. A compiled cache never leaves the phone.
- **Recording** happens in our Vulkan loader, below DXVK and VKD3D-Proton, so no game and
  no translator is changed.
- **Compiling** happens before the game, in another process, `libdirectec_replay.so`. A
  pipeline that kills the driver only kills that process: it is noted, and never tried
  again with that driver. A `seccomp` filter forbids it the network and starting programs.
- **The key** of a shared pipeline is the game, its version, the translator and its
  version, the family of the chip, the driver and its version, and the hash of the
  pipeline.
- **Publishing needs three people**. A pipeline is published for a profile once three
  distinct accounts, at least 30 days old, have sent exactly the same content for it. The
  drafts are not kept: only votes are, under names nobody can trace back.
- **The library is signed** with Ed25519. The application refuses a manifest that is not
  signed, was made for another game, or is older than the last one. A manifest names each
  pack by its SHA-256.
- **Keys can be replaced.** The one that signs manifests is on a server, so it may leak. A
  root key, which never is, signs the list of the keys to trust.
- **Nothing is received from phones that have neither the same generation of chips nor the
  same driver**: the features of the driver change what the translators ask for, so most of
  it would never be used.
- **Only what is missing is downloaded**: packs hold about 512 KiB each, or up to 8 MiB for
  a pipeline larger than that, in the order the game used them.
- **The application never writes to GitHub**. A token inside an APK would be public within
  a day. The player attaches the `.zip` to an issue, with their own account.

Not kept, among what was proposed on 2026-12-23:

- *A database (SQLite) for the state of each game*: it would add a library in C for one list
  of keys, which is written whole and renamed, and only costs one preparation if it is lost.
  Each recipe already has its checksum.
- *Compiled caches made on our own phones*: a cache only suits one build of one driver, and
  loading it means trusting compiled code of the graphics processor. Recipes give the same
  result after one preparation.

## Consequences

- A driver update costs one preparation again, not a new download.
- The library is empty until three people play the same version of a game on phones of the
  same profile.
- Three accomplices with old accounts can publish a pipeline. It still has to be valid
  SPIR-V, and to be compiled in the sandbox; it then runs on the graphics processor like
  the shaders of any game. The player decides whether to receive shaders at all.
- We count accounts, not devices: nothing proves which phone a file came from, and
  identifying phones would go against ADR 4.
- The shaders of a game derive from the work of its publisher. A publisher may ask for
  their removal, see [DSD.md](../DSD.md). Whether to host them at all is a decision of the
  owner of the project.
- Recipes also depend on the options of the translator: those of another version are never
  mixed.
