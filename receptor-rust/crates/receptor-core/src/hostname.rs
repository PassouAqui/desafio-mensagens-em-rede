//! Nome da máquina (hostname) por trás de um IP.
//!
//! O datagrama UDP só traz IP e porta. O Wireshark mostra o nome porque as
//! máquinas o anunciam na rede; aqui o receptor pergunta diretamente ao IP,
//! pelos mesmos caminhos, nesta ordem:
//!
//! 1. **NetBIOS** (UDP 137): o nome do computador no Windows;
//! 2. **mDNS** (UDP 5353): o `nome.local` do macOS e do Linux (Avahi);
//! 3. **DNS reverso** do sistema: o nome que o roteador/DNS da rede registrou.
//!
//! As consultas rodam em segundo plano ([`Resolvedor`]) para não travar a
//! captura: quem não responde só fica sem nome.

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::mensagem::neutralizar;

/// Quanto cada consulta espera pela resposta.
pub const ESPERA: Duration = Duration::from_millis(700);
/// Consultas simultâneas (IPs diferentes ao mesmo tempo).
const TRABALHADORES: usize = 4;
/// Tamanho máximo do nome guardado (um nome maior é cortado).
const MAX_NOME: usize = 64;

/// Por onde o nome foi descoberto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fonte {
    NetBios,
    Mdns,
    DnsReverso,
}

impl Fonte {
    pub fn rotulo(self) -> &'static str {
        match self {
            Fonte::NetBios => "NetBIOS",
            Fonte::Mdns => "mDNS",
            Fonte::DnsReverso => "DNS reverso",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hostname {
    pub nome: String,
    pub fonte: Fonte,
}

/// Tenta descobrir o nome do IP pelos três caminhos. Bloqueia por até
/// 3 × [`ESPERA`] se ninguém responder.
pub fn descobrir(ip: Ipv4Addr) -> Option<Hostname> {
    let com = |fonte: Fonte| move |nome: String| Hostname { nome, fonte };
    netbios(SocketAddr::from((ip, 137)), ESPERA)
        .map(com(Fonte::NetBios))
        .or_else(|| mdns(ip, SocketAddr::from((ip, 5353)), ESPERA).map(com(Fonte::Mdns)))
        .or_else(|| dns_reverso(ip).map(com(Fonte::DnsReverso)))
}

/// Faz as consultas numa fila em segundo plano. Cada IP é consultado uma vez;
/// o resultado chega pelo canal devolvido em [`Resolvedor::novo`].
pub struct Resolvedor {
    tx: Sender<String>,
    pedidos: HashSet<String>,
}

impl Resolvedor {
    pub fn novo() -> (Self, Receiver<(String, Option<Hostname>)>) {
        let (tx, rx) = mpsc::channel::<String>();
        let (tx_resultado, rx_resultado) = mpsc::channel();
        let fila = Arc::new(Mutex::new(rx));
        for _ in 0..TRABALHADORES {
            let fila = Arc::clone(&fila);
            let tx_resultado = tx_resultado.clone();
            thread::spawn(move || loop {
                // O lock só vale para pegar o próximo IP; a consulta é fora dele.
                let proximo = fila.lock().unwrap_or_else(|e| e.into_inner()).recv();
                let Ok(ip) = proximo else {
                    return; // o Resolvedor foi descartado
                };
                let nome = ip.parse().ok().and_then(descobrir);
                if tx_resultado.send((ip, nome)).is_err() {
                    return;
                }
            });
        }
        let resolvedor = Self {
            tx,
            pedidos: HashSet::new(),
        };
        (resolvedor, rx_resultado)
    }

    /// Põe o IP na fila, se ele ainda não foi pedido.
    pub fn pedir(&mut self, ip: &str) {
        if self.pedidos.insert(ip.to_string()) {
            let _ = self.tx.send(ip.to_string());
        }
    }
}

/// Nome que veio da rede, sem caracteres de controle e com tamanho limitado.
fn limpar(nome: &str) -> Option<String> {
    let nome = neutralizar(nome.trim().trim_end_matches('.'));
    let nome: String = nome.chars().take(MAX_NOME).collect();
    (!nome.is_empty()).then_some(nome)
}

/// Envia `consulta` para `destino` e devolve a primeira resposta que vier
/// desse mesmo IP com o mesmo ID.
fn perguntar(consulta: &[u8], destino: SocketAddr, espera: Duration) -> Option<Vec<u8>> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.set_read_timeout(Some(espera)).ok()?;
    socket.send_to(consulta, destino).ok()?;
    let mut buf = [0u8; 1500];
    let limite = std::time::Instant::now() + espera;
    while std::time::Instant::now() < limite {
        let (n, origem) = socket.recv_from(&mut buf).ok()?;
        if origem.ip() == destino.ip() && n >= 12 && buf[..2] == consulta[..2] {
            return Some(buf[..n].to_vec());
        }
    }
    None
}

/// ID de 16 bits para a consulta (não precisa ser imprevisível).
fn id_consulta() -> [u8; 2] {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.subsec_nanos());
    ((nanos as u16) | 1).to_be_bytes()
}

