# Como contribuir

Guia rápido para mexer no projeto. O app fica em `receptor-rust/` (workspace
Rust). O fluxo de versões/releases está no [README](README.md).

## 1. Pré-requisitos

- **Rust** (via [rustup](https://rustup.rs)) — traz `cargo`, `rustfmt` e `clippy`.
  ```bash
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  rustup component add clippy rustfmt
  ```

## 2. Clonar e compilar

```bash
git clone https://github.com/Jpdsf/desafio-mensagens-em-rede.git
cd desafio-mensagens-em-rede/receptor-rust
cargo build
```

Rodar o app:
```bash
cargo run --bin receptor
```

## 3. Antes de abrir um PR (os mesmos checks do CI)

Rode os três — se passarem localmente, passam no CI:
```bash
cargo fmt --all               # formata
cargo clippy --all-targets -- -D warnings   # lint sem avisos
cargo test                    # testes
```

Dica: `cargo fmt --all -- --check` só confere (não altera) — é o que o CI roda.

## 4. Padrão de commit (Conventional Commits)

A mensagem **começa com um prefixo** — é o que decide a próxima versão:

| Prefixo | Use para | Versão |
|---|---|---|
| `feat:` | recurso novo | MINOR |
| `fix:` | correção de bug | PATCH |
| `feat!:` | mudança que quebra compatibilidade | MAJOR |
| `chore:` `docs:` `ci:` `refactor:` `test:` | manutenção | nenhuma |

Exemplo:
```bash
git commit -m "feat: adiciona filtro por porta na captura"
```

## 5. Abrir o PR

1. Crie um branch: `git switch -c meu-recurso`
2. Faça os commits no padrão acima.
3. `git push origin meu-recurso` e abra o PR no GitHub.
4. **O título do PR também segue o padrão** (ex.: `feat: adiciona filtro por porta`).
   O repositório só aceita **Squash and merge**: o PR inteiro vira **um commit**
   na `main` com o título do PR, e é esse título que decide a próxima versão e
   vira a linha do CHANGELOG. Mudou compatibilidade? Use `feat!:` no título.
5. O **CI** roda nos 3 sistemas. Só mergeie com tudo **verde**.

## 6. Lançar uma versão

Você **não** cria tag na mão. Depois que as mudanças `feat:`/`fix:` estão na
`main`, o **release-please** abre um PR "chore(main): release ...". Ao
**mergear** esse PR, a tag, a Release e os binários dos 3 sistemas saem sozinhos.
Detalhes no [README](README.md#releases-automáticas-release-please).

## Estilo de código

- Siga o `rustfmt` (padrão) e o `clippy` sem avisos.
- Comentários explicam o **porquê**, não o óbvio.
- Erros: `Result` + `?`; tipos de erro próprios com `thiserror` na lib,
  `anyhow` no binário.
- Testes acompanham o que você muda (inclusive os caminhos de erro).
