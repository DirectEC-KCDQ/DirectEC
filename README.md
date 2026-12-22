# DirectEC

ARM64EC execution layer and zero-copy compositor for Android, without root.

DirectEC is under construction and cannot run a game yet. What exists, how it was
checked and what is missing is kept in [docs/STATUS.md](docs/STATUS.md). Design
decisions are in [docs/adr](docs/adr), and the public API in [docs/API.md](docs/API.md).

No account, no telemetry, no tracker: see
[ADR 4](docs/adr/0004-nothing-about-the-player-leaves-the-phone.md).

## Checking a change

```sh
bash tools/verify.sh
```

It checks licence headers, tracked secrets, formatting, lints, tests and the Android
application, up to the APK. It needs:

- Rust with the `aarch64-linux-android` target, and
  `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER` pointing at the clang of the Android NDK;
- a JDK 21, Python 3, and `ANDROID_HOME` pointing at the Android SDK.

## Licence

Proprietary, see [LICENSE](LICENSE). Third-party components keep their own licences,
listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
