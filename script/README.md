# Desafio HTTP — extrator simples

Esta versão **não tenta adivinhar empresas nem serviços**. Mostra somente:

| Coluna | Significado |
|---|---|
| `origem` | IP e porta do cliente que enviou a requisição HTTP |
| `destino` | IP e porta do servidor da requisição HTTP |
| `mensagem` | Texto encontrado no corpo HTTP (JSON, `text/plain`, formulário) ou no parâmetro de URL (`mensagem`, `texto`, etc.). **Nada é descartado**: quando o script não reconhece uma frase, mostra o corpo bruto (ou a URI) para você inspecionar — um texto estranho aqui já é pista (ex.: Base64, decodificável com `base64 -d`). |
| `tipo` | `frase` = texto reconhecido; `bruto` = corpo não interpretado, inspecionar à mão; `uri` = sem corpo, mostra o caminho/parâmetros da requisição. |
| `horario_pacote` | Data e hora registrada pelo capturador no pacote. É a melhor aproximação disponível para **quando a mensagem saiu**, não um relógio garantido do remetente. |
| `horario_identificacao` | Data e hora em que **o script** extraiu a frase. Ao processar um arquivo salvo, essa hora será posterior à captura. No modo ao vivo, será próxima à hora de chegada do pacote. |

Ambas as datas são exibidas com fuso horário do computador e offset ISO, por exemplo `2026-10-17T17:35:04.123-03:00`.

## Saída agrupada por origem

Além do CSV cronológico (`--saida`), o script gera automaticamente um segundo arquivo `<nome>_por_grupo.csv` **agrupado pelo IP de origem** (não pela porta, que muda a cada requisição) e imprime no fim um resumo com as frases distintas de cada IP. Isso reúne todas as pistas de um mesmo remetente num lugar só, para facilitar a identificação.

## Dependências

- Python 3.9+;
- Wireshark com TShark instalado (para arquivos e captura ao vivo). O modo demo não precisa do TShark.

TShark geralmente fica em `/Applications/Wireshark.app/Contents/MacOS/tshark` (Mac) ou em `C:\Program Files\Wireshark\tshark.exe` (Windows); o script tenta localizar ambos.

## Instalação rápida

Só são necessárias duas coisas: **Python 3** e o **Wireshark** (que já inclui o TShark). Dá para instalar por linha de comando, sem baixar instalador na mão.

### Windows — `winget` (já vem no Windows 10/11)

No PowerShell:

```powershell
winget install WiresharkFoundation.Wireshark
winget install Python.Python.3.12
```

Aceite instalar o **Npcap** quando o Wireshark pedir — é ele que permite capturar. Depois, **feche e reabra o PowerShell** para reconhecer os comandos novos.

### Mac — Homebrew

```bash
brew install --cask wireshark
```

Instala o Wireshark **com o TShark**. O Python o Mac geralmente já tem; se faltar: `brew install python`.

Se ainda não tiver o Homebrew:

```bash
/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
```

### Conferir se deu certo

```bash
python3 --version
tshark --version
```

Se as duas responderem uma versão, está pronto. No Mac, se `tshark --version` não for encontrado, o binário fica em `/Applications/Wireshark.app/Contents/MacOS/tshark` — e o script já procura ali sozinho.

## Passo 1 — Demonstração (sem Wireshark)

Mac:

```bash
python3 analisador_http.py --demo
```

Windows:

```powershell
py analisador_http.py --demo
```

Gera `mensagens_http.csv` com três frases fictícias.

## Passo 2 — Ler uma captura salva do Wireshark

Salve a captura autorizada como `captura.pcapng` e execute:

Mac:

```bash
python3 analisador_http.py captura.pcapng --portas 5000 8000 8080
```

Windows:

```powershell
py analisador_http.py captura.pcapng --portas 5000 8000 8080
```

`--portas` é opcional, mas útil quando HTTP é enviado por portas que não são reconhecidas automaticamente. Se usar uma porta HTTPS com TLS, o script não vai descriptografá-la.

**Atenção:** o arquivo CSV será **substituído** cada vez que você iniciar o programa. Use `--saida nome_diferente.csv` para preservar um arquivo anterior.

## Passo 3 — Opcional: executar em tempo real

Este modo só faz sentido na interface de rede em que você **tem autorização para capturar**:

```bash
python3 analisador_http.py --listar-interfaces
python3 analisador_http.py --ao-vivo 1 --portas 5000 8000 8080
```

No Windows, troque `python3` por `py`. Substitua `1` pelo identificador correto retornado por `--listar-interfaces`. Pressione **Ctrl+C** para terminar. O CSV é atualizado a cada mensagem.

**Observação:** a interface normal do Wi-Fi ou do switch pode não receber o tráfego das outras equipes. O script não cria espelhamento nem contorna criptografia. Captura ao vivo também pode exigir privilégios específicos no sistema.

## Modo broadcast (UDP) — cenário desta atividade

O professor confirmou que as mensagens serão enviadas por **broadcast**: um pacote endereçado a "toda a rede", que o switch entrega a **todas** as máquinas. Isso garante que você recebe o tráfego de todos os grupos só por estar na rede, sem espelhamento.

Broadcast não funciona com HTTP/TCP comum (TCP é ponto-a-ponto); ele é feito com **UDP**. Por isso, use a flag `--broadcast`, que troca o filtro de HTTP/TCP para "qualquer UDP enviado ao endereço de broadcast" e lê a frase direto do conteúdo do datagrama. É **genérico**: pega tanto o broadcast global (`255.255.255.255`) quanto o da sub-rede (ex.: `192.168.1.255`), sem precisar saber a porta.

Ao vivo:

```bash
python3 analisador_http.py --listar-interfaces
python3 analisador_http.py --ao-vivo 1 --broadcast
```

Lendo uma captura salva:

```bash
python3 analisador_http.py captura.pcapng --broadcast
```

Se souber a porta usada, dá para restringir com `--portas 5000` (opcional). No Windows, troque `python3` por `py`.

### Escutar HTTP e broadcast ao mesmo tempo

Se não tiver certeza de como cada grupo vai mandar (HTTP/TCP normal ou UDP broadcast), use `--ambos`, que captura os dois numa passada só:

```bash
python3 analisador_http.py --ao-vivo 1 --ambos
python3 analisador_http.py captura.pcapng --ambos
```

`--ambos` tem prioridade sobre `--broadcast`.

## O que ele lê

- Requisições HTTP (POST, GET etc.) visíveis na captura;
- Corpo JSON com chaves `mensagem`, `message`, `frase`, `texto`, `text` e similares;
- Texto simples (`text/plain`) e formulário `application/x-www-form-urlencoded`;
- Parâmetros `?mensagem=...`, `?texto=...` etc.

**Limitações:** não lê automaticamente respostas HTTP, mensagens HTTPS criptografadas, outros protocolos ou todos os formatos possíveis de corpo. A reconstrução TCP em tempo real pode ter limitações. A coluna de horário do pacote é o timestamp observado, não o horário exato do sistema emissor. Se nenhum pacote dos colegas chega à interface, o programa não terá como exibi-los.

Use somente capturas autorizadas da atividade e evite registrar dados pessoais ou credenciais presentes por acaso na rede do laboratório.
