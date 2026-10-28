//! Descobre o hostname de IPs da rede, como o receptor faz para cada IP novo.
//! Útil para conferir no laboratório antes da captura:
//!
//! ```bash
//! cargo run --example hostname -- 192.168.0.10 192.168.0.11
//! ```

use std::net::Ipv4Addr;

use receptor_core::hostname::{descobrir, dns_reverso, mdns, netbios, ESPERA};

fn main() {
    let ips: Vec<Ipv4Addr> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    if ips.is_empty() {
        eprintln!("uso: cargo run --example hostname -- <ip> [ip...]");
        std::process::exit(2);
    }
    for ip in ips {
        println!("{ip}");
        println!("  NetBIOS:     {:?}", netbios((ip, 137).into(), ESPERA));
        println!("  mDNS:        {:?}", mdns(ip, (ip, 5353).into(), ESPERA));
        println!("  DNS reverso: {:?}", dns_reverso(ip));
        println!("  escolhido:   {:?}", descobrir(ip));
    }
}
