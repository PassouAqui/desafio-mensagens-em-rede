import argparse
import csv
import json
import re
import shutil
import subprocess
import sys
import unicodedata
from collections import OrderedDict
from datetime import datetime, timedelta, timezone
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

FIELDS = (
    "frame.time_epoch", "ip.src", "ipv6.src", "tcp.srcport", "ip.dst",
    "ipv6.dst", "tcp.dstport", "http.request.uri", "http.content_type",
    "http.file_data", "data.data", "json.value.string", "urlencoded-form.value",
)
# Campos usados no modo broadcast (UDP): não há HTTP, só o conteúdo do datagrama.
FIELDS_UDP = (
    "frame.time_epoch", "ip.src", "ipv6.src", "udp.srcport", "ip.dst",
    "ipv6.dst", "udp.dstport", "udp.payload", "data.data",
)
# União dos dois: usada no modo que escuta HTTP/TCP e broadcast UDP ao mesmo tempo.
FIELDS_ALL = (
    "frame.time_epoch", "ip.src", "ipv6.src", "tcp.srcport", "udp.srcport",
    "ip.dst", "ipv6.dst", "tcp.dstport", "udp.dstport", "http.request.uri",
    "http.content_type", "http.file_data", "data.data", "json.value.string",
    "urlencoded-form.value", "udp.payload",
)
MESSAGE_KEYS = {"mensagem", "message", "frase", "texto", "text", "conteudo", "content", "recado"}
SENSITIVE_KEYS = {"password", "senha", "token", "authorization", "auth", "cookie", "secret", "segredo", "api_key", "apikey", "cpf"}
COLUMNS = ("origem", "destino", "mensagem", "tipo", "horario_pacote", "horario_identificacao")


def norm(value):
    return "".join(c for c in unicodedata.normalize("NFKD", str(value).lower()) if not unicodedata.combining(c))


def search_message(item, depth=0):
    if depth > 6:
        return ""
    if isinstance(item, dict):
        for key, val in item.items():
            if norm(key) in MESSAGE_KEYS:
                if isinstance(val, str):
                    return val.strip()
                found = search_message(val, depth + 1)
                if found:
                    return found
        for key, val in item.items():
            if norm(key) not in SENSITIVE_KEYS:
                found = search_message(val, depth + 1)
                if found:
                    return found
    elif isinstance(item, list):
        for val in item:
            found = search_message(val, depth + 1)
            if found:
                return found
    return ""


def decode_payload(value):
    value = value.strip()
    # TShark costuma apresentar http.file_data como octetos hexadecimais.
    compact = value.replace(":", "").replace(" ", "")
    if compact and len(compact) % 2 == 0 and re.fullmatch(r"[\da-fA-F]+", compact):
        return bytes.fromhex(compact).decode("utf-8", errors="replace").strip()
    return value


def parse_message(body, content_type, uri, json_value="", form_value=""):
    if body:
        try:
            data = json.loads(body)
        except (TypeError, ValueError):
            data = None
        if data is not None:
            found = search_message(data)
            if found:
                return found
            if isinstance(data, str):
                return data.strip()
        if "application/x-www-form-urlencoded" in content_type.lower():
            for key, values in parse_qs(body, keep_blank_values=True).items():
                if norm(key) in MESSAGE_KEYS and values:
                    return values[0].strip()
        if content_type.lower().startswith("text/plain"):
            return body.strip()
    # Parâmetros na URL também servem para GET.
    for key, values in parse_qs(urlsplit(uri).query, keep_blank_values=True).items():
        if norm(key) in MESSAGE_KEYS and values:
            return values[0].strip()
    # Decodificadores do Wireshark podem fornecer o valor sem http.file_data.
    if json_value and "|" not in json_value:
        return json_value.strip()
    if form_value and "|" not in form_value:
        return form_value.strip()
    return ""


def timestamp_packet(epoch):
    try:
        return datetime.fromtimestamp(float(epoch), tz=timezone.utc).astimezone().isoformat(timespec="milliseconds")
    except (ValueError, TypeError, OSError, OverflowError):
        return ""


def endpoint(ip, port):
    if not ip:
        return ""
    return f"[{ip}]:{port}" if ":" in ip else f"{ip}:{port}"


