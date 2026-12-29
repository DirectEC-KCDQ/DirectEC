<p align="center"><a href="README.md">Français</a> · <a href="README.es.md">Español</a> · <b>Português</b> · <a href="README.ru.md">Русский</a></p>

<picture>
  <source media="(max-width: 640px)" srcset="brand/banner-tall.webp">
  <img src="brand/banner-wide.webp" width="100%" alt="DirectEC. Seus jogos de PC, na sua mão: Windows no Android, sem root, sem conta, sem rastreadores.">
</picture>

<h1 align="center">Direct’EC</h1>
<p align="center"><strong>Seus jogos de PC no Android, sem root.</strong><br>Uma biblioteca, perfis por jogo e diagnóstico integrado.</p>
<p align="center">
  <img alt="Versão 3.1.3" src="https://img.shields.io/badge/Direct'EC-3.1.3-2563eb?style=for-the-badge">
  <img alt="Recomenda-se Android 14 ou superior" src="https://img.shields.io/badge/Android-14%2B-15803d?style=for-the-badge">
  <img alt="ARM64" src="https://img.shields.io/badge/CPU-ARM64-6d28d9?style=for-the-badge">
  <img alt="Sem root" src="https://img.shields.io/badge/Root-Dispensado-0f766e?style=for-the-badge">
</p>

<p align="center"><a href="#debut">Primeiros passos</a> · <a href="#editions">APK</a> · <a href="#moteurs">Motores</a> · <a href="#materiel">Requisitos</a> · <a href="#droits">Licenças e créditos</a></p>

---

<a id="debut"></a>
## 🧭 Primeiros passos

