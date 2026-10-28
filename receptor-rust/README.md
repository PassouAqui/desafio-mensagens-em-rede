# Receptor UDP broadcast (Rust) — com interface de terminal

Receptor do desafio: escuta mensagens UDP enviadas em **broadcast** (o desafio
usa a porta **80**), mostra um **painel em tempo real** agrupado por IP de
origem e grava um CSV. Não envia nada — isso é papel do emissor.

## Organização (workspace)

O projeto é um *workspace* Cargo, separando a lógica da interface (inspirado na
organização em `crates/` do projeto [ai-memory](https://github.com/akitaonrails/ai-memory)):

```
receptor-rust/
├── Cargo.toml                      # workspace: membros, deps e metadados comuns
└── crates/
    ├── receptor-core/              # LÓGICA (biblioteca, sem interface)
    │   └── src/
    │       ├── config.rs           # o que capturar / onde salvar
    │       ├── captura.rs          # socket UDP (socket2) + laço de recebimento
    │       ├── mensagem.rs         # payload original, interpretação e alertas
    │       ├── sessao.rs           # agrupamento por IP e payload, grupos, sugestões, dossiê
    │       ├── similaridade.rs     # frases parecidas entre IPs (TF-IDF + cosseno)
    │       ├── hostname.rs         # nome da máquina de cada IP (NetBIOS, mDNS, DNS)
    │       ├── armazenamento.rs    # gravação em CSV
    │       ├── formato.rs          # hexdump e JSON formatado
    │       ├── dossie.rs           # dossiê em PDF
    │       └── tempo.rs            # horário local sem dependências
    ├── receptor-tui/               # INTERFACE de terminal (binário "receptor")
    │   └── src/                    # main, app (estado/teclas), ui, ui_avancado, tema
    └── receptor-gui/               # INTERFACE gráfica (Tauri)
        ├── src/                    # janela em React + TypeScript
        └── src-tauri/              # backend Rust: comandos e eventos da janela
```

Por que separar: a lógica (`receptor-core`) pode ser testada sozinha (`cargo test
-p receptor-core`) e é a mesma nas duas interfaces. Mudou o core, as duas usam a
mudança sem alterar nada nelas; a TUI e a GUI só cuidam de mostrar.

## Interface gráfica (Tauri)

A mesma captura numa janela: três colunas (IPs → mensagens → detalhe com as
abas Texto, Hex, JSON, Alertas, Info e Parecidos), gráficos de CPU, memória e
tráfego, e os mesmos atalhos da TUI (`Tab`, `↑↓`, `1`–`6`, `Enter` para nomear,
`s` para juntar a sugestão, `d` para o dossiê). Ao **parar**, os dados continuam na tela para navegar e gerar o dossiê.
Caminho de saída relativo vai para **Documentos/Receptor**.

Para rodar a partir do código (precisa de Node 22+ e Rust):

```bash
cd crates/receptor-gui
npm install
npm run tauri dev
```

No Linux, instale antes as bibliotecas do WebView:
`sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev`.
Portas abaixo de 1024 (como a 80) podem exigir administrador; para testar, use
uma porta alta, como 9090.

`cargo build` na raiz compila só a TUI (o binário das releases); a GUI é
compilada pelo `npm run tauri ...`.

## Baixar pronto (sem instalar Rust)

As releases são automáticas (release-please): commits `feat:`/`fix:` na `main`
geram um PR de release; ao fazer merge dele, sai a tag + os binários na aba
**Releases**.

Cada release traz as duas interfaces:

| | Terminal (TUI) | Janela (GUI) |
|---|---|---|
| **Windows** | `receptor-vX.Y.Z-windows.exe` | `receptor-gui-vX.Y.Z-windows-x64-setup.exe` (ou `.msi`) |
| **macOS** | `receptor-vX.Y.Z-macos` (Apple Silicon) | `receptor-gui-vX.Y.Z-macos-universal.dmg` (Intel e Apple Silicon) |
| **Linux** | `receptor-vX.Y.Z-linux` | `receptor-gui-vX.Y.Z-linux-x86_64.deb`, `.AppImage` ou `.rpm` |

A página de cada release começa com a tabela **"Qual baixar?"**, com os links.

Qual instalador da GUI escolher:

- **Windows:** o `-setup.exe` é o instalador comum (pode instalar só para o seu
  usuário, sem administrador); o `.msi` é para instalar em massa/sem interação.
- **Linux:** o `.deb` (Ubuntu/Debian, `sudo apt install ./arquivo.deb`) entra no
  menu e usa as bibliotecas do sistema; o `.AppImage` é portátil (não instala
  nada, por isso é maior); o `.rpm` é para Fedora/RHEL.

**TUI:** no Mac/Linux, dê permissão de execução: `chmod +x receptor-vX.Y.Z-macos`.
No macOS, se baixou pelo navegador, libere a quarentena uma vez
(`xattr -d com.apple.quarantine receptor-vX.Y.Z-macos`) ou use
**Ajustes → Privacidade e Segurança → Abrir Mesmo Assim**. O binário da TUI para
macOS é para Apple Silicon (M1 a M4); Macs Intel ainda não têm TUI, use a GUI.

**GUI:** os instaladores não têm assinatura digital, então o sistema avisa na
primeira vez:

- **macOS** ("o app está danificado" ou "não pode ser aberto"): arraste o
  Receptor para Aplicativos e rode uma vez
  `xattr -cr /Applications/Receptor.app`; ou clique com o botão direito no app →
  **Abrir** → **Abrir**.
- **Windows** (SmartScreen): **Mais informações** → **Executar assim mesmo**.
- **Linux (AppImage)**: `chmod +x receptor-gui-*.AppImage` e execute. Se não
  abrir, falta o `libfuse2` (`sudo apt install libfuse2t64` no Ubuntu 24.04,
  `libfuse2` no 22.04); sem poder instalar, rode com `--appimage-extract-and-run`.
  No Linux, a porta 80 exige root; para a GUI, prefira o `.deb` e rode com
  `sudo receptor-gui`, ou teste com uma porta alta.

> No dia do desafio, a TUI é a opção mais garantida: um arquivo só, roda em
> qualquer terminal (inclusive por SSH) e com `sudo` sem complicação.

## Compilar você mesmo

Com o Rust instalado (`rustup`, de https://rustup.rs), dentro de `receptor-rust/`:

```bash
cargo build --release
```

O binário fica em `target/release/receptor` (ou `receptor.exe` no Windows).

## Rodar

A porta 80 é privilegiada, então precisa de administrador:

```bash
# Linux / Mac
sudo ./target/release/receptor
# Windows: abra o PowerShell como administrador e rode o .exe
```

Abre a **tela de configuração**:

- **Modo** (primeiro campo): **Receptor (capturar)** — o modo da atividade,
  padrão — ou **Emissor de teste (enviar)**. Troque com **←/→**.
- **↑/↓ ou Tab** move entre os campos; **digite** para editar.
- No modo **Receptor**: Porta (padrão 80), Arquivo de saída (CSV), Filtro de IP
  (vazio = todos).
- No modo **Emissor de teste**: Porta, Endereço (broadcast) e Intervalo (s).
- **Enter** inicia; **Esc** sai.

### Tela de captura (duas colunas, tempo real)

- **Esquerda:** lista de IPs. **↑/↓** seleciona. Embaixo de cada IP: o
  **hostname** da máquina (quando ela responde), as **mensagens no último
  minuto** e `≈ <ip>` se ele parece ser do mesmo grupo que outro IP.
- **Direita:** frases do IP selecionado. **PgUp/PgDn** rola. Se houver
  sugestão, a primeira linha diz com qual IP ele parece e por quê.
- **Enter:** dá um nome de grupo ao IP (o que você deduziu). Ele ganha um ✓ e o
  nome, e isso é salvo em `<saída>_identificacoes.csv`. **IPs com o mesmo nome
  são um grupo só** (um grupo pode mandar de várias máquinas); "banco master" e
  "Banco Master" contam como o mesmo nome.
- **s:** aceita a sugestão mais forte do IP selecionado: se um dos dois IPs já
  tem nome, o outro recebe o mesmo; se nenhum tem, pede um nome para os dois.
- **d:** gera um **dossiê em PDF** (`<saída>_dossie.pdf`) com o resumo da
  captura: uma seção por grupo (com todos os IPs e hostnames dele e as frases
  somadas), uma por IP sem nome, e as sugestões ainda não conferidas.
- **v:** alterna para o **modo avançado** (abaixo).
- **Esc:** volta para a configuração.

O rodapé mostra os atalhos, a última mensagem de status e a versão do receptor.

### Modo avançado (tecla `v`)

Três colunas, como num app de e-mail, mais gráficos dos últimos 2 minutos:

```
 Receptor v1.0.0  porta 80  capturando 00:12:31  103 msgs · 2 IPs · 11 com alerta  ● REC
╭ IPs ──────────╮╭ Mensagens · 192.168.0.183 ─╮╭ Mensagem 1/13 · 192.168.0.183 ────────╮
│> 127.0.0.1    ││> 18:33:44.328 x1  ! H1 bom ││ 1 Texto  2 Hex  3 JSON  4 Alertas 5 Info│
│  192.168.0.183││  18:33:44.633 x1  ! H2 vis ││ {                                       │
│               ││  ...                       ││   "frase": "H1 bom dia",                │
╰───────────────╯╰────────────────────────────╯│   "pista": "SENHA=1234"                 │
╭ cpu ─╮╭ memória ─╮╭ rx msg/s · bytes/s ─╮╭ captura ╮
 Tab coluna  ↑↓ navegar  ←→/1-5 aba  PgUp/PgDn rolar  Enter nomear IP  d dossiê  v1.0.0
```

- **Tab / Shift+Tab:** passa entre IPs → Mensagens → Detalhe.
- **↑/↓:** anda na coluna em foco (no Detalhe, rola o conteúdo).
- **←/→ ou 1–6:** troca a aba do detalhe:
  - **Texto:** a frase interpretada.
  - **Hex:** os bytes exatos (deslocamento, hex e ASCII), igual à coluna
    `payload_hex` do CSV.
  - **JSON:** o JSON inteiro indentado, inclusive campos que a frase não mostra.
  - **Alertas:** cada alerta com a explicação do que foi visto.
  - **Info:** origem (IP:porta), tamanho, quantas vezes chegou, primeira e
    última chegada e os últimos horários (com milissegundos).
  - **Parecidos:** do IP (não da mensagem): hostname e por onde foi achado,
    mensagens/min, grupo e os IPs que parecem ser do mesmo grupo, com cada par
    de frases parecidas e a similaridade (a evidência para mostrar ao professor).
- **Gráficos:** CPU e memória do receptor e o tráfego recebido na porta
  (mensagens/s e bytes/s).

As cores usam só as 16 cores ANSI, que funcionam em qualquer terminal e seguem
o tema (claro/escuro) dele.

Frases em formato não reconhecido aparecem em vermelho, marcadas para inspeção.

O cabeçalho mostra também um painel de **recursos** (CPU/memória do sistema e do
próprio receptor) e o **caminho absoluto** onde os CSVs estão sendo gravados.

## Onde e quando os CSVs são salvos

- **Quando:** o CSV principal é gravado **a cada mensagem recebida** (na hora,
  com flush — não se perde nada se fechar). O CSV de identificações é reescrito
  a cada vez que você nomeia um grupo.
- **Onde:** no caminho do campo "Arquivo de saída", que é **relativo à pasta de
  onde você rodou** o programa (atenção: com `sudo` a pasta pode ser diferente).
  A tela de captura mostra o **caminho absoluto** exato, para não restar dúvida.
- As identificações vão em `<saída>_identificacoes.csv`, na mesma pasta, com as
  colunas `ip;grupo_identificado;hostname` (uma linha por IP nomeado).

## Grupos com vários IPs: hostname e sugestões

Um grupo pode mandar de mais de uma máquina (IPs e hostnames diferentes), e um
IP pode mandar várias mensagens por minuto. Por isso a lista é por IP, mas a
identificação é por **grupo** (o nome), e o receptor ajuda a juntar:

- **Hostname:** para cada IP novo, o receptor pergunta o nome da máquina, em
  segundo plano, por **NetBIOS** (UDP 137, Windows), **mDNS** (UDP 5353,
  macOS/Linux) e **DNS reverso** (o que o roteador registrou), os mesmos dados
  que o Wireshark mostra. Quem tem firewall pode não responder. Para testar à
  parte: `cargo run --example hostname -- 192.168.0.10`.
- **Frases parecidas:** cada frase vira um vetor TF-IDF das palavras
  normalizadas (minúsculas, sem acento, sem pontuação) e é comparada pelo
  cosseno. A **ordem das palavras, os acentos e maiúsculas não importam**, e
  palavras que aparecem em muitas frases ("de", "que", "bom dia") pesam pouco,
  para dois grupos diferentes não serem confundidos por elas. Duas frases com
  similaridade de 80% ou mais contam como a mesma.
- **Sugestão:** dois IPs com frases parecidas, ou com o mesmo hostname, viram
  uma sugestão (`≈`). Você decide: `s` junta, ou nomeie com `Enter`.

## Testar em casa (sem o switch do laboratório)

Como é **UDP broadcast**, funciona na sua rede doméstica normal. O **emissor de
teste** está embutido no mesmo programa (é um modo), então basta **abrir duas
janelas do receptor**:

1. **Janela 1 — receptor:** deixe no modo **Receptor**, troque a porta para
   `9090` (porta alta, sem sudo) e Enter.
2. **Janela 2 — emissor de teste:** no campo **Modo**, use **←/→** para
   **Emissor de teste**, porta `9090`, e Enter. Ele começa a transmitir frases.

Pontos importantes:

- **Numa máquina só:** se as frases não aparecerem com o endereço de broadcast,
  troque o endereço do emissor para `127.0.0.1`.
- **Em duas máquinas na mesma Wi-Fi:** rode uma como receptor e a outra como
  emissor, com o endereço `255.255.255.255` (ou o broadcast da sua rede, ex.:
  `192.168.0.255`). Assim você simula o cenário real do desafio.

> O emissor de teste serve só para brincar em casa. O emissor real do desafio é
> feito à parte.

## O que ele faz com a mensagem

Regra: **guardar o original, mostrar o interpretado, sinalizar o suspeito.**
Nenhuma mensagem é descartada, nem as vazias ou só com espaços.

- **O original fica sempre salvo:** a coluna `payload_hex` do CSV traz os bytes
  exatos do datagrama, e `tamanho_bytes`, o tamanho. O que a interpretação não
  mostra continua lá.
- Texto puro → mostra a frase inteira (`frase`), sem cortar espaços.
- JSON com chave conhecida (`frase`, `mensagem`, `message`, `texto`, `text`) no
  nível de cima → mostra o valor (`frase`), já decodificando escapes como `\u00ea`.
- Qualquer outro formato (inclusive JSON inválido ou aninhado) → mostra o
  conteúdo bruto (`bruto`).
- Caracteres de controle (ex.: sequências ANSI com ESC) e invisíveis (largura
  zero, bidi) viram marcas visíveis como `\x1b` e `\u{200b}`, para não afetarem
  o terminal nem passarem despercebidos.
- Horário com milissegundos, para dar para analisar o intervalo entre pacotes.

### Alertas

Quando algo pode estar escondido, a frase ganha `[ALERTA: ...]` em amarelo no
painel, no dossiê e na coluna `alertas` do CSV:

| Alerta | O que significa |
|---|---|
| `json-campos-extras(...)` | O JSON tem outros campos além da frase mostrada |
| `json-varias-chaves(...)` | Mais de uma chave de frase; só a primeira é mostrada |
| `espacos-nas-pontas` | Espaços ou tabs no começo/fim (podem codificar bits) |
| `so-espacos` / `vazia` | Mensagem só com espaços, ou sem nenhum byte |
| `invisiveis` | Largura zero, bidi (inverte o texto exibido), BOM... |
| `controle` | ESC, BEL e outros caracteres de controle |
| `alfabetos-misturados` | Palavra com letras latinas e cirílicas/gregas (homóglifos) |
| `utf8-invalido` | Bytes fora do UTF-8 (aparecem como `�`; o original está no hex) |
| `parece-codificado` | Trecho longo com cara de base64 ou hexadecimal |

O receptor só vê o conteúdo que chega na porta escolhida. Mensagens em outras
portas ou protocolos e campos do cabeçalho IP ficam de fora; para isso, rode o
Wireshark em paralelo.
