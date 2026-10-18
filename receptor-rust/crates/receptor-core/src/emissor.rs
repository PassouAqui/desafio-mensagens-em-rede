//! Emissor DE TESTE: transmite frases por UDP broadcast, só para brincar com o
//! receptor em casa (sem o switch do laboratório). O emissor real do desafio é
//! feito à parte — este aqui é apenas uma fonte de mensagens para testar.

use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

use crate::error::ErroReceptor;

/// Mistura de frases com pistas e neutras, no espírito do desafio.
pub const FRASES: &[&str] = &[
    "Seu patrimonio merece protecao", // pista: banco
    "Hoje o ceu esta muito bonito",
    "Seu futuro financeiro comeca agora", // pista: banco
    "Alguem viu o jogo de ontem a noite?",
    "Investir e plantar para colher amanha", // pista: banco
    "O cafe da manha de hoje estava otimo",
    "Reuniao remarcada, confiram a agenda",
    "Playlist nova no repeat o dia inteiro",
];

/// Cria um socket pronto para enviar em broadcast.
pub fn criar_socket() -> Result<UdpSocket, ErroReceptor> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_broadcast(true)?;
    Ok(socket)
}

/// Laço de envio: uma frase por vez, no intervalo dado, até `parar` virar true.
/// Usa a lista `frases` informada; reporta cada frase enviada pelo canal `tx`.
pub fn transmitir(
    socket: UdpSocket,
    destino: String,
    intervalo: Duration,
    frases: Vec<String>,
    tx: Sender<String>,
    parar: Arc<AtomicBool>,
) {
    if frases.is_empty() {
        return; // nada para enviar
    }
    let mut i = 0usize;
    while !parar.load(Ordering::Relaxed) {
        let frase = &frases[i % frases.len()];
        if socket.send_to(frase.as_bytes(), &destino).is_ok() && tx.send(frase.clone()).is_err() {
            break; // o outro lado do canal fechou
        }
        i += 1;
        dormir_reagindo(intervalo, &parar);
    }
}

/// Dorme `total`, mas acorda rápido se `parar` for acionado no meio.
fn dormir_reagindo(total: Duration, parar: &Arc<AtomicBool>) {
    let passo = Duration::from_millis(100);
    let mut restante = total;
    while restante > Duration::ZERO && !parar.load(Ordering::Relaxed) {
        let d = restante.min(passo);
        std::thread::sleep(d);
        restante -= d;
    }
}
