//! Geração do dossiê em PDF: um resumo da captura (grupos, identificações e
//! frases) para você entregar/arquivar ao terminar.

use std::path::Path;

use printpdf::{
    BuiltinFont, Mm, Op, PdfDocument, PdfFontHandle, PdfPage, PdfParseErrorSeverity,
    PdfSaveOptions, Point, Pt, TextItem,
};

use crate::error::ErroReceptor;

/// Uma frase distinta de um grupo.
pub struct FraseDossie {
    pub texto: String,
    pub vezes: u32,
    pub ultimo: String,
    pub bruto: bool,
    /// Rótulos dos alertas (ver [`crate::mensagem::rotulos`]); vazio se nenhum.
    pub alertas: String,
}

/// Um grupo identificado (todos os IPs com o mesmo nome) ou um IP sem nome,
/// e suas frases.
pub struct GrupoDossie {
    /// `None` para um IP ainda não identificado.
    pub nome: Option<String>,
    /// IPs do grupo, com o hostname quando conhecido ("10.0.0.5 (LAB-PC07)").
    pub ips: Vec<String>,
    pub frases: Vec<FraseDossie>,
}

/// Todos os dados do dossiê.
pub struct Dossie {
    pub inicio: String,
    pub gerado_em: String,
    pub total_mensagens: u64,
    pub total_ips: usize,
    pub grupos: Vec<GrupoDossie>,
    /// IPs que parecem ser do mesmo grupo e ainda não foram juntados.
    pub sugestoes: Vec<String>,
}

const LARGURA: f32 = 210.0; // A4 retrato (mm)
const ALTURA: f32 = 297.0;
const MARGEM_X: f32 = 15.0;
const TOPO: f32 = 285.0;
const RODAPE: f32 = 15.0;

/// Gera o PDF do dossiê no caminho dado.
pub fn gerar(caminho: &Path, dossie: &Dossie) -> Result<(), ErroReceptor> {
    let normal = BuiltinFont::Helvetica;
    let negrito = BuiltinFont::HelveticaBold;

    let mut paginas = Vec::new();
    let mut ops = Vec::new();
    let mut y = TOPO;

    escrever(
        &mut ops,
        "Dossie — Desafio de mensagens em rede",
        18.0,
        y,
        negrito,
    );
    y -= 9.0;
    escrever(
        &mut ops,
        &format!(
            "Periodo da captura: de {} ate {}",
            dossie.inicio, dossie.gerado_em
        ),
        10.0,
        y,
        normal,
    );
    y -= 7.0;
    let identificados = dossie.grupos.iter().filter(|g| g.nome.is_some()).count();
    escrever(
        &mut ops,
        &format!(
            "Total de mensagens: {}    IPs: {}    Grupos identificados: {}",
            dossie.total_mensagens, dossie.total_ips, identificados
        ),
        10.0,
        y,
        normal,
    );
    y -= 10.0;

    for grupo in &dossie.grupos {
        if y < RODAPE + 20.0 {
            paginas.push(nova_pagina(std::mem::take(&mut ops)));
            y = TOPO;
        }
        let cabecalho = match &grupo.nome {
            Some(n) => n.clone(),
            None => format!("IP {}  —  (nao identificado)", grupo.ips.join(", ")),
        };
        escrever(&mut ops, &truncar(&cabecalho, 80), 12.0, y, negrito);
        y -= 6.5;
        if grupo.nome.is_some() {
            let rotulo = if grupo.ips.len() == 1 { "IP" } else { "IPs" };
            let ips = format!("  {rotulo}: {}", grupo.ips.join(", "));
            escrever(&mut ops, &truncar(&ips, 110), 10.0, y, normal);
            y -= 5.5;
        }

        for fr in &grupo.frases {
            if y < RODAPE {
                paginas.push(nova_pagina(std::mem::take(&mut ops)));
                y = TOPO;
            }
            let marca = if fr.bruto { "[bruto] " } else { "" };
            let alerta = if fr.alertas.is_empty() {
                String::new()
            } else {
                format!("  [ALERTA: {}]", fr.alertas)
            };
            let linha = format!(
                "  - [{}] (x{}) {marca}{}{alerta}",
                fr.ultimo,
                fr.vezes,
                truncar(&fr.texto, 95)
            );
            escrever(&mut ops, &linha, 10.0, y, normal);
            y -= 5.5;
        }
        y -= 4.0;
    }

    if !dossie.sugestoes.is_empty() {
        if y < RODAPE + 20.0 {
            paginas.push(nova_pagina(std::mem::take(&mut ops)));
            y = TOPO;
        }
        escrever(
            &mut ops,
            "Possiveis mesmos grupos (a conferir)",
            12.0,
            y,
            negrito,
        );
        y -= 6.5;
        for sugestao in &dossie.sugestoes {
            if y < RODAPE {
                paginas.push(nova_pagina(std::mem::take(&mut ops)));
                y = TOPO;
            }
            escrever(
                &mut ops,
                &format!("  - {}", truncar(sugestao, 105)),
                10.0,
                y,
                normal,
            );
            y -= 5.5;
        }
    }
    paginas.push(nova_pagina(ops));

    let mut avisos = Vec::new();
    let bytes = PdfDocument::new("Dossie")
        .with_pages(paginas)
        .save(&PdfSaveOptions::default(), &mut avisos);
    if let Some(erro) = avisos
        .iter()
        .find(|a| a.severity == PdfParseErrorSeverity::Error)
    {
        return Err(ErroReceptor::Pdf(erro.msg.clone()));
    }

    std::fs::write(caminho, bytes).map_err(|origem| ErroReceptor::Arquivo {
        caminho: caminho.display().to_string(),
        origem,
    })
}

/// Escreve uma linha de texto na altura `y` (mm), a partir da margem esquerda.
fn escrever(ops: &mut Vec<Op>, texto: &str, tamanho: f32, y: f32, fonte: BuiltinFont) {
    ops.extend([
        Op::StartTextSection,
        Op::SetTextCursor {
            pos: Point::new(Mm(MARGEM_X), Mm(y)),
        },
        Op::SetFont {
            font: PdfFontHandle::Builtin(fonte),
            size: Pt(tamanho),
        },
        Op::ShowText {
            items: vec![TextItem::Text(texto.to_string())],
        },
        Op::EndTextSection,
    ]);
}

/// Fecha uma página A4 com as operações acumuladas.
fn nova_pagina(ops: Vec<Op>) -> PdfPage {
    PdfPage::new(Mm(LARGURA), Mm(ALTURA), ops)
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