def event_from_fields(line):
    parts = (line.rstrip("\r\n").split("\t") + [""] * len(FIELDS))[:len(FIELDS)]
    row = dict(zip(FIELDS, parts))
    src = row["ip.src"] or row["ipv6.src"]
    dst = row["ip.dst"] or row["ipv6.dst"]
    if not (src and dst):
        return None
    body = decode_payload(row["http.file_data"] or row["data.data"])
    msg = parse_message(body, row["http.content_type"], row["http.request.uri"],
                        row["json.value.string"], row["urlencoded-form.value"])
    tipo = "frase"
    if not msg:
        # Nada reconhecido: não descarta. Mostra o corpo bruto (ou a URI) para
        # inspeção manual. Um texto estranho aqui já é uma pista — pode ser
        # Base64 ou um formato diferente usado por aquele grupo.
        bruto = body or row["json.value.string"] or row["urlencoded-form.value"]
        uri = row["http.request.uri"]
        if bruto:
            msg, tipo = bruto, "bruto"
        elif uri:
            msg, tipo = uri, "uri"
        else:
            return None
    return {
        "ip_origem": src,
        "origem": endpoint(src, row["tcp.srcport"]),
        "destino": endpoint(dst, row["tcp.dstport"]),
        "mensagem": msg[:2000],
        "tipo": tipo,
        "horario_pacote": timestamp_packet(row["frame.time_epoch"]),
        "horario_identificacao": datetime.now().astimezone().isoformat(timespec="milliseconds"),
    }


def csv_safe(value):
    # Impede que uma frase recebida da rede seja interpretada como fórmula pelo Excel.
    value = str(value).replace("\x00", "")
    if value.lstrip().startswith(("=", "+", "-", "@")):
        return "'" + value
    return value


def record(writer, file, event, eventos=None):
    if eventos is not None:
        eventos.append(event)
    writer.writerow([csv_safe(event[col]) for col in COLUMNS])
    file.flush()  # atualização imediata do CSV, inclusive durante o modo ao vivo
    marca = "" if event["tipo"] == "frase" else f"  [{event['tipo']} — inspecionar]"
    print(f"[{event['horario_pacote']}] {event['origem']} → {event['destino']}{marca}")
    print(f"  Mensagem: {event['mensagem']}")
    print(f"  Identificada pelo script: {event['horario_identificacao']}\n", flush=True)


def tshark_command(tshark, ports):
    cmd = [tshark, "-n", "-l"]
    for port in ports:
        cmd += ["-d", f"tcp.port=={port},http"]
    cmd += ["-Y", "http.request", "-T", "fields", "-E", "separator=/t",
            "-E", "occurrence=f", "-E", "aggregator=|", "-E", "quote=n"]
    for field in FIELDS:
        cmd += ["-e", field]
    return cmd


def tshark_command_udp(tshark, ports):
    # eth.dst == ff:ff:ff:ff:ff:ff pega TANTO o broadcast global (255.255.255.255)
    # QUANTO o broadcast da sub-rede (ex.: 192.168.1.255), pois ambos usam o MAC
    # de broadcast. Assim funciona sem saber o endereço exato da rede.
    display = "udp && eth.dst == ff:ff:ff:ff:ff:ff"
    if ports:
        alvos = " || ".join(f"udp.port == {p}" for p in ports)
        display += f" && ({alvos})"
    cmd = [tshark, "-n", "-l", "-Y", display, "-T", "fields", "-E", "separator=/t",
           "-E", "occurrence=f", "-E", "aggregator=|", "-E", "quote=n"]
    for field in FIELDS_UDP:
        cmd += ["-e", field]
    return cmd


def event_from_udp(line):
    parts = (line.rstrip("\r\n").split("\t") + [""] * len(FIELDS_UDP))[:len(FIELDS_UDP)]
    row = dict(zip(FIELDS_UDP, parts))
    src = row["ip.src"] or row["ipv6.src"]
    dst = row["ip.dst"] or row["ipv6.dst"]
    if not src:
        return None
    body = decode_payload(row["udp.payload"] or row["data.data"])
    if not body:
        return None
    # Payload de texto é tratado como frase; se vier JSON/formulário, extrai a chave.
    msg = parse_message(body, "text/plain", "")
    tipo = "frase"
    if not msg:
        msg, tipo = body, "bruto"
    return {
        "ip_origem": src,
        "origem": endpoint(src, row["udp.srcport"]),
        "destino": endpoint(dst, row["udp.dstport"]),
        "mensagem": msg[:2000],
        "tipo": tipo,
        "horario_pacote": timestamp_packet(row["frame.time_epoch"]),
        "horario_identificacao": datetime.now().astimezone().isoformat(timespec="milliseconds"),
    }


def tshark_command_both(tshark, ports):
    # Captura requisições HTTP/TCP E datagramas UDP de broadcast numa só passada.
    cmd = [tshark, "-n", "-l"]
    for port in ports:
        cmd += ["-d", f"tcp.port=={port},http"]
    display = "http.request || (udp && eth.dst == ff:ff:ff:ff:ff:ff)"
    cmd += ["-Y", display, "-T", "fields", "-E", "separator=/t",
            "-E", "occurrence=f", "-E", "aggregator=|", "-E", "quote=n"]
    for field in FIELDS_ALL:
        cmd += ["-e", field]
    return cmd


