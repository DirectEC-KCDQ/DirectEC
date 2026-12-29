<p align="center"><a href="README.md">Français</a> · <b>Español</b> · <a href="README.pt.md">Português</a> · <a href="README.ru.md">Русский</a></p>

<picture>
  <source media="(max-width: 640px)" srcset="brand/banner-tall.webp">
  <img src="brand/banner-wide.webp" width="100%" alt="DirectEC. Tus juegos de PC, en tu mano: Windows en Android, sin root, sin cuenta, sin rastreadores.">
</picture>

<h1 align="center">Direct’EC</h1>
<p align="center"><strong>Tus juegos de PC en Android, sin root.</strong><br>Una biblioteca, perfiles para cada juego y diagnóstico integrado.</p>
<p align="center">
  <img alt="Versión 3.1.3" src="https://img.shields.io/badge/Direct'EC-3.1.3-2563eb?style=for-the-badge">
  <img alt="Se recomienda Android 14 o posterior" src="https://img.shields.io/badge/Android-14%2B-15803d?style=for-the-badge">
  <img alt="ARM64" src="https://img.shields.io/badge/CPU-ARM64-6d28d9?style=for-the-badge">
  <img alt="Sin root" src="https://img.shields.io/badge/Root-No_requerido-0f766e?style=for-the-badge">
</p>

<p align="center"><a href="#debut">Primeros pasos</a> · <a href="#editions">APK</a> · <a href="#moteurs">Motores</a> · <a href="#materiel">Requisitos</a> · <a href="#droits">Licencias y créditos</a></p>

---

<a id="debut"></a>
## 🧭 Primeros pasos

