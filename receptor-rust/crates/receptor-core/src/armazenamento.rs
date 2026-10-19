//! Gravação das mensagens em CSV, uma linha por mensagem.
//!
//! Separador `;` (o Excel em português abre direto). Campos com `;`, aspas ou
//! espaços nas pontas vão entre aspas, sem alterar o conteúdo. A última coluna
//! traz o payload exato em hexadecimal: o que a coluna `mensagem` interpreta,
//! a `payload_hex` guarda byte a byte.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

use crate::error::ErroReceptor;
use crate::mensagem::{rotulos, Mensagem};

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
        writeln!(
            arquivo,
            "ip_origem;origem;mensagem;tipo;horario;tamanho_bytes;alertas;payload_hex"
        )?;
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
            "{};{};{};{};{};{};{};{}",
            campo(&m.ip_origem),
            campo(&m.origem),
            campo(&m.texto),
            m.tipo.rotulo(),
            m.horario,
            m.payload.len(),
            campo(&rotulos(&m.alertas)),
            hex(&m.payload)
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
        writeln!(arquivo, "{};{}", campo(ip), campo(nome))?;
    }
    arquivo.flush()
}

/// Prepara um campo de CSV sem perder conteúdo: protege contra injeção de
/// fórmula ao abrir no Excel (prefixo `'`) e põe entre aspas o que tiver `;`,
/// aspas, quebra de linha ou espaços nas pontas (aspas internas são dobradas).
fn campo(v: &str) -> String {
    let mut s = v.to_string();
    if s.starts_with(['=', '+', '-', '@']) {
        s.insert(0, '\'');
    }
    let precisa_aspas = s.contains([';', '"', '\n', '\r'])
        || s.starts_with(char::is_whitespace)
        || s.ends_with(char::is_whitespace);
    if precisa_aspas {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// Bytes em hexadecimal minúsculo, sem separador (ex.: `6f69` para "oi").
fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn campo_preserva_conteudo_com_aspas_quando_preciso() {
        assert_eq!(campo("simples"), "simples");
        assert_eq!(campo("a;b;c"), "\"a;b;c\"");
        assert_eq!(campo(r#"diz "oi""#), r#""diz ""oi""""#);
        assert_eq!(campo("fim com espaco "), "\"fim com espaco \"");
        assert_eq!(campo("=1+1"), "'=1+1");
    }

    #[test]
    fn hex_e_exato() {
        assert_eq!(hex(b""), "");
        assert_eq!(hex(b"oi"), "6f69");
        assert_eq!(hex(&[0x00, 0xff, 0x1b]), "00ff1b");
    }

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
