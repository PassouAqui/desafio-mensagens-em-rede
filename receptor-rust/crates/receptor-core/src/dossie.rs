//! Geração do dossiê em PDF: um resumo da captura (grupos, identificações e
//! frases) para você entregar/arquivar ao terminar.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use printpdf::{BuiltinFont, Mm, PdfDocument};

use crate::error::ErroReceptor;

/// Uma frase distinta de um grupo.
pub struct FraseDossie {
    pub texto: String,
    pub vezes: u32,
    pub ultimo: String,
    pub bruto: bool,
}

/// Um grupo (IP de origem) e suas frases.
pub struct GrupoDossie {
    pub ip: String,
    pub nome: Option<String>,
    pub frases: Vec<FraseDossie>,
}

/// Todos os dados do dossiê.
pub struct Dossie {
    pub inicio: String,
    pub gerado_em: String,
    pub total_mensagens: u64,
    pub grupos: Vec<GrupoDossie>,
}

const LARGURA: f32 = 210.0; // A4 retrato (mm)
const ALTURA: f32 = 297.0;
const MARGEM_X: f32 = 15.0;
const TOPO: f32 = 285.0;
const RODAPE: f32 = 15.0;

/// Gera o PDF do dossiê no caminho dado.
pub fn gerar(caminho: &Path, dossie: &Dossie) -> Result<(), ErroReceptor> {
    let erro_pdf = |e: printpdf::Error| ErroReceptor::Pdf(e.to_string());

    let (doc, pagina, camada) = PdfDocument::new("Dossie", Mm(LARGURA), Mm(ALTURA), "camada");
    let normal = doc
        .add_builtin_font(BuiltinFont::Helvetica)
        .map_err(erro_pdf)?;
    let negrito = doc
        .add_builtin_font(BuiltinFont::HelveticaBold)
        .map_err(erro_pdf)?;

    let mut camada_atual = doc.get_page(pagina).get_layer(camada);
    let mut y = TOPO;

    camada_atual.use_text(
        "Dossie — Desafio de mensagens em rede",
        18.0,
        Mm(MARGEM_X),
        Mm(y),
        &negrito,
    );
    y -= 9.0;
    camada_atual.use_text(
        format!(
            "Periodo da captura: de {} ate {}",
            dossie.inicio, dossie.gerado_em
        ),
        10.0,
        Mm(MARGEM_X),
        Mm(y),
        &normal,
    );
    y -= 7.0;
    let identificados = dossie.grupos.iter().filter(|g| g.nome.is_some()).count();
    camada_atual.use_text(
        format!(
            "Total de mensagens: {}    IPs: {}    Identificados: {}",
            dossie.total_mensagens,
            dossie.grupos.len(),
            identificados
        ),
        10.0,
        Mm(MARGEM_X),
        Mm(y),
        &normal,
    );
    y -= 10.0;

    for grupo in &dossie.grupos {
        if y < RODAPE + 20.0 {
            let (p, c) = doc.add_page(Mm(LARGURA), Mm(ALTURA), "camada");
            camada_atual = doc.get_page(p).get_layer(c);
            y = TOPO;
        }
        let cabecalho = match &grupo.nome {
            Some(n) => format!("IP {}  —  {}", grupo.ip, n),
            None => format!("IP {}  —  (nao identificado)", grupo.ip),
        };
        camada_atual.use_text(cabecalho, 12.0, Mm(MARGEM_X), Mm(y), &negrito);
        y -= 6.5;

        for fr in &grupo.frases {
            if y < RODAPE {
                let (p, c) = doc.add_page(Mm(LARGURA), Mm(ALTURA), "camada");
                camada_atual = doc.get_page(p).get_layer(c);
                y = TOPO;
            }
            let marca = if fr.bruto { "[bruto] " } else { "" };
            let linha = format!(
                "  - [{}] (x{}) {marca}{}",
                fr.ultimo,
                fr.vezes,
                truncar(&fr.texto, 95)
            );
            camada_atual.use_text(linha, 10.0, Mm(MARGEM_X), Mm(y), &normal);
            y -= 5.5;
        }
        y -= 4.0;
    }

    let arquivo = File::create(caminho).map_err(|origem| ErroReceptor::Arquivo {
        caminho: caminho.display().to_string(),
        origem,
    })?;
    doc.save(&mut BufWriter::new(arquivo)).map_err(erro_pdf)?;
    Ok(())
}

/// Corta um texto muito longo para caber na linha do PDF.
fn truncar(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let corte: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{corte}…")
    }
}
