//! Teste do gerador de dossiê: produz um PDF válido com os dados fornecidos.

use receptor_core::dossie::{gerar, Dossie, FraseDossie, GrupoDossie};

#[test]
fn gera_um_pdf_valido() {
    let dossie = Dossie {
        inicio: "2026-10-18T02:00:00-03:00".to_string(),
        gerado_em: "2026-10-18T02:30:00-03:00".to_string(),
        total_mensagens: 24,
        total_ips: 3,
        grupos: vec![
            GrupoDossie {
                nome: Some("Banco".to_string()),
                ips: vec![
                    "192.168.0.5 (LAB-PC05)".to_string(),
                    "192.168.0.6".to_string(),
                ],
                frases: vec![FraseDossie {
                    texto: "Seu patrimonio merece protecao".to_string(),
                    vezes: 5,
                    ultimo: "14:03".to_string(),
                    bruto: false,
                    alertas: String::new(),
                }],
            },
            GrupoDossie {
                nome: None,
                ips: vec!["192.168.0.2".to_string()],
                frases: vec![FraseDossie {
                    texto: "Sua encomenda chegou".to_string(),
                    vezes: 3,
                    ultimo: "14:05".to_string(),
                    bruto: true,
                    alertas: String::new(),
                }],
            },
        ],
        sugestoes: vec!["192.168.0.2 e 192.168.0.9: 2 frases parecidas".to_string()],
    };

    let caminho = std::env::temp_dir().join("dossie_teste_receptor.pdf");
    gerar(&caminho, &dossie).expect("gerar o PDF");

    let bytes = std::fs::read(&caminho).expect("ler o PDF");
    assert!(bytes.starts_with(b"%PDF"), "não começa com %PDF");
    assert!(
        bytes.len() > 1000,
        "PDF muito pequeno: {} bytes",
        bytes.len()
    );

    let _ = std::fs::remove_file(&caminho);
}
