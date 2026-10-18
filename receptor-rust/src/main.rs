//! Receptor UDP broadcast para o Desafio de mensagens em rede.
//!
//! Escuta a porta de broadcast (padrão 80), mostra na tela um painel que se
//! atualiza a cada pacote recebido (agrupado por IP de origem) e grava um CSV.
//! Não envia nada — isso é papel do emissor. Usa apenas a biblioteca padrão.

use std::collections::BTreeMap;
use std::env;
use std::fs::OpenOptions;
use std::io::Write;
use std::net::UdpSocket;
use std::time::{SystemTime, UNIX_EPOCH};

/// Chaves reconhecidas quando a frase vem embrulhada em JSON (ex.: {"frase":"..."}).
const CHAVES: [&str; 5] = ["frase", "mensagem", "message", "texto", "text"];

struct Opcoes {
    porta: u16,
    offset_horas: i64,
    saida: String,
}

fn parse_args() -> Option<Opcoes> {
    let mut o = Opcoes {
        porta: 80,
        offset_horas: -3, // Teresina / horário de Brasília
        saida: String::from("mensagens_recebidas.csv"),
    };
    let args: Vec<String> = env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--porta" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse().ok()) {
                    Some(p) => o.porta = p,
                    None => { eprintln!("--porta precisa de um número entre 1 e 65535"); return None; }
                }
            }
            "--utc-offset" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse().ok()) {
                    Some(v) => o.offset_horas = v,
                    None => { eprintln!("--utc-offset precisa de um número inteiro (ex.: -3)"); return None; }
                }
            }
            "--saida" => {
                i += 1;
                match args.get(i) {
                    Some(v) => o.saida = v.clone(),
                    None => { eprintln!("--saida precisa de um caminho de arquivo"); return None; }
                }
            }
            "-h" | "--ajuda" => {
                println!("uso: receptor [--porta 80] [--utc-offset -3] [--saida mensagens_recebidas.csv]");
                return None;
            }
            outro => {
                eprintln!("argumento desconhecido: {outro} (use --ajuda)");
                return None;
            }
        }
        i += 1;
    }
    Some(o)
}

fn main() {
    let opc = match parse_args() {
        Some(o) => o,
        None => return,
    };

    let bind = format!("0.0.0.0:{}", opc.porta);
    let socket = match UdpSocket::bind(&bind) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Falha ao escutar em {bind}: {e}");
            eprintln!(
                "A porta {} é privilegiada (<1024): rode com sudo (Linux/Mac) ou como \
                 administrador (Windows), ou use --porta para testar em outra porta.",
                opc.porta
            );
            return;
        }
    };

    let mut arquivo = match OpenOptions::new().create(true).write(true).truncate(true).open(&opc.saida) {
        Ok(f) => f,
        Err(e) => { eprintln!("Não consegui abrir o CSV {}: {e}", opc.saida); return; }
    };
    let _ = writeln!(arquivo, "ip_origem;mensagem;tipo;horario");
    let _ = arquivo.flush();

    println!("Receptor escutando broadcast UDP em {bind}. Ctrl+C para sair.");
    println!("CSV: {}\n", opc.saida);

    // ip -> lista de frases distintas: (mensagem, tipo, vezes, ultimo_horario)
    let mut grupos: BTreeMap<String, Vec<(String, String, u32, String)>> = BTreeMap::new();
    let mut total: u64 = 0;
    let mut buf = [0u8; 65535];

    loop {
        let (n, origem) = match socket.recv_from(&mut buf) {
            Ok(v) => v,
            Err(e) => { eprintln!("erro ao receber: {e}"); continue; }
        };
        let bruto = String::from_utf8_lossy(&buf[..n]).trim().to_string();
        if bruto.is_empty() {
            continue;
        }
        let ip = origem.ip().to_string();
        let (msg, tipo) = extrair(&bruto);
        let horario = horario_iso(opc.offset_horas);
        total += 1;

        // Grava no CSV imediatamente (não perde nada se fechar no meio).
        let _ = writeln!(
            arquivo, "{};{};{};{}",
            csv_safe(&ip), csv_safe(&msg), tipo, horario
        );
        let _ = arquivo.flush();

        // Atualiza o agrupamento por IP.
        let lista = grupos.entry(ip).or_default();
        if let Some(pos) = lista.iter().position(|m| m.0 == msg) {
            lista[pos].2 += 1;
            lista[pos].3 = horario;
        } else {
            lista.push((msg, tipo.to_string(), 1, horario));
        }

        desenhar(&grupos, total);
    }
}

/// Extrai a frase do conteúdo. Texto puro vira frase; JSON com chave conhecida
/// tem o valor extraído; qualquer outra coisa é mostrada bruta para inspeção.
fn extrair(bruto: &str) -> (String, &'static str) {
    let t = bruto.trim();
    if t.starts_with('{') {
        for chave in CHAVES {
            if let Some(v) = valor_json(t, chave) {
                return (v, "frase");
            }
        }
        return (t.to_string(), "bruto");
    }
    (t.to_string(), "frase")
}

/// Busca simples de `"chave": "valor"` em um texto JSON, sem dependências.
fn valor_json(payload: &str, chave: &str) -> Option<String> {
    let needle = format!("\"{chave}\"");
    let pos = payload.find(&needle)? + needle.len();
    let resto = &payload[pos..];
    let colon = resto.find(':')?;
    let depois = resto[colon + 1..].trim_start();
    let mut chars = depois.chars();
    if chars.next()? != '"' {
        return None; // só tratamos valores string
    }
    let mut out = String::new();
    let mut esc = false;
    for c in chars {
        if esc {
            out.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

/// Horário ISO local, calculado a partir do epoch com o offset informado.
fn horario_iso(offset_horas: i64) -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + offset_horas * 3600;
    let dias = secs.div_euclid(86400);
    let seg = secs.rem_euclid(86400);
    let (hh, mm, ss) = (seg / 3600, (seg % 3600) / 60, seg % 60);
    let (y, m, d) = civil(dias);
    let sinal = if offset_horas >= 0 { '+' } else { '-' };
    format!(
        "{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}{sinal}{:02}:00",
        offset_horas.abs()
    )
}

/// Data civil (ano, mês, dia) a partir de dias desde 1970-01-01 (Howard Hinnant).
fn civil(dias: i64) -> (i64, u32, u32) {
    let z = dias + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    let ano = if m <= 2 { y + 1 } else { y };
    (ano, m, d)
}

/// Evita quebra de CSV e injeção de fórmula no Excel.
fn csv_safe(v: &str) -> String {
    let mut s = v.replace(|c| c == '\n' || c == '\r', " ").replace(';', ",");
    if s.starts_with(|c| matches!(c, '=' | '+' | '-' | '@')) {
        s.insert(0, '\'');
    }
    s
}

/// Redesenha o painel inteiro na tela a cada pacote recebido.
fn desenhar(grupos: &BTreeMap<String, Vec<(String, String, u32, String)>>, total: u64) {
    print!("\x1b[2J\x1b[H"); // limpa a tela e volta ao topo
    println!("=== Mensagens recebidas (broadcast UDP) — {total} no total ===\n");
    for (ip, msgs) in grupos {
        println!("● {ip}   ({} frases distintas)", msgs.len());
        for (m, tipo, vezes, hora) in msgs {
            let marca = if *tipo == "bruto" { "  [bruto — inspecionar]" } else { "" };
            println!("    [{hora}] (x{vezes}){marca} {m}");
        }
        println!();
    }
    let _ = std::io::stdout().flush();
}
