//! Socket UDP que recebe o broadcast e envia cada mensagem por um canal.

use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

use socket2::{Domain, Protocol, Socket, Type};

use crate::config::Config;
use crate::error::ErroReceptor;
use crate::mensagem::{extrair, Mensagem};
use crate::tempo::horario_iso;

/// Cria o socket UDP já pronto para receber broadcast na porta dada.
///
/// `set_reuse_address` permite dividir a porta; `set_broadcast` habilita o
/// recebimento de pacotes de broadcast; o timeout de leitura deixa o laço de
/// captura checar periodicamente o sinal de parada.
pub fn criar_socket(porta: u16) -> Result<UdpSocket, ErroReceptor> {
    criar_socket_io(porta).map_err(|origem| ErroReceptor::Escuta { porta, origem })
}

fn criar_socket_io(porta: u16) -> std::io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    socket.set_broadcast(true)?;
    socket.set_read_timeout(Some(Duration::from_millis(500)))?;
    let addr: SocketAddr = SocketAddr::from(([0, 0, 0, 0], porta));
    socket.bind(&addr.into())?;
    Ok(socket.into())
}

/// Laço de recebimento. Roda em uma thread; encerra quando `parar` vira `true`.
pub fn escutar(
    socket: UdpSocket,
    config: Config,
    tx: Sender<Mensagem>,
    parar: Arc<AtomicBool>,
) -> Result<(), ErroReceptor> {
    let mut buf = [0u8; 65535];
    while !parar.load(Ordering::Relaxed) {
        let (n, origem) = match socket.recv_from(&mut buf) {
            Ok(v) => v,
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue; // só o timeout; volta a checar `parar`
            }
            Err(e) => return Err(e.into()),
        };

        let ip = origem.ip().to_string();
        if let Some(f) = &config.filtro_ip {
            if !f.is_empty() && &ip != f {
                continue;
            }
        }

        let bruto = String::from_utf8_lossy(&buf[..n]).trim().to_string();
        if bruto.is_empty() {
            continue;
        }

        let (texto, tipo) = extrair(&bruto);
        let msg = Mensagem {
            origem: format!("{}:{}", ip, origem.port()),
            ip_origem: ip,
            texto,
            tipo,
            horario: horario_iso(config.offset_horas),
        };
        if tx.send(msg).is_err() {
            return Ok(()); // o outro lado do canal fechou: parada normal
        }
    }
    Ok(())
}
