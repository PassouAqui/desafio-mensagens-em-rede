//! Gravação das mensagens em CSV, uma linha por mensagem.
//!
//! Separador `;` (o Excel em português abre direto). Campos com `;`, aspas ou
//! espaços nas pontas vão entre aspas, sem alterar o conteúdo. A última coluna
//! traz o payload exato em hexadecimal: o que a coluna `mensagem` interpreta,
//! a `payload_hex` guarda byte a byte.

use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

use crate::error::ErroReceptor;
use crate::mensagem::{rotulos, Mensagem};
use crate::sessao::Sessao;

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

/// Reescreve o CSV de identificações: uma linha por IP nomeado, com o grupo
/// deduzido e o hostname da máquina (vazio se ela não respondeu). IPs com o
/// mesmo grupo são as várias máquinas desse grupo.
pub fn gravar_identificacoes(caminho: &Path, sessao: &Sessao) -> Result<(), ErroReceptor> {
    gravar_identificacoes_io(caminho, sessao).map_err(|origem| ErroReceptor::Arquivo {
        caminho: caminho.display().to_string(),
        origem,
    })
}

fn gravar_identificacoes_io(caminho: &Path, sessao: &Sessao) -> std::io::Result<()> {
    let mut arquivo = File::create(caminho)?;
    writeln!(arquivo, "ip;grupo_identificado;hostname")?;
    for (ip, nome) in &sessao.identificacoes {
        let hostname = sessao.hostname(ip).unwrap_or_default();
        writeln!(arquivo, "{};{};{}", campo(ip), campo(nome), campo(hostname))?;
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
    fn identificacoes_trazem_o_grupo_e_o_hostname() {
        use crate::hostname::{Fonte, Hostname};
        let mut s = Sessao::default();
        s.nomear_varios(&["10.0.0.1", "10.0.0.2"], "Banco; Master");
        s.definir_hostname(
            "10.0.0.2",
            Some(Hostname {
                nome: "LAB-PC07".into(),
                fonte: Fonte::NetBios,
            }),
        );
        let caminho = std::env::temp_dir().join("receptor_ident_teste.csv");
        gravar_identificacoes(&caminho, &s).unwrap();
        let texto = std::fs::read_to_string(&caminho).unwrap();
        let _ = std::fs::remove_file(&caminho);
        assert_eq!(
            texto,
            "ip;grupo_identificado;hostname\n10.0.0.1;\"Banco; Master\";\n10.0.0.2;\"Banco; Master\";LAB-PC07\n"
        );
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
