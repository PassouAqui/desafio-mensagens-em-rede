//! Teste de integração do emissor de teste: um ouvinte UDP recebe as frases
//! transmitidas, e o canal reporta cada envio.

use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use receptor_core::emissor::{criar_socket, transmitir, FRASES};

#[test]
fn emissor_transmite_e_reporta() {
    let porta = 49_701;
    let ouvinte = UdpSocket::bind(("0.0.0.0", porta)).expect("ouvinte");
    ouvinte
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();

    let socket = criar_socket().expect("socket emissor");
    let (tx, rx) = mpsc::channel();
    let parar = Arc::new(AtomicBool::new(false));
    let parar_thread = parar.clone();
    let frases: Vec<String> = FRASES.iter().map(|s| s.to_string()).collect();
    let handle = std::thread::spawn(move || {
        transmitir(
            socket,
            format!("127.0.0.1:{porta}"),
            Duration::from_millis(50),
            frases,
            tx,
            parar_thread,
        );
    });

    let mut buf = [0u8; 2048];
    let (n, _) = ouvinte.recv_from(&mut buf).expect("nenhum pacote chegou");
    let recebido = String::from_utf8_lossy(&buf[..n]).to_string();
    let reportado = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("o canal não reportou o envio");

    parar.store(true, Ordering::Relaxed);
    let _ = handle.join();

    assert!(FRASES.contains(&recebido.as_str()), "recebido: {recebido}");
    assert!(
        FRASES.contains(&reportado.as_str()),
        "reportado: {reportado}"
    );
}
