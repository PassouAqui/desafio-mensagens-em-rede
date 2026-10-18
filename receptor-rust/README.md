# Receptor UDP broadcast (Rust)

Receptor do desafio: escuta a porta de broadcast (padrão **80**), mostra na tela
um painel que se atualiza a cada pacote (agrupado por **IP de origem**) e grava
um CSV. Não envia nada — isso é papel do emissor. **Só usa a biblioteca padrão
do Rust** (nenhuma dependência), então compila offline.

## Baixar pronto (sem instalar Rust)

Há um workflow do GitHub Actions (`.github/workflows/release-receptor.yml`) que
compila o binário para **Windows, Mac e Linux** e anexa na página de **Releases**
do repositório. Para gerar:

1. Envie uma tag de versão:
   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```
2. O Actions compila os três e publica em **Releases** (aba do repositório).
3. Cada pessoa do grupo baixa o arquivo do seu sistema (`receptor-windows.exe`,
   `receptor-macos`, `receptor-linux`) — sem instalar Rust.

Sem tag, dá para rodar o workflow manualmente (aba **Actions** → **Run
workflow**) e baixar os binários em **Artifacts**.

No Mac/Linux, depois de baixar, dê permissão de execução: `chmod +x receptor-macos`.

## Compilar você mesmo

Precisa do Rust instalado (`rustup`, de https://rustup.rs). Dentro desta pasta:

```bash
cargo build --release
```

O binário fica em `target/release/receptor` (Linux/Mac) ou
`target\release\receptor.exe` (Windows). Dá para copiar só esse arquivo para a
máquina do dia — ele roda sozinho, sem instalar nada.

## Rodar

A porta 80 é privilegiada, então precisa de permissão de administrador:

```bash
# Linux / Mac
sudo ./target/release/receptor

# Windows (PowerShell como administrador)
.\target\release\receptor.exe
```

Deixe rodando; cada frase recebida aparece na hora e vai para o CSV
(`mensagens_recebidas.csv`). Ctrl+C para sair.

## Opções

| Opção | Padrão | Para quê |
|---|---|---|
| `--porta N` | `80` | Testar em outra porta (ex.: `--porta 8080` roda sem sudo) |
| `--utc-offset H` | `-3` | Fuso do horário exibido (Teresina/Brasília = -3) |
| `--saida arq.csv` | `mensagens_recebidas.csv` | Caminho do CSV |

Exemplo de teste sem sudo (porta alta):

```bash
cargo run --release -- --porta 8080
```

## O que ele faz com a mensagem

- Texto puro → mostra a frase.
- JSON com chave conhecida (`frase`, `mensagem`, `message`, `texto`, `text`) →
  extrai o valor.
- Qualquer outro formato → mostra o conteúdo bruto, marcado como
  `[bruto — inspecionar]` (nada é descartado; um texto estranho já é pista).

## Observações

- O binário ainda não foi compilado/testado no ambiente onde foi escrito. Ao
  rodar `cargo build` pela primeira vez, se aparecer algum erro, guarde a
  mensagem — ela diz a linha exata a ajustar.
- Para receber o broadcast, a máquina precisa estar na mesma rede dos outros
  grupos (é o cenário garantido pelo professor).