**Direct’EC da continuidad a [GameHubLite Plus](https://github.com/Spetnaz971/GameHubLite-Plus).**

**Direct’EC es el proyecto [original](docs/ORIGINE.md) de SpetNaz971.** Su idea es reunir en una sola aplicación **Direct’EC Cores** (Nano Engine y Pico Engine), **Direct Shader Delivery** y **Direct’Doctor**. GitHub registra la creación del repositorio el **18 de diciembre de 2026 a las 18:28:38 UTC**.

Direct’EC combina una capa de ejecución ARM64EC con un compositor que muestra los fotogramas del juego directamente en Android.

1. Elige la edición **Original** para una instalación estándar. Comprueba la firma y la suma de verificación del APK antes de instalarlo.
2. Abre **Componentes** para instalar las capas de compatibilidad necesarias. También puedes importar un archivo local compatible. Las descargas privadas requieren acceso al repositorio de componentes.
3. Añade un juego que tengas, ejecútalo con su perfil predeterminado y consulta **Direct’Doctor** si no se inicia.

> [!IMPORTANT]
> El APK no incluye Windows ni juegos. Los controladores y componentes descargados tienen sus propias condiciones de uso. Haz una copia de seguridad de tus datos antes de actualizar. Consulta las normas de los editores antes de jugar en línea.

<a id="editions"></a>
## 📦 Ediciones para Android

Consulta las [notas de la versión y los archivos de código fuente](https://github.com/DirectEC-KCDQ/DirectEC/releases/tag/v3.1.3) y compara el SHA-256 del archivo descargado con las [sumas de verificación de la versión 3.1.3](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/SHA256SUMS.txt).

| Edición | Identificador de Android | Uso |
| --- | --- | --- |
| [**Original**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-Original.apk) | `com.direct.EC` | Instalación estándar y actualizaciones de Direct’EC |
| [**REDMAGIC**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-REDMAGIC.apk) | `com.miHoYo.Yuanshen` | Variante de compatibilidad para pruebas en un dispositivo dedicado |
| [**AnTuTu**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-AnTuTu.apk) | `com.antutu.ABenchMark` | Variante de compatibilidad para pruebas en un dispositivo dedicado |

> [!WARNING]
> Las dos variantes usan identificadores que también utilizan aplicaciones de terceros. No están vinculadas a esos editores ni están diseñadas para sustituir sus aplicaciones. Si hay un conflicto, elige Original. No desinstales una aplicación existente para forzar la instalación. Cada identificador tiene sus propios datos y actualizaciones.

<a id="moteurs"></a>
## ⚙️ Del inicio del juego a la imagen en pantalla

| Función | Qué hace |
| --- | --- |
| 🧠 [Direct’EC Cores](docs/adr/0010-directec-cores.md) | Nano mide los tiempos de cálculo durante la partida. Pico ajusta la frecuencia de fotogramas y la carga gráfica de la sesión. |
| 🎨 [Direct Shader Delivery](docs/DSD.md) | Registra las canalizaciones gráficas utilizadas y prepara los shaders compatibles antes de la siguiente partida. |
| 🎞️ Opti’FrameGen | Genera fotogramas intermedios según el hardware y el perfil seleccionado. |
| 🩺 Direct’Doctor | Analiza los registros de inicio y ayuda a identificar la causa de un fallo. |
| 🔒 [Privacidad](docs/adr/0004-nothing-about-the-player-leaves-the-phone.md) | No necesitas una cuenta de Direct’EC. Las tiendas pueden pedirte que inicies sesión con tu propia cuenta. |

<a id="materiel"></a>
## 📱 Requisitos y compatibilidad

El proyecto está en desarrollo. *Devil May Cry 4 Special Edition* se ha iniciado en un REDMAGIC 11 Pro. El [registro de pruebas](docs/STATUS.md) distingue los resultados en teléfonos, las pruebas automatizadas y las de banco.

<details open>
<summary><strong>Requisitos orientativos para jugar</strong></summary>

| | Mínimo | Recomendado |
| :--- | :--- | :--- |
| Android | 14 | 15 |
| Snapdragon | 870 (Adreno 650) | 8 Gen 3 (Adreno 750) |
| Dimensity | 8100 (Mali-G610 MC6) | 9300 (Immortalis-G720 MC12) |
| Exynos | 2100 (Mali-G78 MP14) | 2500 (Xclipse 950) |
| Memoria | 12 GB LPDDR5 | 16 GB LPDDR5X |
| Almacenamiento | UFS 3.1 | UFS 4.0 |
| Refrigeración | Ventilador externo de 20 W | Ventilador externo de 30 W con placa térmica |

Estos valores son orientativos. El modelo probado lleva un Snapdragon 8 Elite Gen 5. Las cifras de Dimensity y Exynos aún deben validarse en dispositivos reales. Los controladores Turnip son para las GPU Adreno. Para instalar el APK necesitas como mínimo Android 12 (API 31). Para jugar se recomienda Android 14 o posterior.

</details>

<a id="droits"></a>
## 📜 Propiedad intelectual, créditos y aviso legal

<details open>
<summary><strong>1. Derechos de autor y licencia de Direct’EC</strong></summary>

**Copyright © 2026 [SpetNaz971](https://github.com/Spetnaz971).**

SpetNaz971 conserva los derechos de autor sobre sus aportaciones originales a GameHubLite Plus y Direct’EC, en particular las implementaciones, los scripts y los algoritmos que escribió para **GHLP Cores** (Nano y Pico), **Direct’EC Cores** y **Direct Shader Delivery**.

**Todos los derechos reservados sobre Direct’EC Cores y Direct Shader Delivery.** Estos dos módulos y sus archivos específicos están sujetos a una [licencia propietaria](LICENSE.proprietary). Sin perjuicio de los derechos irrenunciables, las condiciones de alojamiento y los permisos exigidos por la LGPL, su extracción, ingeniería inversa, modificación, reproducción, redistribución y reutilización pública o comercial requieren la autorización previa y por escrito de SpetNaz971.

**Sobre [The412Banner/DirectGames](https://github.com/The412Banner/DirectGames)** — SpetNaz971 considera que se trata de un fork no declarado de Direct’EC y afirma que no ha concedido a ese proyecto autorización específica para reutilizar o modificar **Direct’EC Cores**, **Direct’Doctor** ni **Direct Shader Delivery**.

**APK oficial** — SpetNaz971 ejerce sus derechos sobre sus propias aportaciones bajo un régimen distinto para distribuir la aplicación completa. Los derechos sobre el código libre permanecen intactos. Esta distinción no autoriza a terceros a distribuir los motores reservados. Consulta las [condiciones de distribución](docs/DISTRIBUTION.md).

**Parte libre de Direct’EC** — El resto del código fuente original se distribuye bajo la [GNU GPL, exclusivamente la versión 3](LICENSE) (`GPL-3.0-only`). La [lista de archivos reservados](LICENSE.scope) delimita ambos ámbitos. Las fuentes externas, incluidas las bibliotecas integradas y los componentes descargados, conservan sus licencias originales y avisos de autoría. Esta decisión no modifica la licencia de las versiones anteriores de GameHubLite Plus.

Puedes usar, estudiar, modificar y copiar el código cubierto, también con fines comerciales. Si redistribuyes una versión modificada, conserva los avisos obligatorios, indica los cambios y sus fechas y distribuye el conjunto cubierto bajo la misma licencia. Si distribuyes un binario que contiene únicamente componentes GPL, facilita el acceso al código fuente correspondiente y a los scripts necesarios para compilarlo e instalarlo, conforme al artículo 6 de la GPLv3.

Aceptamos contribuciones a la parte libre bajo `GPL-3.0-only`. Para incluirlas en el APK oficial se necesitan derechos adicionales cuando la GPL por sí sola no lo permita. Indica el origen y la licencia de toda aportación de terceros.

</details>

<details>
<summary><strong>2. Orígenes, créditos y componentes de terceros</strong></summary>

Direct’EC es un proyecto gratuito y sin ánimo de lucro. SpetNaz971 no obtiene ingresos de él. Esta decisión no limita los derechos de otros distribuidores.

- **Orígenes** — Direct’EC da continuidad a [GameHubLite Plus](https://github.com/Spetnaz971/GameHubLite-Plus), que a su vez procede de [GameHub Lite](https://github.com/Producdevity/gamehub-lite). Los controladores Java `WineAdpfController` y `ThermalController` precedieron al desarrollo de [Direct’EC Cores](directec-core/cores/src/lib.rs) en Rust y Zig.
- **Integración de Epic** — Las investigaciones y la implementación del [equipo de GameNative](https://github.com/utkarshdalal/GameNative) sirvieron de base para la tienda, la autenticación, las descargas y la sincronización de la biblioteca en GameHubLite Plus.
- **Gestor de componentes** — La técnica de [Bannerhub-ReVanced](https://github.com/The412Banner/bannerhub-revanced) inspiró el gestor de GameHubLite Plus.
- **Compatibilidad con BCN** — Gracias al ingeniero [Lee Gao](https://github.com/leegao/bionic-vulkan-wrapper/) por sus investigaciones sobre texturas comprimidas.
- **FSR 4.1.2 Lite y FSR 3.1** — Gracias a [Omer Michaelis](https://github.com/michaelisomer-cyber/Winlator-NeuralScale) por sus investigaciones sobre el reescalado. Los componentes de FidelityFX siguen sujetos a las licencias de AMD.
- **Imagen y rendimiento** — SpetNaz971 se basó en la documentación de Android sobre [SurfaceFlinger](https://source.android.com/docs/core/graphics/surfaceflinger-windowmanager?hl=fr) y [ADPF](https://developer.android.com/games/optimize/adpf?hl=fr).
- **Relación técnica con DisplayX** — Direct’EC y [DisplayX de Pipetto-crypto](https://github.com/Pipetto-crypto/DisplayX) abordan el mismo problema técnico, la presentación directa de imágenes en Android. SpetNaz971 aclara que nunca ha consultado el código de DisplayX. Esta coincidencia no implica que una implementación derive de la otra.
- **Direct Shader Delivery** — SpetNaz971 se inspiró en el concepto Advanced Shader Delivery de Microsoft para diseñar su propia implementación.
- **Direct’Doctor** — SpetNaz971 atribuye la idea inicial a [zaxalsnhddjd-star](https://github.com/zaxalsnhddjd-star) a raíz de sus [conversaciones sobre GameHub Lite](https://github.com/Producdevity/gamehub-lite/issues/140) para GameHubLite Plus. El hilo trata sobre una extensión de Gemini para códigos de juego y traducción. SpetNaz971 desarrolló la herramienta de diagnóstico.
- **Emulación y controladores** — Los derechos sobre [Wine](https://github.com/wine-mirror/wine), [Proton](https://github.com/ValveSoftware/Proton), [DXVK](https://github.com/doitsujin/dxvk), [VKD3D-Proton](https://github.com/HansKristian-Work/vkd3d-proton), [Box64](https://github.com/ptitSeb/box64), [FEXCore](https://github.com/FEX-Emu/FEX) y los controladores de GPU de terceros pertenecen a sus respectivos titulares. Siguen vigentes sus licencias originales.

Consulta los [avisos y licencias de terceros](THIRD_PARTY_NOTICES.md) y los [textos de las licencias](licenses/).

</details>

<details>
<summary><strong>3. Aviso legal y garantías</strong></summary>

Direct’EC se proporciona tal cual, sin garantías dentro de los límites de los artículos 15 y 16 de la GPLv3 y de la legislación aplicable. Haz una copia de seguridad de tus datos y consulta las condiciones de uso de tus juegos y servicios. Las marcas citadas pertenecen a sus respectivos titulares. Su mención no implica que respalden el proyecto.

Te pedimos que evites la recopilación automatizada del contenido del repositorio y su uso para entrenar modelos de IA. Esta petición es voluntaria y no constituye una condición de la licencia.

</details>