// ---------------------------------------------------------------- NetBIOS ---

/// Pergunta ao IP a tabela de nomes NetBIOS (NBSTAT) e devolve o nome do
/// computador (o primeiro nome único com sufixo 0x00).
pub fn netbios(destino: SocketAddr, espera: Duration) -> Option<String> {
    let resposta = perguntar(&consulta_netbios(id_consulta()), destino, espera)?;
    nome_netbios(&resposta)
}

/// Consulta NBSTAT do nome "*" (RFC 1002, 4.2.17).
pub fn consulta_netbios(id: [u8; 2]) -> Vec<u8> {
    let mut p = Vec::with_capacity(50);
    p.extend_from_slice(&id);
    p.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 0, 0, 0]); // flags, 1 pergunta
    p.push(32);
    let mut nome = [0u8; 16];
    nome[0] = b'*';
    for b in nome {
        p.push(b'A' + (b >> 4));
        p.push(b'A' + (b & 0x0f));
    }
    p.push(0);
    p.extend_from_slice(&[0x00, 0x21, 0x00, 0x01]); // NBSTAT, IN
    p
}

/// Nome do computador numa resposta NBSTAT.
pub fn nome_netbios(r: &[u8]) -> Option<String> {
    let mut pos = pular_perguntas(r)?;
    if contagem(r, 6)? == 0 {
        return None;
    }
    pos = pular_nome(r, pos)?;
    let tipo = u16::from_be_bytes([*r.get(pos)?, *r.get(pos + 1)?]);
    if tipo != 0x21 {
        return None;
    }
    pos += 10; // tipo, classe, TTL, tamanho
    let total = *r.get(pos)? as usize;
    pos += 1;
    (0..total).find_map(|i| {
        let entrada = r.get(pos + i * 18..pos + i * 18 + 18)?;
        let sufixo = entrada[15];
        let grupo = entrada[16] & 0x80 != 0;
        (sufixo == 0x00 && !grupo)
            .then(|| limpar(&String::from_utf8_lossy(&entrada[..15])))
            .flatten()
    })
}

// ------------------------------------------------------------------- mDNS ---

/// Pergunta ao próprio IP (unicast, porta 5353) o PTR do endereço reverso.
pub fn mdns(ip: Ipv4Addr, destino: SocketAddr, espera: Duration) -> Option<String> {
    let resposta = perguntar(&consulta_ptr(id_consulta(), ip), destino, espera)?;
    nome_ptr(&resposta)
}

/// Consulta PTR de `d.c.b.a.in-addr.arpa`.
pub fn consulta_ptr(id: [u8; 2], ip: Ipv4Addr) -> Vec<u8> {
    let mut p = Vec::with_capacity(48);
    p.extend_from_slice(&id);
    p.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    let o = ip.octets();
    for parte in [
        o[3].to_string(),
        o[2].to_string(),
        o[1].to_string(),
        o[0].to_string(),
        "in-addr".into(),
        "arpa".into(),
    ] {
        p.push(parte.len() as u8);
        p.extend_from_slice(parte.as_bytes());
    }
    p.push(0);
    p.extend_from_slice(&[0x00, 0x0c, 0x00, 0x01]); // PTR, IN
    p
}

/// Primeiro registro PTR das respostas.
pub fn nome_ptr(r: &[u8]) -> Option<String> {
    let mut pos = pular_perguntas(r)?;
    for _ in 0..contagem(r, 6)? {
        pos = pular_nome(r, pos)?;
        let tipo = u16::from_be_bytes([*r.get(pos)?, *r.get(pos + 1)?]);
        let tamanho = u16::from_be_bytes([*r.get(pos + 8)?, *r.get(pos + 9)?]) as usize;
        pos += 10;
        if tipo == 12 {
            return limpar(&ler_nome(r, pos)?);
        }
        pos += tamanho;
    }
    None
}

// ---------------------------------------------------- formato do DNS ---

fn contagem(r: &[u8], pos: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*r.get(pos)?, *r.get(pos + 1)?]))
}

/// Posição logo depois da seção de perguntas.
fn pular_perguntas(r: &[u8]) -> Option<usize> {
    let mut pos = 12;
    for _ in 0..contagem(r, 4)? {
        pos = pular_nome(r, pos)? + 4;
    }
    Some(pos)
}

