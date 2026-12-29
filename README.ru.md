<p align="center"><a href="README.md">Français</a> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <b>Русский</b></p>

<picture>
  <source media="(max-width: 640px)" srcset="brand/banner-tall.webp">
  <img src="brand/banner-wide.webp" width="100%" alt="DirectEC. Твои компьютерные игры у тебя в руке: Windows на Android, без root, без аккаунта, без трекеров.">
</picture>

<h1 align="center">Direct’EC</h1>
<p align="center"><strong>Игры для ПК на Android без root-прав.</strong><br>Библиотека игр, индивидуальные профили и встроенная диагностика.</p>
<p align="center">
  <img alt="Версия 3.1.3" src="https://img.shields.io/badge/Direct'EC-3.1.3-2563eb?style=for-the-badge">
  <img alt="Рекомендуется Android 14 или новее" src="https://img.shields.io/badge/Android-14%2B-15803d?style=for-the-badge">
  <img alt="ARM64" src="https://img.shields.io/badge/CPU-ARM64-6d28d9?style=for-the-badge">
  <img alt="Без root-прав" src="https://img.shields.io/badge/Root-Не_нужен-0f766e?style=for-the-badge">
</p>

<p align="center"><a href="#debut">Начало работы</a> · <a href="#editions">APK</a> · <a href="#moteurs">Движки</a> · <a href="#materiel">Требования</a> · <a href="#droits">Лицензии и благодарности</a></p>

---

<a id="debut"></a>
## 🧭 Первые шаги

