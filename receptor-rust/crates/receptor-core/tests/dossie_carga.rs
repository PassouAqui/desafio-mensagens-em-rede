//! Teste de carga do dossiê: uma captura grande (20 mil frases, como numa
//! inundação de mensagens) precisa gerar o PDF rápido, com todas as páginas, e
//! gerar várias vezes seguidas não pode acumular memória.
//!
//! Fica num arquivo próprio para rodar em um processo separado: a medição de
//! memória não é afetada pelos outros testes.

use std::time::{Duration, Instant};

use receptor_core::dossie::{gerar, Dossie, FraseDossie, GrupoDossie};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

const FRASES: u32 = 20_000;
/// Folga generosa: em release leva ~60 ms; o teste roda sem otimização no CI.
const TEMPO_MAXIMO: Duration = Duration::from_secs(10);
/// Quanto a memória pode crescer entre a 1ª e a última geração.
const CRESCIMENTO_MAXIMO: u64 = 15 * 1024 * 1024;

fn dossie_grande() -> Dossie {
    let frases = (0..FRASES)
        .map(|i| FraseDossie {
            texto: format!("Frase de carga numero {i} com acentuação"),
            vezes: 1,
            ultimo: "2026-10-19T18:00:00-03:00".to_string(),
            bruto: i % 10 == 0,
            alertas: String::new(),
        })
        .collect();
    Dossie {
        inicio: "2026-10-19T17:00:00-03:00".to_string(),
        gerado_em: "2026-10-19T18:00:00-03:00".to_string(),
        total_mensagens: u64::from(FRASES),
        total_ips: 1,
        sugestoes: Vec::new(),
        grupos: vec![GrupoDossie {
            nome: Some("Inundacao".to_string()),
            ips: vec!["127.0.0.1".to_string()],
            frases,
        }],
    }
}

/// Memória residente do próprio processo, em bytes.
fn memoria_do_processo(sistema: &mut System) -> u64 {
    let pid = sysinfo::get_current_pid().expect("pid do teste");
    sistema.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    sistema.process(pid).expect("processo do teste").memory()
}

/// Número de páginas declarado na árvore de páginas (`/Count N`).
fn paginas(pdf: &[u8]) -> usize {
    let texto = String::from_utf8_lossy(pdf);
    let depois = texto.split("/Count ").nth(1).expect("PDF sem /Count");
    let numero: String = depois.chars().take_while(char::is_ascii_digit).collect();
    numero.parse().expect("/Count não é número")
}

#[test]
fn dossie_grande_e_rapido_completo_e_sem_acumular_memoria() {
    let dossie = dossie_grande();
    let caminho = std::env::temp_dir().join("dossie_carga_receptor.pdf");
    let mut sistema = System::new();
    let mut memorias = Vec::new();

    for rodada in 1..=3 {
        let inicio = Instant::now();
        gerar(&caminho, &dossie).expect("gerar o PDF");
        let tempo = inicio.elapsed();
        assert!(
            tempo < TEMPO_MAXIMO,
            "rodada {rodada}: levou {tempo:?} (máximo {TEMPO_MAXIMO:?})"
        );

        let bytes = std::fs::read(&caminho).expect("ler o PDF");
        assert!(
            bytes.starts_with(b"%PDF"),
            "rodada {rodada}: não começa com %PDF"
        );
        // ~50 linhas por página A4: 20 mil frases dão ~400 páginas.
        let total = paginas(&bytes);
        assert!(
            (380..=420).contains(&total),
            "rodada {rodada}: {total} páginas, esperado ~400"
        );

        memorias.push(memoria_do_processo(&mut sistema));
    }

    let crescimento = memorias[2].saturating_sub(memorias[0]);
    assert!(
        crescimento <= CRESCIMENTO_MAXIMO,
        "memória cresceu {} MB entre a 1ª e a 3ª geração ({memorias:?})",
        crescimento / (1024 * 1024)
    );

    let _ = std::fs::remove_file(&caminho);
}
