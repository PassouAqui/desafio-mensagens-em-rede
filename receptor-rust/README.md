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
    │       ├── lib.rs              # junta os módulos
    │       ├── config.rs           # o que capturar / onde salvar
    │       ├── mensagem.rs          # tipo Mensagem + extração da frase
    │       ├── captura.rs           # socket UDP (socket2) + laço de recebimento
    │       ├── armazenamento.rs     # gravação em CSV
    │       └── tempo.rs             # horário local sem dependências
    └── receptor-tui/               # INTERFACE (binário "receptor")
        └── src/
            ├── main.rs             # terminal + laço principal (ratatui/crossterm)
            ├── app.rs              # estado e reação às teclas
            └── ui.rs               # desenho das telas
```

Por que separar: a lógica (`receptor-core`) pode ser testada sozinha (`cargo test
-p receptor-core`) e reusada por outra interface no futuro; a TUI
(`receptor-tui`) só cuida de desenhar e ler teclas.

## Baixar pronto (sem instalar Rust)

O workflow `.github/workflows/release-receptor.yml` compila para Windows, Mac e
Linux e publica na aba **Releases**. Para gerar uma versão:

```bash
git tag v0.3.0
git push origin v0.3.0
```

Depois, cada pessoa baixa o binário do seu sistema em **Releases**
(`receptor-windows.exe`, `receptor-macos`, `receptor-linux`). No Mac/Linux:
`chmod +x receptor-macos`.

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

- **↑/↓ ou Tab** move entre os campos; **digite** para editar.
- **Porta** — padrão 80.
- **Arquivo de saída (CSV)** — onde salvar.
- **Filtro de IP** — vazio = todos; preencha para capturar só um IP.
- **Enter** inicia; **Esc** sai.

### Tela de captura (duas colunas, tempo real)

- **Esquerda:** lista de grupos (IPs). **↑/↓** seleciona.
- **Direita:** frases do grupo selecionado. **PgUp/PgDn** rola.
- **Enter:** dá um nome ao grupo (o que você deduziu). Ele ganha um ✓ e o nome,
  e isso é salvo em `<saída>_identificacoes.csv`. É o seu painel de identificação.
- **i:** liga/desliga ícones Nerd Font (desligado usa símbolos simples que
  funcionam em qualquer terminal).
- **Esc:** volta para a configuração.

Frases em formato não reconhecido aparecem em vermelho, marcadas para inspeção.

### Testar sem sudo

Rode numa porta alta e mande pacotes de teste para ela:

```bash
cargo run --release           # na tela, troque a porta para 8080
```

## O que ele faz com a mensagem

- Texto puro → mostra a frase (`frase`).
- JSON com chave conhecida (`frase`, `mensagem`, `message`, `texto`, `text`) →
  extrai o valor (`frase`).
- Qualquer outro formato → mostra o conteúdo bruto (`bruto`); nada é descartado.
