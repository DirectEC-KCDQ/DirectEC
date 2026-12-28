<p align="center"><a href="README.md">Français</a> · <a href="README.es.md">Español</a> · <b>Português</b> · <a href="README.ru.md">Русский</a></p>

<picture>
  <source media="(max-width: 640px)" srcset="brand/banner-tall.webp">
  <img src="brand/banner-wide.webp" width="100%" alt="DirectEC. Seus jogos de PC, na sua mão: Windows no Android, sem root, sem conta, sem rastreadores.">
</picture>

# DirectEC

Camada de execução ARM64EC e compositor sem cópias para Android, sem root.

O DirectEC está em construção. Um primeiro jogo comercial, Devil May Cry 4 Special Edition, roda
em um Redmagic 11 Pro. O que existe, como foi verificado e o que falta está em
[docs/STATUS.md](docs/STATUS.md). As decisões de projeto estão em [docs/adr](docs/adr), a API pública
em [docs/API.md](docs/API.md) e o logotipo com suas regras em [brand](brand). Esses documentos técnicos
estão em inglês.

Sem conta, sem telemetria, sem rastreadores: veja
[ADR 4](docs/adr/0004-nothing-about-the-player-leaves-the-phone.md).

## Requisitos

| | Mínimo | Recomendado |
| :--- | :--- | :--- |
| Android | 14 | 15 |
| Snapdragon | 870 (Adreno 650) | 8 Gen 3 (Adreno 750) |
| Dimensity | 8100 (Mali-G610 MC6) | 9300 (Immortalis-G720 MC12) |
| Exynos | 2100 (Mali-G78 MP14) | 2500 (Xclipse 950) |
| Memória | 12 GB LPDDR5 | 16 GB LPDDR5X |
| Armazenamento | UFS 3.1 | UFS 4.0 |
| Refrigeração | cooler externo de 20 W | cooler externo de 30 W, com placa térmica |

Abaixo do mínimo, o celular pode superaquecer. O DirectEC só foi medido em um Snapdragon 8 Elite
Gen 5. Os Dimensity e Exynos indicados são os mais próximos nos testes de velocidade públicos:
o DirectEC nunca foi testado neles, e seus drivers Turnip são apenas para Adreno.

O Opti'FrameGen gera imagens em todos esses celulares com « × 2 »; « × 3 » usa a NPU de um Snapdragon.

## Verificar uma alteração

```sh
bash tools/verify.sh
```

Este comando verifica os cabeçalhos de licença, a ausência de segredos, a API pública, a biblioteca
de shaders, a formatação, as análises, os testes e o aplicativo Android, até o APK. É preciso ter:

- Rust com os alvos `aarch64-linux-android` e `x86_64-pc-windows-msvc`, e
  `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER` apontando para o clang do NDK do Android;
- um JDK 21, Python 3 e `ANDROID_HOME` apontando para o SDK do Android.

## Licença

O código original do DirectEC segue a GNU GPL versão 3 apenas (GPL-3.0-only), exceto DirectEC Cores, Direct Shader Delivery e seus arquivos específicos. Esses componentes proprietários não podem ser modificados nem redistribuídos sem autorização prévia por escrito, respeitada a legislação obrigatória. Consulte [LICENSE.scope](LICENSE.scope), [LICENSE](LICENSE) e [LICENSE.proprietary](LICENSE.proprietary). SpetNaz971 permite instalar e usar os motores do APK oficial para fins pessoais não comerciais. Os direitos da GPL permanecem intactos. A LGPL permite, na medida exigida, alterações para uso próprio e engenharia reversa para depurá-las, inclusive a substituição de bibliotecas compatíveis.

[Third-party notices](THIRD_PARTY_NOTICES.md)
