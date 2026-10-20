#!/usr/bin/env bash
# Gera a seção "Qual baixar?" das notas da release: uma tabela por sistema com
# a GUI (janela) e a TUI (terminal), montada a partir dos arquivos que de fato
# estão na release.
#
# Uso: <nomes dos arquivos, um por linha> | qual-baixar.sh <tag> <dono/repo>
# Ex.: gh release view receptor-v1.2.0 --json assets --jq '.assets[].name' \
#        | qual-baixar.sh receptor-v1.2.0 Jpdsf/desafio-mensagens-em-rede
set -euo pipefail

tag="$1"
repo="$2"
base="https://github.com/$repo/releases/download/$tag"
arquivos="$(cat)"

# Link markdown para o primeiro arquivo que casa com o padrão (vazio se nenhum).
link() {
  local padrao="$1" rotulo="$2" nome
  nome="$(grep -E "$padrao" <<<"$arquivos" | head -n1 || true)"
  [ -n "$nome" ] && printf '[%s](%s/%s)' "$rotulo" "$base" "$nome"
}

# Junta os links não vazios com " · " (ou "—" se não houver nenhum).
juntar() {
  local saida="" item
  for item in "$@"; do
    [ -z "$item" ] && continue
    saida="${saida:+$saida · }$item"
  done
  printf '%s' "${saida:-—}"
}

gui_win="$(juntar "$(link '^receptor-gui-.*-windows-.*-setup\.exe$' 'instalador .exe')" \
                  "$(link '^receptor-gui-.*-windows-.*\.msi$' '.msi')")"
gui_mac="$(juntar "$(link '^receptor-gui-.*-macos-.*\.dmg$' '.dmg (Intel e Apple Silicon)')")"
gui_linux="$(juntar "$(link '^receptor-gui-.*-linux-.*\.deb$' '.deb (Ubuntu/Debian)')" \
                    "$(link '^receptor-gui-.*-linux-.*\.AppImage$' '.AppImage (portátil)')" \
                    "$(link '^receptor-gui-.*-linux-.*\.rpm$' '.rpm (Fedora)')")"
tui_win="$(juntar "$(link '^receptor-v.*-windows\.exe$' 'receptor-windows.exe')")"
tui_mac="$(juntar "$(link '^receptor-v.*-macos$' 'receptor-macos')")"
tui_linux="$(juntar "$(link '^receptor-v.*-linux$' 'receptor-linux')")"

cat <<EOF
## Qual baixar?

| Sistema | 🪟 Janela (GUI) | ⌨️ Terminal (TUI) |
|---|---|---|
| **Windows** | $gui_win | $tui_win |
| **macOS** | $gui_mac | $tui_mac |
| **Linux** | $gui_linux | $tui_linux |

- **GUI:** app com janela, mouse, abas e gráficos. Os instaladores não têm
  assinatura digital: no macOS, rode \`xattr -cr /Applications/Receptor.app\` (ou
  botão direito → Abrir); no Windows, *Mais informações → Executar assim mesmo*.
  O \`.AppImage\` precisa do \`libfuse2\` (\`libfuse2t64\` no Ubuntu 24.04); sem ele,
  rode com \`--appimage-extract-and-run\`.
- **TUI:** um arquivo só, roda em qualquer terminal (inclusive por SSH). No
  Mac/Linux, \`chmod +x\` antes de rodar; no macOS, se baixou pelo navegador,
  rode também \`xattr -d com.apple.quarantine receptor-*-macos\` (a TUI do macOS é
  para Apple Silicon; em Mac Intel, use a GUI). Para a porta 80, use \`sudo\`.
- No **dia do desafio**, a TUI é a opção mais garantida.
EOF
