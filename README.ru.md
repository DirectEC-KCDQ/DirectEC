<p align="center"><a href="README.md">Français</a> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <b>Русский</b></p>

<picture>
  <source media="(max-width: 640px)" srcset="brand/banner-tall.webp">
  <img src="brand/banner-wide.webp" width="100%" alt="DirectEC. Твои компьютерные игры у тебя в руке: Windows на Android, без root, без аккаунта, без трекеров.">
</picture>

# DirectEC

Слой исполнения ARM64EC и композитор без копирования для Android, без root.

DirectEC находится в разработке. Первая коммерческая игра, Devil May Cry 4 Special Edition, работает
на Redmagic 11 Pro. Что уже есть, как это проверено и чего не хватает, описано в
[docs/STATUS.md](docs/STATUS.md). Проектные решения собраны в [docs/adr](docs/adr), публичный API описан
в [docs/API.md](docs/API.md), логотип и правила его использования находятся в [brand](brand). Эти
технические документы на английском языке.

Без аккаунта, без телеметрии, без трекеров: см.
[ADR 4](docs/adr/0004-nothing-about-the-player-leaves-the-phone.md).

## Требования к телефону

| | Минимум | Рекомендуется |
| :--- | :--- | :--- |
| Android | 14 | 15 |
| Snapdragon | 870 (Adreno 650) | 8 Gen 3 (Adreno 750) |
| Dimensity | 8100 (Mali-G610 MC6) | 9300 (Immortalis-G720 MC12) |
| Exynos | 2100 (Mali-G78 MP14) | 2500 (Xclipse 950) |
| Память | 12 ГБ LPDDR5 | 16 ГБ LPDDR5X |
| Накопитель | UFS 3.1 | UFS 4.0 |
| Охлаждение | внешний кулер, 20 Вт | внешний кулер, 30 Вт, с теплоотводящей пластиной |

Телефон слабее минимума может перегреваться. DirectEC измеряли только на Snapdragon 8 Elite Gen 5.
Указанные Dimensity и Exynos ближе всего к нужным Snapdragon в публичных тестах скорости: DirectEC на них
ни разу не запускали, а его драйверы Turnip предназначены только для Adreno.

Opti'FrameGen создаёт кадры на всех этих телефонах в режиме « × 2 »; для « × 3 » нужен NPU процессора Snapdragon.

## Проверка изменений

```sh
bash tools/verify.sh
```

Эта команда проверяет заголовки лицензий, отсутствие секретов, публичный API, библиотеку шейдеров,
форматирование, статический анализ, тесты и приложение Android вплоть до APK. Потребуются:

- Rust с целями `aarch64-linux-android` и `x86_64-pc-windows-msvc` и переменная
  `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER`, указывающая на clang из Android NDK;
- JDK 21, Python 3 и переменная `ANDROID_HOME`, указывающая на Android SDK.

## Лицензия

Исходный код DirectEC распространяется на условиях GNU GPL только версии 3 (GPL-3.0-only), кроме DirectEC Cores, Direct Shader Delivery и относящихся к ним файлов. Их изменение и распространение требуют предварительного письменного разрешения, если иное не предусмотрено обязательными нормами закона. См. [LICENSE.scope](LICENSE.scope), [LICENSE](LICENSE) и [LICENSE.proprietary](LICENSE.proprietary). SpetNaz971 разрешает установку и личное некоммерческое использование движков официального APK. Права по GPL сохраняются. Допускаются изменения для личного использования и обратная разработка для их отладки в объёме, требуемом LGPL, включая замену совместимых библиотек.

[Third-party notices](THIRD_PARTY_NOTICES.md)
