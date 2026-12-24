<picture>
  <source media="(max-width: 640px)" srcset="brand/banner-tall.webp">
  <img src="brand/banner-wide.webp" width="100%" alt="DirectEC. Tes jeux PC, dans ta main : Windows sur Android, sans root, sans compte, sans pisteur.">
</picture>

# DirectEC

ARM64EC execution layer and zero-copy compositor for Android, without root.

DirectEC is under construction. A first commercial game, Devil May Cry 4 Special Edition, runs
on a Redmagic 11 Pro. What exists, how it was checked and what is missing is kept in
[docs/STATUS.md](docs/STATUS.md). Design decisions are in [docs/adr](docs/adr), the public API in
[docs/API.md](docs/API.md), and the logo with its rules in [brand](brand).

No account, no telemetry, no tracker: see
[ADR 4](docs/adr/0004-nothing-about-the-player-leaves-the-phone.md).

## What a phone needs

| | Minimum | Recommended |
| :--- | :--- | :--- |
| Android | 14 | 15 |
| Snapdragon | 870 (Adreno 650) | 8 Gen 3 (Adreno 750) |
| Dimensity | 8100 (Mali-G610 MC6) | 9300 (Immortalis-G720 MC12) |
| Exynos | 2100 (Mali-G78 MP14) | 2500 (Xclipse 950) |
| Memory | 12 GB LPDDR5 | 16 GB LPDDR5X |
| Storage | UFS 3.1 | UFS 4.0 |
| Cooling | external cooler, 20 W | external cooler, 30 W, with a heat sink |

Below the minimum, a phone may overheat. DirectEC has only been measured on a Snapdragon 8 Elite
Gen 5. The Dimensity and the Exynos are the closest ones in public tests of speed: DirectEC was
never tried on them, and its Turnip drivers are for Adreno only.

## Checking a change

```sh
bash tools/verify.sh
```

It checks licence headers, tracked secrets, the public API, the shared shader library,
formatting, lints, tests and the Android application, up to the APK. It needs:

- Rust with the `aarch64-linux-android` target, and
  `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER` pointing at the clang of the Android NDK;
- a JDK 21, Python 3, and `ANDROID_HOME` pointing at the Android SDK.

## Licence

Proprietary, see [LICENSE](LICENSE). Third-party components keep their own licences,
listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
