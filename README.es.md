<p align="center"><a href="README.md">Français</a> · <b>Español</b> · <a href="README.pt.md">Português</a> · <a href="README.ru.md">Русский</a></p>

<picture>
  <source media="(max-width: 640px)" srcset="brand/banner-tall.webp">
  <img src="brand/banner-wide.webp" width="100%" alt="DirectEC. Tus juegos de PC, en tu mano: Windows en Android, sin root, sin cuenta, sin rastreadores.">
</picture>

# DirectEC

Capa de ejecución ARM64EC y compositor sin copias para Android, sin root.

DirectEC está en construcción. Un primer juego comercial, Devil May Cry 4 Special Edition, funciona
en un Redmagic 11 Pro. Lo que existe, cómo se ha comprobado y lo que falta está en
[docs/STATUS.md](docs/STATUS.md). Las decisiones de diseño están en [docs/adr](docs/adr), la API pública
en [docs/API.md](docs/API.md) y el logotipo con sus reglas en [brand](brand). Estos documentos técnicos
están en inglés.

Sin cuenta, sin telemetría, sin rastreadores: consulta
[ADR 4](docs/adr/0004-nothing-about-the-player-leaves-the-phone.md).

## Requisitos

| | Mínimo | Recomendado |
| :--- | :--- | :--- |
| Android | 14 | 15 |
| Snapdragon | 870 (Adreno 650) | 8 Gen 3 (Adreno 750) |
| Dimensity | 8100 (Mali-G610 MC6) | 9300 (Immortalis-G720 MC12) |
| Exynos | 2100 (Mali-G78 MP14) | 2500 (Xclipse 950) |
| Memoria | 12 GB LPDDR5 | 16 GB LPDDR5X |
| Almacenamiento | UFS 3.1 | UFS 4.0 |
| Refrigeración | ventilador externo de 20 W | ventilador externo de 30 W, con placa térmica |

Por debajo del mínimo, el teléfono puede calentarse demasiado. DirectEC solo se ha medido en un Snapdragon 8
Elite Gen 5. Los Dimensity y Exynos indicados son los más cercanos en las pruebas de velocidad
públicas: DirectEC nunca se ha probado en ellos, y sus controladores Turnip son solo para Adreno.

Opti'FrameGen genera imágenes en todos estos teléfonos con « × 2 »; « × 3 » usa la NPU de un Snapdragon.

## Comprobar un cambio

```sh
bash tools/verify.sh
```

Este comando comprueba los encabezados de licencia, la ausencia de secretos, la API pública, la biblioteca
de shaders, el formato, los análisis, las pruebas y la aplicación Android, hasta el APK. Se necesita:

- Rust con los destinos `aarch64-linux-android` y `x86_64-pc-windows-msvc`, y
  `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER` apuntando al clang del NDK de Android;
- un JDK 21, Python 3 y `ANDROID_HOME` apuntando al SDK de Android.

## Licencia

El código original de DirectEC se rige por la GNU GPL versión 3 únicamente (GPL-3.0-only), excepto DirectEC Cores, Direct Shader Delivery y sus archivos específicos. Estos elementos propietarios no se pueden modificar ni redistribuir sin autorización previa por escrito, salvo disposición legal imperativa. Consulta [LICENSE.scope](LICENSE.scope), [LICENSE](LICENSE) y [LICENSE.proprietary](LICENSE.proprietary). SpetNaz971 autoriza instalar y usar los motores del APK oficial con fines personales no comerciales. Los derechos GPL se mantienen. Se permiten las modificaciones para uso propio y la ingeniería inversa para depurarlas en la medida exigida por la LGPL, incluida la sustitución de bibliotecas compatibles.

[Third-party notices](THIRD_PARTY_NOTICES.md)
