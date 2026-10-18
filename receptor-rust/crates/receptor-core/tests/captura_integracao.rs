//! Teste de integração do caminho real de captura: abre o socket, roda o laço
//! de escuta em uma thread, envia pacotes UDP e confere que chegam pelo canal.

use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use receptor_core::captura::{criar_socket, escutar};
use receptor_core::config::Config;
use receptor_core::mensagem::Tipo;

#[test]
fn recebe_texto_e_json_por_udp() {
    let porta = 49_601;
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

    // Dá tempo da thread entrar no laço de recebimento.
    std::thread::sleep(Duration::from_millis(100));
    let emissor = UdpSocket::bind("0.0.0.0:0").expect("socket emissor");
    emissor
        .send_to(b"Seu patrimonio merece protecao", ("127.0.0.1", porta))
        .expect("envio 1");
    emissor
        .send_to(
            br#"{"frase":"Hoje o ceu esta bonito"}"#,
            ("127.0.0.1", porta),
        )
        .expect("envio 2");

    let m1 = rx.recv_timeout(Duration::from_secs(2)).expect("sem msg 1");
    let m2 = rx.recv_timeout(Duration::from_secs(2)).expect("sem msg 2");

    parar.store(true, Ordering::Relaxed);
    let _ = handle.join();

    let textos = [m1.texto.clone(), m2.texto.clone()];
    assert!(textos.contains(&"Seu patrimonio merece protecao".to_string()));
    assert!(textos.contains(&"Hoje o ceu esta bonito".to_string()));
    assert_eq!(m1.tipo, Tipo::Frase);
}

#[test]
fn filtro_de_ip_descarta_outras_origens() {
    let porta = 49_602;
    let socket = criar_socket(porta).expect("criar socket");
    let (tx, rx) = mpsc::channel();
    let parar = Arc::new(AtomicBool::new(false));
    let parar_thread = parar.clone();
    // Filtra um IP que não é o nosso emissor (127.0.0.1): nada deve chegar.
    let config = Config {
        porta,
        filtro_ip: Some("10.0.0.254".to_string()),
        ..Config::default()
    };
    let handle = std::thread::spawn(move || {
        let _ = escutar(socket, config, tx, parar_thread);
    });

    std::thread::sleep(Duration::from_millis(100));
    let emissor = UdpSocket::bind("0.0.0.0:0").expect("socket emissor");
    emissor
        .send_to(b"nao deveria passar", ("127.0.0.1", porta))
        .expect("envio");

    let recebido = rx.recv_timeout(Duration::from_millis(500));
    parar.store(true, Ordering::Relaxed);
    let _ = handle.join();

    assert!(
        recebido.is_err(),
        "o filtro deveria ter descartado a mensagem"
    );
}
