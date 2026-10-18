//! Gravação das mensagens em CSV, uma linha por mensagem.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

use crate::mensagem::Mensagem;

pub struct Csv {
    arquivo: File,
}

impl Csv {
    /// Cria (ou sobrescreve) o CSV e escreve o cabeçalho.
    pub fn novo(caminho: &Path) -> std::io::Result<Self> {
        let mut arquivo = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(caminho)?;
        writeln!(arquivo, "ip_origem;origem;mensagem;tipo;horario")?;
        arquivo.flush()?;
        Ok(Self { arquivo })
    }

    /// Acrescenta uma mensagem e grava na hora (não perde nada se fechar).
    pub fn gravar(&mut self, m: &Mensagem) -> std::io::Result<()> {
        writeln!(
            self.arquivo,
            "{};{};{};{};{}",
            csv_safe(&m.ip_origem),
            csv_safe(&m.origem),
            csv_safe(&m.texto),
            m.tipo.rotulo(),
            m.horario
        )?;
        self.arquivo.flush()
    }
}

/// Evita quebra de CSV e injeção de fórmula ao abrir no Excel.
fn csv_safe(v: &str) -> String {
    let mut s = v.replace(|c| c == '\n' || c == '\r', " ").replace(';', ",");
    if s.starts_with(|c| matches!(c, '=' | '+' | '-' | '@')) {
        s.insert(0, '\'');
    }
    s
}
