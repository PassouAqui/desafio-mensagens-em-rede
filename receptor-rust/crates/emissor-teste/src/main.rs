//! Emissor de teste: transmite frases por UDP broadcast, para brincar com o
//! receptor em casa (sem o switch do laboratório). Não faz parte do desafio em
//! si — é só uma fonte de mensagens para testar.

use std::net::UdpSocket;
use std::thread::sleep;
use std::time::Duration;

/// Mistura de frases com pistas e neutras, no espírito do desafio.
const FRASES: &[&str] = &[
    "Seu patrimonio merece protecao", // pista: banco
    "Hoje o ceu esta muito bonito",
    "Seu futuro financeiro comeca agora", // pista: banco
    "Alguem viu o jogo de ontem a noite?",
    "Investir e plantar para colher amanha", // pista: banco
    "O cafe da manha de hoje estava otimo",
    "Reuniao remarcada, confiram a agenda",
    "Playlist nova no repeat o dia inteiro",
];

struct Opcoes {
    porta: u16,
    endereco: String,
    intervalo: u64,
}

fn parse_args() -> Option<Opcoes> {
    let mut o = Opcoes {
        porta: 9090,
        endereco: String::from("255.255.255.255"),
        intervalo: 2,
    };
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--porta" => {
                i += 1;
                o.porta = args.get(i)?.parse().ok()?;
            }
            "--endereco" => {
                i += 1;
                o.endereco = args.get(i)?.clone();
            }
            "--intervalo" => {
                i += 1;
                o.intervalo = args.get(i)?.parse().ok()?;
            }
            "-h" | "--ajuda" => {
                println!(
                    "uso: emissor-teste [--porta 9090] [--endereco 255.255.255.255] [--intervalo 2]"
                );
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
    let Some(opc) = parse_args() else { return };

    let socket = match UdpSocket::bind("0.0.0.0:0") {
        Ok(s) => s,
        Err(e) => {
            eprintln!("erro ao abrir o socket: {e}");
            return;
        }
    };
    if let Err(e) = socket.set_broadcast(true) {
        eprintln!("erro ao habilitar broadcast: {e}");
        return;
    }

    let destino = format!("{}:{}", opc.endereco, opc.porta);
    println!(
        "Emissor de teste: enviando para {destino} a cada {}s. Ctrl+C para parar.",
        opc.intervalo
    );

    let mut i = 0usize;
    loop {
        let frase = FRASES[i % FRASES.len()];
        match socket.send_to(frase.as_bytes(), &destino) {
            Ok(_) => println!("enviei: {frase}"),
            Err(e) => eprintln!("falha ao enviar: {e}"),
        }
        i += 1;
        sleep(Duration::from_secs(opc.intervalo));
    }
}