/// Posição logo depois do nome que começa em `pos`.
fn pular_nome(r: &[u8], mut pos: usize) -> Option<usize> {
    loop {
        let tamanho = *r.get(pos)?;
        match tamanho {
            0 => return Some(pos + 1),
            t if t & 0xc0 == 0xc0 => return Some(pos + 2),
            t => pos += 1 + t as usize,
        }
    }
}

/// Lê um nome DNS (com compressão) a partir de `pos`, como `a.b.c`.
fn ler_nome(r: &[u8], mut pos: usize) -> Option<String> {
    let mut partes = Vec::new();
    // Limite de saltos: um pacote malicioso pode apontar para si mesmo.
    for _ in 0..64 {
        let tamanho = *r.get(pos)?;
        match tamanho {
            0 => return Some(partes.join(".")),
            t if t & 0xc0 == 0xc0 => {
                pos = (((t & 0x3f) as usize) << 8) | *r.get(pos + 1)? as usize;
            }
            t => {
                let parte = r.get(pos + 1..pos + 1 + t as usize)?;
                partes.push(String::from_utf8_lossy(parte).into_owned());
                pos += 1 + t as usize;
            }
        }
    }
    None
}

// ------------------------------------------------------------ DNS reverso ---

/// Nome que o resolvedor do sistema dá ao IP (`None` se não houver registro).
pub fn dns_reverso(ip: Ipv4Addr) -> Option<String> {
    sistema::getnameinfo(ip).and_then(|nome| {
        // Sem registro, alguns sistemas devolvem o próprio IP como texto.
        (nome.parse::<IpAddr>().is_err())
            .then(|| limpar(&nome))
            .flatten()
    })
}

#[cfg(unix)]
mod sistema {
    use std::ffi::CStr;
    use std::net::Ipv4Addr;

    pub fn getnameinfo(ip: Ipv4Addr) -> Option<String> {
        // SAFETY: `endereco` é um sockaddr_in válido do tamanho informado e
        // `nome` tem o tamanho informado; getnameinfo termina o texto com \0.
        unsafe {
            let mut endereco: libc::sockaddr_in = std::mem::zeroed();
            endereco.sin_family = libc::AF_INET as libc::sa_family_t;
            endereco.sin_addr.s_addr = u32::from_ne_bytes(ip.octets());
            let mut nome = [0 as libc::c_char; 256];
            let r = libc::getnameinfo(
                (&endereco as *const libc::sockaddr_in).cast::<libc::sockaddr>(),
                std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
                nome.as_mut_ptr(),
                nome.len() as libc::socklen_t,
                std::ptr::null_mut(),
                0,
                libc::NI_NAMEREQD,
            );
            (r == 0).then(|| CStr::from_ptr(nome.as_ptr()).to_string_lossy().into_owned())
        }
    }
}

#[cfg(windows)]
mod sistema {
    use std::ffi::CStr;
    use std::net::Ipv4Addr;

    use windows_sys::Win32::Networking::WinSock::{
        getnameinfo as gni, AF_INET, IN_ADDR, IN_ADDR_0, NI_NAMEREQD, SOCKADDR, SOCKADDR_IN,
    };

    pub fn getnameinfo(ip: Ipv4Addr) -> Option<String> {
        // O Winsock já foi iniciado pela std ao criar os sockets da captura e
        // das consultas NetBIOS/mDNS feitas antes desta.
        // SAFETY: mesmo contrato da versão unix.
        unsafe {
            let mut endereco: SOCKADDR_IN = std::mem::zeroed();
            endereco.sin_family = AF_INET;
            endereco.sin_addr = IN_ADDR {
                S_un: IN_ADDR_0 {
                    S_addr: u32::from_ne_bytes(ip.octets()),
                },
            };
            let mut nome = [0u8; 256];
            let r = gni(
                (&endereco as *const SOCKADDR_IN).cast::<SOCKADDR>(),
                std::mem::size_of::<SOCKADDR_IN>() as i32,
                nome.as_mut_ptr(),
                nome.len() as u32,
                std::ptr::null_mut(),
                0,
                NI_NAMEREQD as i32,
            );
            (r == 0).then(|| {
                CStr::from_ptr(nome.as_ptr().cast())
                    .to_string_lossy()
                    .into_owned()
            })
        }
    }
}