**Direct’EC продолжает развитие [GameHubLite Plus](https://github.com/Spetnaz971/GameHubLite-Plus).**

**Direct’EC — [оригинальный](docs/ORIGINE.md) проект SpetNaz971.** Его идея — объединить в одном приложении **Direct’EC Cores** (Nano Engine и Pico Engine), **Direct Shader Delivery** и **Direct’Doctor**. По данным GitHub, репозиторий создан **18 декабря 2026 года в 18:28:38 UTC**.

Direct’EC объединяет среду выполнения ARM64EC и композитор, который выводит кадры игры напрямую на экран устройства Android.

1. Для обычной установки выберите версию **Original**. Перед установкой проверьте подпись и контрольную сумму APK.
2. Откройте раздел **Компоненты** и установите необходимые слои совместимости. Можно также импортировать совместимый архив с устройства. Для загрузки из закрытого репозитория компонентов потребуется доступ к нему.
3. Добавьте принадлежащую вам игру и запустите её с профилем по умолчанию. Если игра не запустится, воспользуйтесь **Direct’Doctor**.

> [!IMPORTANT]
> В APK нет ни Windows, ни игр. На загружаемые драйверы и компоненты распространяются собственные условия использования. Перед обновлением сделайте резервную копию данных. Перед игрой по сети ознакомьтесь с правилами издателя.

<a id="editions"></a>
## 📦 Версии для Android

Ознакомьтесь с [описанием выпуска и архивами исходного кода](https://github.com/DirectEC-KCDQ/DirectEC/releases/tag/v3.1.3). Сравните SHA-256 загруженного файла с [контрольными суммами версии 3.1.3](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/SHA256SUMS.txt).

| Версия | Идентификатор Android | Назначение |
| --- | --- | --- |
| [**Original**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-Original.apk) | `com.direct.EC` | Обычная установка и обновления Direct’EC |
| [**REDMAGIC**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-REDMAGIC.apk) | `com.miHoYo.Yuanshen` | Вариант для проверки совместимости на отдельном устройстве |
| [**AnTuTu**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-AnTuTu.apk) | `com.antutu.ABenchMark` | Вариант для проверки совместимости на отдельном устройстве |

> [!WARNING]
> Обе версии для тестирования используют идентификаторы, которые встречаются и у сторонних приложений. Эти версии не связаны с их издателями и не предназначены для замены их приложений. При конфликте выберите Original. Не удаляйте установленное приложение ради установки другой версии. У каждого идентификатора свои данные и обновления.

<a id="moteurs"></a>
## ⚙️ От запуска игры до вывода изображения

| Компонент | Назначение |
| --- | --- |
| 🧠 [Direct’EC Cores](docs/adr/0010-directec-cores.md) | Nano отслеживает время вычислений в игре. Pico регулирует частоту кадров и нагрузку на графический процессор во время игры. |
| 🎨 [Direct Shader Delivery](docs/DSD.md) | Записывает используемые графические конвейеры и подготавливает совместимые шейдеры к следующему запуску. |
| 🎞️ Opti’FrameGen | Создаёт промежуточные кадры с учётом возможностей устройства и выбранного профиля. |
| 🩺 Direct’Doctor | Анализирует журналы запуска и помогает определить причину сбоя. |
| 🔒 [Конфиденциальность](docs/adr/0004-nothing-about-the-player-leaves-the-phone.md) | Учётная запись Direct’EC не нужна. Игровые магазины могут потребовать входа в собственную учётную запись. |

<a id="materiel"></a>
## 📱 Системные требования и совместимость

Проект находится в разработке. Игру *Devil May Cry 4 Special Edition* удалось запустить на REDMAGIC 11 Pro. В [журнале испытаний](docs/STATUS.md) отдельно приведены результаты на телефонах, автоматические тесты и стендовые испытания.

<details open>
<summary><strong>Ориентировочные требования для игр</strong></summary>

| | Минимальные | Рекомендуемые |
| :--- | :--- | :--- |
| Android | 14 | 15 |
| Snapdragon | 870 (Adreno 650) | 8 Gen 3 (Adreno 750) |
| Dimensity | 8100 (Mali-G610 MC6) | 9300 (Immortalis-G720 MC12) |
| Exynos | 2100 (Mali-G78 MP14) | 2500 (Xclipse 950) |
| Оперативная память | 12 ГБ LPDDR5 | 16 ГБ LPDDR5X |
| Накопитель | UFS 3.1 | UFS 4.0 |
| Охлаждение | Внешний вентилятор мощностью 20 Вт | Внешний вентилятор мощностью 30 Вт с теплоотводящей пластиной |

Эти значения приблизительны. В протестированном устройстве установлен Snapdragon 8 Elite Gen 5. Показатели для Dimensity и Exynos ещё предстоит проверить на реальных устройствах. Драйверы Turnip предназначены для графических процессоров Adreno. Для установки APK требуется как минимум Android 12 (API 31). Для игр рекомендуется Android 14 или новее.

</details>

<a id="droits"></a>
## 📜 Интеллектуальная собственность, благодарности и правовая информация

<details open>
<summary><strong>1. Авторские права и лицензия Direct’EC</strong></summary>

**Copyright © 2026 [SpetNaz971](https://github.com/Spetnaz971).**

SpetNaz971 сохраняет авторские права на собственные разработки для GameHubLite Plus и Direct’EC, включая созданные им реализации, скрипты и алгоритмы для **GHLP Cores** (Nano и Pico), **Direct’EC Cores** и **Direct Shader Delivery**.

**Все права на Direct’EC Cores и Direct Shader Delivery защищены.** Оба модуля и относящиеся к ним файлы распространяются по [проприетарной лицензии](LICENSE.proprietary). Для их извлечения, обратной разработки, изменения, воспроизведения, распространения и повторного использования в публичных или коммерческих целях необходимо предварительное письменное разрешение SpetNaz971. При этом сохраняются права, гарантированные законом, условия размещения кода и разрешения, предусмотренные LGPL.

**О проекте [The412Banner/DirectGames](https://github.com/The412Banner/DirectGames)** — SpetNaz971 считает этот проект форком Direct’EC, происхождение которого не указано. По словам SpetNaz971, он не давал этому проекту отдельного разрешения на повторное использование или изменение **Direct’EC Cores**, **Direct’Doctor** или **Direct Shader Delivery**.

**Официальный APK** — Для распространения приложения целиком SpetNaz971 использует свои разработки на отдельных условиях. Права на свободный код остаются неизменными. Это не даёт третьим лицам права распространять проприетарные движки. См. [условия распространения](docs/DISTRIBUTION.md).

**Свободная часть Direct’EC** — Остальной оригинальный исходный код распространяется по [лицензии GNU GPL только версии 3](LICENSE) (`GPL-3.0-only`). [Список проприетарных файлов](LICENSE.scope) определяет границы двух лицензий. Сторонний код, включая встроенные библиотеки и загружаемые компоненты, сохраняет исходные лицензии и уведомления об авторских правах. Лицензия предыдущих версий GameHubLite Plus остаётся прежней.

Вы можете использовать, изучать, изменять и копировать код, подпадающий под GPL, в том числе в коммерческих целях. При распространении изменённой версии сохраните обязательные уведомления, укажите изменения и их даты и распространите весь охватываемый лицензией материал на тех же условиях. Если вы распространяете двоичный файл, содержащий только компоненты под GPL, предоставьте доступ к соответствующему исходному коду и скриптам для сборки и установки согласно разделу 6 GPLv3.

Вклад в свободную часть проекта принимается на условиях `GPL-3.0-only`. Если одной GPL недостаточно для включения таких изменений в официальный APK, потребуются дополнительные права. Указывайте происхождение и лицензию всех сторонних материалов.

</details>

<details>
<summary><strong>2. История проекта, благодарности и сторонние компоненты</strong></summary>

Direct’EC — бесплатный некоммерческий проект. SpetNaz971 не получает от него дохода. Этот выбор не ограничивает права других распространителей.

- **История проекта** — Direct’EC продолжает развитие [GameHubLite Plus](https://github.com/Spetnaz971/GameHubLite-Plus), основанного на [GameHub Lite](https://github.com/Producdevity/gamehub-lite). Контроллеры `WineAdpfController` и `ThermalController` на Java появились до начала работы над [Direct’EC Cores](directec-core/cores/src/lib.rs) на Rust и Zig.
- **Интеграция Epic** — Исследования и реализация [команды GameNative](https://github.com/utkarshdalal/GameNative) легли в основу работы над магазином, аутентификацией, загрузками и синхронизацией библиотеки в GameHubLite Plus.
- **Менеджер компонентов** — При разработке менеджера в GameHubLite Plus использовалась идея из [Bannerhub-ReVanced](https://github.com/The412Banner/bannerhub-revanced).
- **Поддержка BCN** — Благодарим инженера [Ли Гао (Lee Gao)](https://github.com/leegao/bionic-vulkan-wrapper/) за исследования в области сжатых текстур.
- **FSR 4.1.2 Lite и FSR 3.1** — Благодарим [Омера Михаэлиса (Omer Michaelis)](https://github.com/michaelisomer-cyber/Winlator-NeuralScale) за исследования в области масштабирования изображений. На компоненты FidelityFX распространяются лицензии AMD.
- **Вывод изображения и производительность** — SpetNaz971 опирался на документацию Android по [SurfaceFlinger](https://source.android.com/docs/core/graphics/surfaceflinger-windowmanager?hl=fr) и [ADPF](https://developer.android.com/games/optimize/adpf?hl=fr).
- **Техническая связь с DisplayX** — Direct’EC и [DisplayX от Pipetto-crypto](https://github.com/Pipetto-crypto/DisplayX) решают одну техническую задачу — прямой вывод изображений на Android. SpetNaz971 уточняет, что никогда не изучал код DisplayX. Сходство задач не означает, что одна реализация основана на другой.
- **Direct Shader Delivery** — При создании собственной реализации SpetNaz971 вдохновлялся концепцией Advanced Shader Delivery от Microsoft.
- **Direct’Doctor** — SpetNaz971 указывает [zaxalsnhddjd-star](https://github.com/zaxalsnhddjd-star) как автора исходной идеи для GameHubLite Plus, возникшей в ходе [обсуждения GameHub Lite](https://github.com/Producdevity/gamehub-lite/issues/140). В обсуждении речь шла о расширении Gemini для игровых кодов и перевода. Инструмент диагностики разработал SpetNaz971.
- **Эмуляция и драйверы** — Права на [Wine](https://github.com/wine-mirror/wine), [Proton](https://github.com/ValveSoftware/Proton), [DXVK](https://github.com/doitsujin/dxvk), [VKD3D-Proton](https://github.com/HansKristian-Work/vkd3d-proton), [Box64](https://github.com/ptitSeb/box64), [FEXCore](https://github.com/FEX-Emu/FEX) и сторонние драйверы графических процессоров принадлежат соответствующим правообладателям. Их исходные лицензии сохраняют силу.

См. [уведомления и лицензии сторонних компонентов](THIRD_PARTY_NOTICES.md) и [тексты лицензий](licenses/).

</details>

<details>
<summary><strong>3. Правовая информация и гарантии</strong></summary>

Direct’EC предоставляется «как есть», без гарантий в пределах, установленных разделами 15 и 16 GPLv3 и применимым законодательством. Создавайте резервные копии данных и проверяйте условия использования игр и сервисов. Упомянутые товарные знаки принадлежат их владельцам. Упоминание знака не означает поддержки проекта его владельцем.

Просим не собирать содержимое репозитория автоматически и не использовать его для обучения моделей ИИ. Это добровольная просьба, которая не является условием лицензии.

</details>
