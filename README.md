# Desafio de mensagens em rede — receptor

Ferramenta do desafio de **Criptografia e comunicação UDP Broadcast**: um
**receptor** que captura as mensagens UDP transmitidas em broadcast pelos grupos,
mostra tudo em tempo real numa interface de terminal (TUI), agrupa por IP de
origem, deixa identificar cada grupo e gera um **dossiê em PDF** ao final.

> O app em si fica em [`receptor-rust/`](receptor-rust/README.md) (como usar,
> instalar e testar). **Este README documenta o fluxo de desenvolvimento:**
> versionamento, tags, releases automáticas, CI e Dependabot.

## Estrutura do repositório

```
.
├── receptor-rust/            # o app em Rust (workspace)
│   ├── crates/receptor-core/ #   lógica (captura, emissor de teste, dossiê, ...)
│   └── crates/receptor-tui/  #   interface de terminal (binário "receptor")
├── .github/
│   ├── workflows/ci.yml      # CI + release (um workflow só)
│   └── dependabot.yml        # atualização automática de dependências
├── release-please-config.json        # config do release-please
├── .release-please-manifest.json      # versão atual rastreada
├── CHANGELOG.md              # gerado automaticamente a cada release
└── Guia_Desafio_Criptografia_HTTP.pdf # enunciado da atividade
```

## Versionamento (SemVer)

Usamos [Versionamento Semântico](https://semver.org): **`MAJOR.MINOR.PATCH`**.

| Parte | Quando sobe | Exemplo |
|---|---|---|
| **PATCH** | correção de bug | `0.8.0 → 0.8.1` |
| **MINOR** | recurso novo (compatível) | `0.8.0 → 0.9.0` |
| **MAJOR** | mudança que quebra compatibilidade | `0.8.0 → 1.0.0` |

A versão fica em **um lugar só**: `[workspace.package].version` no
`receptor-rust/Cargo.toml`. Ninguém edita na mão — o release-please cuida disso.

## Commits no padrão Conventional Commits

A mensagem de cada commit começa com um **prefixo** que diz o tipo da mudança.
É isso que o release-please lê para decidir a próxima versão.

| Prefixo | O que é | Efeito na versão |
|---|---|---|
| `feat:` | recurso novo | sobe **MINOR** |
| `fix:` | correção de bug | sobe **PATCH** |
| `feat!:` ou `BREAKING CHANGE:` | quebra compatibilidade | sobe **MAJOR** |
| `chore:` `docs:` `ci:` `refactor:` `test:` | manutenção | **não** lança versão |

Exemplos reais do projeto:
- `feat: adiciona painel de CPU e memoria na TUI` → virou a `v0.4.0`
- `fix: icones por SO sem Nerd Font, intervalo de captura e extensao .csv`

## Releases automáticas (release-please)

Não criamos tags na mão. Quem cuida é o
[release-please](https://github.com/googleapis/release-please), assim:

```
1. você faz commits feat:/fix: na main
            │
            ▼
2. o release-please abre/atualiza um "PR de release"
   (ex.: "chore(main): release receptor 0.9.0")
   — ele já bumpa o Cargo.toml e atualiza o CHANGELOG.md
            │
      você revisa e faz MERGE do PR
            │
            ▼
3. ao mergear, ele cria a tag (ex.: receptor-v0.9.0) + a Release no GitHub
            │
            ▼
4. o job de build compila e anexa os binários dos 3 sistemas na Release
```

### Como lançar uma versão (passo a passo)
1. Trabalhe normalmente, commitando com `feat:`/`fix:` na `main`.
2. Quando quiser lançar, vá em **Pull requests** e procure o PR
   **"chore(main): release ..."** aberto pelo release-please.
3. **Faça merge** desse PR.
4. Espere ~3 min: a tag, a Release e os binários aparecem sozinhos em
   **Releases**.

> Se os commits desde a última release forem só `chore:`/`docs:`/`ci:`, o
> release-please **não** abre PR (não há o que lançar) — é o esperado.

## Tags e binários

- A tag de cada versão tem o formato **`receptor-vX.Y.Z`** (ex.: `receptor-v0.8.0`).
- Cada Release traz o binário pronto por sistema, **com a versão no nome**:
  - `receptor-vX.Y.Z-windows.exe`
  - `receptor-vX.Y.Z-macos`
  - `receptor-vX.Y.Z-linux`
- Assim ninguém precisa instalar Rust para usar: baixa o binário do seu SO e roda.

## CI (qualidade garantida a cada mudança)

O workflow [`.github/workflows/ci.yml`](.github/workflows/ci.yml) roda em **todo
push e todo PR**, nos **três sistemas** (Linux, macOS e Windows):

- `cargo fmt --all -- --check` — formatação padrão;
- `cargo clippy --all-targets -- -D warnings` — lint sem nenhum aviso;
- `cargo test` — testes de unidade e de integração.

Só depois de tudo verde é que o release-please roda. A versão do Rust usada fica
centralizada na variável `RUST_TOOLCHAIN` do workflow (fácil de trocar).

## Dependabot (dependências sempre atualizadas)

O [`.github/dependabot.yml`](.github/dependabot.yml) abre **PRs automáticos**
semanais atualizando:
- as **GitHub Actions** usadas nos workflows;
- as **dependências Rust** (`ratatui`, `crossterm`, `socket2`, ...).

Como o CI roda nesses PRs, dá pra **mergear só os que ficarem verdes** — se uma
atualização quebrar o build, o CI avisa antes de ir para a `main`.

## Configuração necessária no GitHub (feita uma vez)

Para o release-please conseguir abrir o PR de release, foi preciso habilitar em
**Settings → Actions → General**:
- **Allow GitHub Actions to create and approve pull requests** ✅
- **Workflow permissions: Read and write** ✅

## Referência rápida

- **Lançar versão:** merge do PR "chore(main): release ..." → binários saem sozinhos.
- **Baixar:** aba [Releases](../../releases) → binário do seu SO.
- **Acompanhar builds:** aba [Actions](../../actions).
- **Histórico de versões:** [CHANGELOG.md](CHANGELOG.md) (gerado automaticamente).