**O Direct’EC dá continuidade ao [GameHubLite Plus](https://github.com/Spetnaz971/GameHubLite-Plus).**

**O Direct’EC é o projeto [original](docs/ORIGINE.md) de SpetNaz971.** A ideia é reunir no mesmo aplicativo o **Direct’EC Cores** (Nano Engine e Pico Engine), o **Direct Shader Delivery** e o **Direct’Doctor**. O GitHub registra a criação do repositório em **18 de dezembro de 2026 às 18:28:38 UTC**.

O Direct’EC combina uma camada de execução ARM64EC com um compositor que exibe os quadros do jogo diretamente no Android.

1. Escolha a edição **Original** para uma instalação padrão. Confira a assinatura e a soma de verificação do APK antes de instalá-lo.
2. Abra **Componentes** para instalar as camadas de compatibilidade necessárias. Você também pode importar um arquivo local compatível. Os downloads privados exigem acesso ao repositório de componentes.
3. Adicione um jogo que você possui, inicie-o com o perfil padrão e consulte o **Direct’Doctor** em caso de falha.

> [!IMPORTANT]
> O APK não inclui o Windows nem jogos. Os drivers e componentes baixados têm seus próprios termos de uso. Faça backup dos seus dados antes de atualizar. Confira as regras das distribuidoras antes de jogar online.

<a id="editions"></a>
## 📦 Edições para Android

Consulte as [notas da versão e os arquivos de código-fonte](https://github.com/DirectEC-KCDQ/DirectEC/releases/tag/v3.1.3) e compare o SHA-256 do arquivo baixado com as [somas de verificação da versão 3.1.3](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/SHA256SUMS.txt).

| Edição | Identificador do Android | Uso |
| --- | --- | --- |
| [**Original**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-Original.apk) | `com.direct.EC` | Instalação padrão e atualizações do Direct’EC |
| [**REDMAGIC**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-REDMAGIC.apk) | `com.miHoYo.Yuanshen` | Variante de compatibilidade para testes em um dispositivo dedicado |
| [**AnTuTu**](https://github.com/DirectEC-KCDQ/DirectEC/releases/download/v3.1.3/DirectEC-3.1.3-AnTuTu.apk) | `com.antutu.ABenchMark` | Variante de compatibilidade para testes em um dispositivo dedicado |

> [!WARNING]
> As duas variantes usam identificadores também utilizados por aplicativos de terceiros. Elas não têm vínculo com as respectivas empresas nem se destinam a substituir seus aplicativos. Em caso de conflito, escolha a edição Original. Não desinstale um aplicativo existente para forçar a instalação. Cada identificador tem seus próprios dados e atualizações.

<a id="moteurs"></a>
## ⚙️ Da inicialização à imagem na tela

| Recurso | Função |
| --- | --- |
| 🧠 [Direct’EC Cores](docs/adr/0010-directec-cores.md) | O Nano monitora o tempo de processamento durante o jogo. O Pico ajusta a taxa de quadros e a carga gráfica da sessão. |
| 🎨 [Direct Shader Delivery](docs/DSD.md) | Registra os pipelines gráficos utilizados e prepara os shaders compatíveis antes da próxima partida. |
| 🎞️ Opti’FrameGen | Gera quadros intermediários de acordo com o hardware e o perfil selecionado. |
| 🩺 Direct’Doctor | Analisa os registros de inicialização e ajuda a identificar a causa de falhas. |
| 🔒 [Privacidade](docs/adr/0004-nothing-about-the-player-leaves-the-phone.md) | Não é preciso ter uma conta do Direct’EC. As lojas podem exigir autenticação própria. |

<a id="materiel"></a>
## 📱 Requisitos e compatibilidade

O projeto está em desenvolvimento. *Devil May Cry 4 Special Edition* foi iniciado em um REDMAGIC 11 Pro. O [registro de testes](docs/STATUS.md) distingue os resultados obtidos em celulares, em testes automatizados e em testes de bancada.

<details open>
<summary><strong>Referências de hardware para jogar</strong></summary>

| | Mínimo | Recomendado |
| :--- | :--- | :--- |
| Android | 14 | 15 |
| Snapdragon | 870 (Adreno 650) | 8 Gen 3 (Adreno 750) |
| Dimensity | 8100 (Mali-G610 MC6) | 9300 (Immortalis-G720 MC12) |
| Exynos | 2100 (Mali-G78 MP14) | 2500 (Xclipse 950) |
| Memória | 12 GB LPDDR5 | 16 GB LPDDR5X |
| Armazenamento | UFS 3.1 | UFS 4.0 |
| Resfriamento | Ventoinha externa de 20 W | Ventoinha externa de 30 W com placa térmica |

Esses valores são referências aproximadas. O modelo testado usa um Snapdragon 8 Elite Gen 5. Os valores para Dimensity e Exynos ainda precisam ser validados em aparelhos reais. Os drivers Turnip são destinados às GPUs Adreno. Para instalar o APK, é necessário ter pelo menos o Android 12 (API 31). Para jogar, recomenda-se o Android 14 ou superior.

</details>

<a id="droits"></a>
## 📜 Propriedade intelectual, créditos e aviso legal

<details open>
<summary><strong>1. Direitos autorais e licença do Direct’EC</strong></summary>

**Copyright © 2026 [SpetNaz971](https://github.com/Spetnaz971).**

SpetNaz971 mantém os direitos autorais sobre suas contribuições originais para o GameHubLite Plus e o Direct’EC, incluindo as implementações, os scripts e os algoritmos que escreveu para o **GHLP Cores** (Nano e Pico), o **Direct’EC Cores** e o **Direct Shader Delivery**.

**Todos os direitos reservados sobre o Direct’EC Cores e o Direct Shader Delivery.** Esses dois módulos e seus arquivos específicos permanecem sob [licença proprietária](LICENSE.proprietary). Ressalvados os direitos assegurados por lei, os termos de hospedagem e as permissões exigidas pela LGPL, a extração, a engenharia reversa, a modificação, a reprodução, a redistribuição e a reutilização pública ou comercial desse material exigem autorização prévia e por escrito de SpetNaz971.

**Sobre [The412Banner/DirectGames](https://github.com/The412Banner/DirectGames)** — SpetNaz971 considera esse projeto um fork não declarado do Direct’EC e afirma que não lhe concedeu autorização específica para reutilizar ou modificar o **Direct’EC Cores**, o **Direct’Doctor** ou o **Direct Shader Delivery**.

**APK oficial** — SpetNaz971 exerce seus direitos sobre as próprias contribuições sob um regime distinto para distribuir o aplicativo completo. Os direitos sobre o código livre permanecem inalterados. Essa distinção não autoriza terceiros a distribuir os motores reservados. Consulte as [condições de distribuição](docs/DISTRIBUTION.md).

**Parte livre do Direct’EC** — O restante do código-fonte original é distribuído sob a [GNU GPL, exclusivamente na versão 3](LICENSE) (`GPL-3.0-only`). A [lista de arquivos reservados](LICENSE.scope) delimita os dois regimes. O código de terceiros, incluindo bibliotecas integradas e componentes baixados, mantém suas licenças de origem e os avisos de autoria. Essa decisão não altera a licença de versões anteriores do GameHubLite Plus.

Você pode usar, estudar, modificar e copiar o código abrangido, inclusive para fins comerciais. Ao redistribuir uma versão modificada, mantenha os avisos obrigatórios, indique as alterações e suas datas e distribua todo o material abrangido sob a mesma licença. Se distribuir um binário que contenha apenas componentes GPL, disponibilize o código-fonte correspondente e os scripts necessários para compilá-lo e instalá-lo, conforme o artigo 6 da GPLv3.

As contribuições para a parte livre são aceitas sob `GPL-3.0-only`. Para incluí-las no APK oficial, são necessários direitos adicionais quando a GPL por si só não permitir essa inclusão. Informe a origem e a licença de toda contribuição de terceiros.

</details>

<details>
<summary><strong>2. Origens, créditos e componentes de terceiros</strong></summary>

O Direct’EC é um projeto gratuito e sem fins lucrativos. SpetNaz971 não recebe nenhuma receita do projeto. Essa escolha não limita os direitos de outros distribuidores.

- **Origens** — O Direct’EC dá continuidade ao [GameHubLite Plus](https://github.com/Spetnaz971/GameHubLite-Plus), que por sua vez surgiu do [GameHub Lite](https://github.com/Producdevity/gamehub-lite). Os controladores Java `WineAdpfController` e `ThermalController` antecederam o desenvolvimento do [Direct’EC Cores](directec-core/cores/src/lib.rs) em Rust e Zig.
- **Integração com a Epic** — As pesquisas e a implementação da [equipe do GameNative](https://github.com/utkarshdalal/GameNative) serviram de base para a loja, a autenticação, os downloads e a sincronização da biblioteca no GameHubLite Plus.
- **Gerenciador de componentes** — A técnica do [Bannerhub-ReVanced](https://github.com/The412Banner/bannerhub-revanced) inspirou o gerenciador do GameHubLite Plus.
- **Compatibilidade com BCN** — Agradecemos ao engenheiro [Lee Gao](https://github.com/leegao/bionic-vulkan-wrapper/) por suas pesquisas sobre texturas compactadas.
- **FSR 4.1.2 Lite e FSR 3.1** — Agradecemos a [Omer Michaelis](https://github.com/michaelisomer-cyber/Winlator-NeuralScale) pelas pesquisas sobre ampliação de imagens. Os componentes FidelityFX continuam sujeitos às licenças da AMD.
- **Exibição e desempenho** — SpetNaz971 se baseou na documentação do Android sobre [SurfaceFlinger](https://source.android.com/docs/core/graphics/surfaceflinger-windowmanager?hl=fr) e [ADPF](https://developer.android.com/games/optimize/adpf?hl=fr).
- **Relação técnica com o DisplayX** — O Direct’EC e o [DisplayX de Pipetto-crypto](https://github.com/Pipetto-crypto/DisplayX) tratam da mesma questão técnica, a apresentação direta de imagens no Android. SpetNaz971 afirma que nunca consultou o código do DisplayX. A semelhança não implica que uma implementação derive da outra.
- **Direct Shader Delivery** — SpetNaz971 se inspirou no conceito Advanced Shader Delivery da Microsoft para desenvolver sua própria implementação.
- **Direct’Doctor** — SpetNaz971 atribui a ideia inicial a [zaxalsnhddjd-star](https://github.com/zaxalsnhddjd-star) após as [conversas sobre o GameHub Lite](https://github.com/Producdevity/gamehub-lite/issues/140) voltadas ao GameHubLite Plus. A discussão trata de uma extensão do Gemini para códigos de jogos e tradução. SpetNaz971 desenvolveu a ferramenta de diagnóstico.
- **Emulação e drivers** — Os direitos sobre [Wine](https://github.com/wine-mirror/wine), [Proton](https://github.com/ValveSoftware/Proton), [DXVK](https://github.com/doitsujin/dxvk), [VKD3D-Proton](https://github.com/HansKristian-Work/vkd3d-proton), [Box64](https://github.com/ptitSeb/box64), [FEXCore](https://github.com/FEX-Emu/FEX) e os drivers de GPU de terceiros pertencem aos respectivos titulares. As licenças de origem continuam em vigor.

Consulte os [avisos e as licenças de terceiros](THIRD_PARTY_NOTICES.md) e os [textos das licenças](licenses/).

</details>

<details>
<summary><strong>3. Aviso legal e garantias</strong></summary>

O Direct’EC é fornecido no estado em que se encontra, sem garantias, nos limites dos artigos 15 e 16 da GPLv3 e da legislação aplicável. Faça backup dos seus dados e confira os termos de uso dos jogos e serviços. As marcas citadas pertencem aos respectivos titulares. A menção dessas marcas não implica apoio ao projeto.

Pedimos que evite a coleta automatizada do conteúdo do repositório e seu uso no treinamento de modelos de IA. Esse pedido é facultativo e não constitui uma condição da licença.

</details>