def event_from_combined(line):
    parts = (line.rstrip("\r\n").split("\t") + [""] * len(FIELDS_ALL))[:len(FIELDS_ALL)]
    row = dict(zip(FIELDS_ALL, parts))
    src = row["ip.src"] or row["ipv6.src"]
    dst = row["ip.dst"] or row["ipv6.dst"]
    if not src:
        return None
    eh_http = bool(row["http.request.uri"] or row["http.file_data"]
                   or row["http.content_type"] or row["tcp.srcport"])
    if eh_http:
        body = decode_payload(row["http.file_data"] or row["data.data"])
        msg = parse_message(body, row["http.content_type"], row["http.request.uri"],
                            row["json.value.string"], row["urlencoded-form.value"])
        tipo, sport, dport = "frase", row["tcp.srcport"], row["tcp.dstport"]
        if not msg:
            bruto = body or row["json.value.string"] or row["urlencoded-form.value"]
            uri = row["http.request.uri"]
            if bruto:
                msg, tipo = bruto, "bruto"
            elif uri:
                msg, tipo = uri, "uri"
            else:
                return None
    else:
        body = decode_payload(row["udp.payload"] or row["data.data"])
        if not body:
            return None
        msg = parse_message(body, "text/plain", "")
        tipo, sport, dport = "frase", row["udp.srcport"], row["udp.dstport"]
        if not msg:
            msg, tipo = body, "bruto"
    return {
        "ip_origem": src,
        "origem": endpoint(src, sport),
        "destino": endpoint(dst, dport),
        "mensagem": msg[:2000],
        "tipo": tipo,
        "horario_pacote": timestamp_packet(row["frame.time_epoch"]),
        "horario_identificacao": datetime.now().astimezone().isoformat(timespec="milliseconds"),
    }


def find_tshark(provided):
    if provided:
        return provided
    return (shutil.which("tshark") or
            next((str(p) for p in (
                Path("/Applications/Wireshark.app/Contents/MacOS/tshark"),
                Path(r"C:\Program Files\Wireshark\tshark.exe")
            ) if p.is_file()), None))


def demo_events():
    now = datetime.now().astimezone()
    examples = [
        ("192.168.10.12:51901", "192.168.10.20:8000", "Sua encomenda saiu para entrega."),
        ("192.168.10.13:51902", "192.168.10.21:5000", "A consulta foi agendada para amanhã."),
        ("192.168.10.12:51903", "192.168.10.20:8000", "O pacote chegou ao destino."),
    ]
    return [dict(ip_origem=s.rsplit(":", 1)[0], origem=s, destino=d, mensagem=m, tipo="frase",
                 horario_pacote=(now - timedelta(minutes=3 - i)).isoformat(timespec="milliseconds"),
                 horario_identificacao=datetime.now().astimezone().isoformat(timespec="milliseconds"))
            for i, (s, d, m) in enumerate(examples)]


def write_grouped(events, caminho):
    """Gera um CSV agrupado por origem: uma linha por frase distinta de cada
    grupo, com quantas vezes apareceu e o intervalo de horários. Ajuda a ver
    juntas todas as pistas de um mesmo remetente."""
    grupos = OrderedDict()
    for ev in events:
        grupos.setdefault(ev["ip_origem"], []).append(ev)
    with caminho.open("w", newline="", encoding="utf-8-sig") as f:
        w = csv.writer(f, delimiter=";")
        w.writerow(("ip_origem", "destino", "mensagem", "tipo", "vezes",
                    "primeiro_horario", "ultimo_horario"))
        for ip in sorted(grupos):
            distintas = OrderedDict()
            for ev in grupos[ip]:
                d = distintas.setdefault(ev["mensagem"], {
                    "destino": ev["destino"], "tipo": ev["tipo"], "horas": []})
                if ev["horario_pacote"]:
                    d["horas"].append(ev["horario_pacote"])
            for msg, d in distintas.items():
                horas = sorted(d["horas"])
                w.writerow([csv_safe(ip), csv_safe(d["destino"]), csv_safe(msg),
                            d["tipo"], len(d["horas"]) or 1,
                            horas[0] if horas else "", horas[-1] if horas else ""])
    return caminho


def print_grouped_summary(events):
    grupos = OrderedDict()
    for ev in events:
        grupos.setdefault(ev["ip_origem"], []).append(ev)
    print("\n===== Resumo por IP de origem =====")
    for ip in sorted(grupos):
        distintas = list(OrderedDict((ev["mensagem"], None) for ev in grupos[ip]))
        print(f"\n{ip}  ({len(grupos[ip])} mensagens, {len(distintas)} frases distintas)")
        for msg in distintas:
            print(f"  • {msg}")


