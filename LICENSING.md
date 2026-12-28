DirectEC · Licensing by file
=============================

Copyright © 2026 SpetNaz971 and the respective contributors.

This source tree has two separate licensing scopes. The GPL text in
[LICENSE](LICENSE) is unmodified. It applies only to the GPL portion.
The holder uses separate rights in the holder’s own contributions for the
official Android application. A recipient may exercise all GPL rights in
the GPL files. No linking exception is granted to downstream distributors.
See [binary distribution](docs/DISTRIBUTION.md) for the release checks.

Original DirectEC source, scripts, manifests and documentation outside the reserved list are licensed under [GNU GPL version 3 only](LICENSE) (GPL-3.0-only) to the extent owned by the author. Existing third-party notices, licences, fonts, artwork, binaries, brand rights and upstream patches are unaffected. See [third-party notices](THIRD_PARTY_NOTICES.md). In third_party, the DirectEC configuration file manifests/fonts.conf carries its own GPL identifier.

The file list applies at file level. Using a reserved module does not grant rights to that module. The android-bridge, runtime, session and icd-loader crates contain files under different terms. The original source of other crates may also depend on reserved modules. No rights to earlier GameHubLite Plus versions are granted here.

Reserved files
--------------

Only the original DirectEC Cores and Direct Shader Delivery material in the following paths is governed by [LicenseRef-DirectEC-Proprietary](LICENSE.proprietary). This includes the dedicated recorder and replay engine, associated scripts, tests and documentation. No modification, copying or redistribution is authorised without prior written permission, subject to the permissions and exceptions in that licence and mandatory law.

- `android-app/app/src/main/kotlin/io/github/spetnaz971/directec/data/ShaderLibrary.kt`
- `android-app/app/src/main/kotlin/io/github/spetnaz971/directec/ui/ShadersScreen.kt`
- `android-app/app/src/test/kotlin/io/github/spetnaz971/directec/ShaderLibraryTest.kt`
- `api/repository/.github/ISSUE_TEMPLATE/dsd.yml`
- `api/repository/.github/workflows/dsd.yml`
- `api/repository/dsd.json`
- `directec-core/android-bridge/src/shaders.rs`
- `directec-core/cores/Cargo.toml`
- `directec-core/cores/src/adpf.rs`
- `directec-core/cores/src/kgsl.rs`
- `directec-core/cores/src/lib.rs`
- `directec-core/cores/src/nano.rs`
- `directec-core/cores/src/pico.rs`
- `directec-core/cores/src/places.rs`
- `directec-core/cores/src/processors.rs`
- `directec-core/cores/src/speculation.rs`
- `directec-core/cores/src/thermal.rs`
- `directec-core/cores/src/threads.rs`
- `directec-core/cores/src/variables.rs`
- `directec-core/cores/src/worker_samples.in`
- `directec-core/icd-loader/src/recording.rs`
- `directec-core/icd-loader/tests/shaders.rs`
- `directec-core/runtime/src/shaders.rs`
- `directec-core/session/src/power.rs`
- `directec-core/session/src/shaders.rs`
- `directec-core/shader-delivery/Cargo.toml`
- `directec-core/shader-delivery/src/bin/dsd.rs`
- `directec-core/shader-delivery/src/contribution.rs`
- `directec-core/shader-delivery/src/foz.rs`
- `directec-core/shader-delivery/src/keyring.rs`
- `directec-core/shader-delivery/src/lib.rs`
- `directec-core/shader-delivery/src/library.rs`
- `directec-core/shader-delivery/src/manifest.rs`
- `directec-core/shader-delivery/src/packs.rs`
- `directec-core/shader-delivery/src/pool.rs`
- `directec-core/shader-delivery/src/profile.rs`
- `directec-core/shader-delivery/src/recipes.rs`
- `directec-core/shader-delivery/src/runner.rs`
- `directec-core/shader-delivery/src/spirv.rs`
- `directec-core/shader-engine/Cargo.toml`
- `directec-core/shader-engine/build.rs`
- `directec-core/shader-engine/native/engine.h`
- `directec-core/shader-engine/native/hardening.h`
- `directec-core/shader-engine/native/recorder.cpp`
- `directec-core/shader-engine/native/replayer.cpp`
- `directec-core/shader-engine/src/bin/replay.rs`
- `directec-core/shader-engine/src/lib.rs`
- `directec-core/shader-engine/src/native.rs`
- `directec-core/shader-engine/src/recorder.rs`
- `directec-core/shader-engine/src/replay.rs`
- `directec-core/shader-engine/src/sandbox.rs`
- `directec-core/shader-engine/tests/recorder.rs`
- `docs/DSD.md`
- `docs/adr/0005-shaders-are-shared-as-recipes.md`
- `docs/adr/0010-directec-cores.md`
- `tools/build_dsd.sh`
- `tools/dsd_intake.py`
- `tools/fetch_dsd.sh`
- `tools/publish_dsd.sh`
- `tools/test_dsd_intake.py`
