//! Teste do gerador de dossiê: produz um PDF válido com os dados fornecidos.

use receptor_core::dossie::{gerar, Dossie, FraseDossie, GrupoDossie};

#[test]
fn gera_um_pdf_valido() {
    let dossie = Dossie {
        inicio: "2026-10-18T02:00:00-03:00".to_string(),
        gerado_em: "2026-10-18T02:30:00-03:00".to_string(),
        total_mensagens: 24,
        grupos: vec![
            GrupoDossie {
                ip: "192.168.0.5".to_string(),
                nome: Some("Banco".to_string()),
                frases: vec![FraseDossie {
                    texto: "Seu patrimonio merece protecao".to_string(),
                    vezes: 5,
                    ultimo: "14:03".to_string(),
                    bruto: false,
                    alertas: String::new(),
                }],
            },
            GrupoDossie {
                ip: "192.168.0.2".to_string(),
                nome: None,
                frases: vec![FraseDossie {
                    texto: "Sua encomenda chegou".to_string(),
                    vezes: 3,
                    ultimo: "14:05".to_string(),
                    bruto: true,
                    alertas: String::new(),
                }],
            },
        ],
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