def main():
    parser = argparse.ArgumentParser(description="Extrai somente origem, destino, frase e dois horários de HTTP visível.")
    parser.add_argument("captura", nargs="?", type=Path, help="Arquivo .pcapng ou .pcap previamente capturado")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--demo", action="store_true", help="Três frases fictícias; sem TShark")
    group.add_argument("--ao-vivo", metavar="INTERFACE", help="Captura na interface autorizada (nome ou número TShark)")
    group.add_argument("--listar-interfaces", action="store_true", help="Lista interfaces capturáveis do TShark")
    parser.add_argument("--portas", type=int, nargs="*", default=[], help="Portas extras, ex.: 5000 8000 8080")
    parser.add_argument("--broadcast", action="store_true",
                        help="Captura mensagens UDP enviadas em broadcast (toda a rede recebe), em vez de HTTP/TCP")
    parser.add_argument("--ambos", action="store_true",
                        help="Escuta HTTP/TCP e broadcast UDP ao mesmo tempo (tem prioridade sobre --broadcast)")
    parser.add_argument("--saida", type=Path, default=Path("mensagens_http.csv"), help="Caminho do CSV (padrão mensagens_http.csv)")
    parser.add_argument("--tshark", default=None, help="Caminho do TShark se não estiver no PATH")
    args = parser.parse_args()
    if not (args.demo or args.ao_vivo or args.listar_interfaces or args.captura):
        parser.error("Informe uma captura .pcapng, --demo, --listar-interfaces ou --ao-vivo INTERFACE")
    if any(p < 1 or p > 65535 for p in args.portas):
        parser.error("Portas precisam estar entre 1 e 65535")
    if args.captura and (args.ao_vivo or args.demo or args.listar_interfaces):
        parser.error("Não combine arquivo de captura com outros modos")

    tshark = None
    if not args.demo:
        tshark = find_tshark(args.tshark)
        if not tshark:
            print("TShark não encontrado. Instale Wireshark com TShark ou informe --tshark CAMINHO.", file=sys.stderr)
            return 2
        if args.listar_interfaces:
            return subprocess.call([tshark, "-D"])
        if args.captura and not args.captura.is_file():
            parser.error(f"Arquivo não encontrado: {args.captura}")

    args.saida.parent.mkdir(parents=True, exist_ok=True)
    count = 0
    eventos = []
    if args.ambos:
        build_cmd, parse_line = tshark_command_both, event_from_combined
    elif args.broadcast:
        build_cmd, parse_line = tshark_command_udp, event_from_udp
    else:
        build_cmd, parse_line = tshark_command, event_from_fields
    with args.saida.open("w", newline="", encoding="utf-8-sig") as file:
        writer = csv.writer(file, delimiter=";")
        writer.writerow(COLUMNS)
        file.flush()
        if args.demo:
            for event in demo_events():
                record(writer, file, event, eventos)
                count += 1
        elif args.captura:
            cmd = build_cmd(tshark, args.portas)
            cmd[2:2] = ["-2", "-r", str(args.captura)]
            try:
                result = subprocess.run(cmd, capture_output=True, text=True, errors="replace", encoding="utf-8")
            except OSError as err:
                print(f"Erro ao executar TShark: {err}", file=sys.stderr)
                return 2
            if result.returncode != 0:
                print(f"Erro do TShark: {result.stderr.strip()[:1200]}", file=sys.stderr)
                return 2
            for line in result.stdout.splitlines():
                event = parse_line(line)
                if event:
                    record(writer, file, event, eventos)
                    count += 1
        else:
            cmd = build_cmd(tshark, args.portas)
            cmd[2:2] = ["-i", args.ao_vivo]
            print("Captura ao vivo. Pressione Ctrl+C para terminar.\n", flush=True)
            try:
                proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                        text=True, encoding="utf-8", errors="replace", bufsize=1)
            except OSError as err:
                print(f"Erro ao executar TShark: {err}", file=sys.stderr)
                return 2
            try:
                for line in proc.stdout:
                    event = parse_line(line)
                    if event:
                        record(writer, file, event, eventos)
                        count += 1
            except KeyboardInterrupt:
                print("\nCaptura interrompida.")
            finally:
                if proc.poll() is None:
                    proc.terminate()
                proc.wait()
            if proc.returncode not in (0, -15, 1) and not count:
                print("TShark terminou sem dados. Verifique interface e permissões.", file=sys.stderr)

    print(f"Total de mensagens: {count} | CSV: {args.saida.resolve()}")
    if eventos:
        agrupado = args.saida.with_name(args.saida.stem + "_por_grupo" + args.saida.suffix)
        write_grouped(eventos, agrupado)
        print(f"CSV agrupado por origem: {agrupado.resolve()}")
        print_grouped_summary(eventos)
    if not count:
        print("Nenhuma mensagem encontrada. Confira portas, formato da requisição e visibilidade da captura.")
    if args.captura:
        print("Horário do pacote = instante registrado na captura; identificação = quando este script processou o arquivo.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
