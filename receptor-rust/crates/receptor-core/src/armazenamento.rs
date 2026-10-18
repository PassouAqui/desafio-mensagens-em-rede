//! Gravação das mensagens em CSV, uma linha por mensagem.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

use crate::error::ErroReceptor;
use crate::mensagem::Mensagem;

#[derive(Debug)]
pub struct Csv {
    arquivo: File,
    caminho: String,
}

impl Csv {
    /// Cria (ou sobrescreve) o CSV e escreve o cabeçalho.
    pub fn novo(caminho: &Path) -> Result<Self, ErroReceptor> {
        Self::novo_io(caminho).map_err(|origem| ErroReceptor::Arquivo {
            caminho: caminho.display().to_string(),
            origem,
        })
    }

    fn novo_io(caminho: &Path) -> std::io::Result<Self> {
        let mut arquivo = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(caminho)?;
        writeln!(arquivo, "ip_origem;origem;mensagem;tipo;horario")?;
        arquivo.flush()?;
        Ok(Self {
            arquivo,
            caminho: caminho.display().to_string(),
        })
    }

    /// Acrescenta uma mensagem e grava na hora (não perde nada se fechar).
    pub fn gravar(&mut self, m: &Mensagem) -> Result<(), ErroReceptor> {
        self.gravar_io(m).map_err(|origem| ErroReceptor::Arquivo {
            caminho: self.caminho.clone(),
            origem,
        })
    }

    fn gravar_io(&mut self, m: &Mensagem) -> std::io::Result<()> {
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

/// Reescreve o CSV de identificações (IP -> nome do grupo deduzido).
pub fn gravar_identificacoes(
    caminho: &Path,
    identificacoes: &BTreeMap<String, String>,
) -> Result<(), ErroReceptor> {
    gravar_identificacoes_io(caminho, identificacoes).map_err(|origem| ErroReceptor::Arquivo {
        caminho: caminho.display().to_string(),
        origem,
    })
}

fn gravar_identificacoes_io(
    caminho: &Path,
    identificacoes: &BTreeMap<String, String>,
) -> std::io::Result<()> {
    let mut arquivo = File::create(caminho)?;
    writeln!(arquivo, "ip;grupo_identificado")?;
    for (ip, nome) in identificacoes {
        writeln!(arquivo, "{};{}", csv_safe(ip), csv_safe(nome))?;
    }
    arquivo.flush()
}

/// Evita quebra de CSV e injeção de fórmula ao abrir no Excel.
fn csv_safe(v: &str) -> String {
    let mut s = v.replace(['\n', '\r'], " ").replace(';', ",");
    if s.starts_with(['=', '+', '-', '@']) {
        s.insert(0, '\'');
    }
    s
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn csv_em_caminho_invalido_retorna_erro_com_contexto() {
        let caminho = Path::new("/diretorio/que/nao/existe/saida.csv");
        let erro = Csv::novo(caminho).unwrap_err();
        // A mensagem deve citar o arquivo, para a pessoa entender o que falhou.
        assert!(
            erro.to_string().contains("saida.csv"),
            "mensagem inesperada: {erro}"
        );
    }
}