#[cfg(not(any(unix, windows)))]
mod sistema {
    pub fn getnameinfo(_ip: std::net::Ipv4Addr) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Resposta NBSTAT com um nome de grupo e o nome do computador.
    fn resposta_netbios(id: [u8; 2]) -> Vec<u8> {
        let mut r = Vec::new();
        r.extend_from_slice(&id);
        r.extend_from_slice(&[0x84, 0x00, 0, 0, 0, 1, 0, 0, 0, 0]);
        let consulta = consulta_netbios(id);
        r.extend_from_slice(&consulta[12..12 + 34]); // o mesmo nome "*"
        r.extend_from_slice(&[0x00, 0x21, 0x00, 0x01, 0, 0, 0, 0]);
        let entradas = [("WORKGROUP", 0x00u8, 0x84u8), ("LAB-PC07", 0x00, 0x04)];
        let tamanho = 1 + entradas.len() * 18 + 46;
        r.extend_from_slice(&(tamanho as u16).to_be_bytes());
        r.push(entradas.len() as u8);
        for (nome, sufixo, flags) in entradas {
            let mut campo = [b' '; 15];
            campo[..nome.len()].copy_from_slice(nome.as_bytes());
            r.extend_from_slice(&campo);
            r.push(sufixo);
            r.extend_from_slice(&[flags, 0]);
        }
        r.extend_from_slice(&[0; 46]); // estatísticas (MAC etc.)
        r
    }

    #[test]
    fn consulta_netbios_codifica_o_nome_asterisco() {
        let c = consulta_netbios([0x12, 0x34]);
        assert_eq!(c.len(), 50);
        assert_eq!(&c[12..15], &[32, b'C', b'K']);
        assert!(c[15..45].iter().all(|&b| b == b'A'));
        assert_eq!(&c[46..], &[0x00, 0x21, 0x00, 0x01]);
    }

    #[test]
    fn le_o_nome_do_computador_e_ignora_o_grupo() {
        assert_eq!(
            nome_netbios(&resposta_netbios([1, 2])).as_deref(),
            Some("LAB-PC07")
        );
    }

    #[test]
    fn resposta_cortada_nao_entra_em_panico() {
        let r = resposta_netbios([1, 2]);
        for n in 0..r.len() {
            let _ = nome_netbios(&r[..n]);
            let _ = nome_ptr(&r[..n]);
        }
    }

    /// Resposta PTR com a pergunta repetida e o nome comprimido.
    fn resposta_ptr(id: [u8; 2], ip: Ipv4Addr) -> Vec<u8> {
        let consulta = consulta_ptr(id, ip);
        let mut r = consulta.clone();
        r[2] = 0x84;
        r[7] = 1; // 1 resposta
        r.extend_from_slice(&[0xc0, 0x0c, 0x00, 0x0c, 0x00, 0x01, 0, 0, 0, 120]);
        let rdata = [&[9u8][..], b"MacBook-J", &[5], b"local", &[0]].concat();
        r.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
        r.extend_from_slice(&rdata);
        r
    }

    #[test]
    fn consulta_ptr_usa_o_endereco_invertido() {
        let c = consulta_ptr([0, 1], Ipv4Addr::new(192, 168, 0, 15));
        let nome = ler_nome(&c, 12).unwrap();
        assert_eq!(nome, "15.0.168.192.in-addr.arpa");
    }

    #[test]
    fn le_o_ptr_da_resposta() {
        let r = resposta_ptr([0, 1], Ipv4Addr::new(10, 0, 0, 5));
        assert_eq!(nome_ptr(&r).as_deref(), Some("MacBook-J.local"));
    }

    #[test]
    fn ponteiro_em_ciclo_nao_trava() {
        let mut r = vec![0u8; 12];
        r.extend_from_slice(&[0xc0, 12]);
        assert_eq!(ler_nome(&r, 12), None);
    }

    #[test]
    fn nome_com_controle_e_neutralizado() {
        assert_eq!(limpar("pc\x1b[31m").as_deref(), Some(r"pc\x1b[31m"));
        assert_eq!(limpar("  ."), None);
    }

    /// Responde as consultas num socket local, como uma máquina da rede faria.
    fn responder(resposta: impl Fn(&[u8]) -> Vec<u8> + Send + 'static) -> SocketAddr {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let endereco = socket.local_addr().unwrap();
        thread::spawn(move || {
            let mut buf = [0u8; 512];
            if let Ok((n, origem)) = socket.recv_from(&mut buf) {
                let _ = socket.send_to(&resposta(&buf[..n]), origem);
            }
        });
        endereco
    }

    #[test]
    fn netbios_e_mdns_pela_rede() {
        let destino = responder(|c| resposta_netbios([c[0], c[1]]));
        assert_eq!(netbios(destino, ESPERA).as_deref(), Some("LAB-PC07"));

        let ip = Ipv4Addr::new(127, 0, 0, 1);
        let destino = responder(move |c| resposta_ptr([c[0], c[1]], ip));
        assert_eq!(
            mdns(ip, destino, ESPERA).as_deref(),
            Some("MacBook-J.local")
        );
    }

    #[test]
    fn resposta_com_outro_id_e_ignorada() {
        let destino = responder(|_| resposta_netbios([0xff, 0xfe]));
        assert_eq!(netbios(destino, Duration::from_millis(300)), None);
    }
}
