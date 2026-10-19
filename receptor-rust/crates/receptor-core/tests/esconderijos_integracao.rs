//! Teste de integração das formas de esconder informação: envia por UDP de
//! verdade payloads que antes sumiam ou passavam despercebidos e confere que
//! todos chegam, com o alerta certo, e que o CSV guarda cada byte.

use std::collections::HashSet;
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use receptor_core::armazenamento::Csv;
use receptor_core::captura::{criar_socket, escutar};
use receptor_core::config::Config;
use receptor_core::mensagem::{rotulos, Mensagem};

/// (payload, alerta esperado nos rótulos).
fn cargas() -> Vec<(Vec<u8>, &'static str)> {
    vec![
        (
            br#"{"frase":"bom dia","pista":"SENHA=1234"}"#.to_vec(),
            "json-campos-extras(pista)",
        ),
        (
            br#"{"frase":"visivel","mensagem":"SEGREDO"}"#.to_vec(),
            "json-varias-chaves(frase,mensagem)",
        ),
        ("oi\u{200b}\u{200c}".as_bytes().to_vec(), "invisiveis"),
        ("arquivo \u{202e}txt.exe".as_bytes().to_vec(), "invisiveis"),
        (b"frase \t ".to_vec(), "espacos-nas-pontas"),
        (b"  \t ".to_vec(), "so-espacos"),
        (b"".to_vec(), "vazia"),
        ("B\u{0430}nco".as_bytes().to_vec(), "alfabetos-misturados"),
        (b"a;b\nc \"d\"".to_vec(), ""),
        (b"informa\xe7\xe3o".to_vec(), "utf8-invalido"),
        (b"cor \x1b[31mX".to_vec(), "controle"),
    ]
}

fn capturar(porta: u16, cargas: &[(Vec<u8>, &str)]) -> Vec<Mensagem> {
    let socket = criar_socket(porta).expect("criar socket");
    let (tx, rx) = mpsc::channel();
    let parar = Arc::new(AtomicBool::new(false));
    let parar_thread = parar.clone();
    let config = Config {
        porta,
        ..Config::default()
    };
    let handle = std::thread::spawn(move || {
        let _ = escutar(socket, config, tx, parar_thread);
    });

    std::thread::sleep(Duration::from_millis(100));
    let emissor = UdpSocket::bind("0.0.0.0:0").expect("socket emissor");
    for (payload, _) in cargas {
        emissor
            .send_to(payload, ("127.0.0.1", porta))
            .expect("envio");
    }

    let recebidas: Vec<Mensagem> = (0..cargas.len())
        .map_while(|_| rx.recv_timeout(Duration::from_secs(2)).ok())
        .collect();
    parar.store(true, Ordering::Relaxed);
    let _ = handle.join();
    recebidas
}

#[test]
fn nenhuma_carga_some_e_cada_uma_tem_o_alerta_certo() {
    let cargas = cargas();
    let recebidas = capturar(49_603, &cargas);
    assert_eq!(
        recebidas.len(),
        cargas.len(),
        "alguma mensagem foi descartada (inclusive vazias e só com espaços contam)"
    );

    for (payload, alerta) in &cargas {
        let m = recebidas
            .iter()
            .find(|m| &m.payload == payload)
            .unwrap_or_else(|| panic!("payload {payload:?} não chegou byte a byte"));
        let rotulos = rotulos(&m.alertas);
        if alerta.is_empty() {
            assert!(
                rotulos.is_empty(),
                "{payload:?}: alerta inesperado {rotulos}"
            );
        } else {
            assert!(
                rotulos.contains(alerta),
                "{payload:?}: esperado {alerta}, veio {rotulos:?}"
            );
        }
        // Milissegundos no horário: AAAA-MM-DDTHH:MM:SS.mmm-03:00
        assert_eq!(m.horario.len(), 29, "horário sem ms: {}", m.horario);
    }
}

#[test]
fn csv_guarda_cada_payload_byte_a_byte() {
    let cargas = cargas();
    let recebidas = capturar(49_604, &cargas);
    assert_eq!(recebidas.len(), cargas.len());

    let caminho = std::env::temp_dir().join("esconderijos_receptor.csv");
    let mut csv = Csv::novo(&caminho).expect("criar CSV");
    for m in &recebidas {
        csv.gravar(m).expect("gravar");
    }
    drop(csv);

    let conteudo = std::fs::read_to_string(&caminho).expect("ler CSV");
    let linhas: Vec<&str> = conteudo.lines().collect();
    assert_eq!(
        linhas[0],
        "ip_origem;origem;mensagem;tipo;horario;tamanho_bytes;alertas;payload_hex"
    );
    assert_eq!(
        linhas.len(),
        cargas.len() + 1,
        "cada mensagem deve ocupar exatamente uma linha"
    );

    // A última coluna (hex) devolve exatamente os bytes enviados.
    let gravados: HashSet<Vec<u8>> = linhas[1..]
        .iter()
        .map(|linha| {
            let hex = linha.rsplit(';').next().expect("coluna hex");
            (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex válido"))
                .collect()
        })
        .collect();
    let enviados: HashSet<Vec<u8>> = cargas.into_iter().map(|(p, _)| p).collect();
    assert_eq!(gravados, enviados);

    let _ = std::fs::remove_file(&caminho);
}
