//! Erro de nível de crate do receptor (ver Capítulo 4 do guia de boas práticas).

/// Tudo que pode dar errado no `receptor-core`.
#[derive(Debug, thiserror::Error)]
pub enum ErroReceptor {
    /// Não foi possível abrir/escutar o socket na porta (ex.: porta 80 sem sudo).
    #[error("não foi possível escutar na porta {porta}: {origem}")]
    Escuta {
        porta: u16,
        #[source]
        origem: std::io::Error,
    },

    /// Falha ao criar ou gravar um arquivo de saída.
    #[error("erro no arquivo {caminho}: {origem}")]
    Arquivo {
        caminho: String,
        #[source]
        origem: std::io::Error,
    },

    /// Falha ao gerar o dossiê em PDF.
    #[error("erro ao gerar o PDF: {0}")]
    Pdf(String),

    /// Demais erros de E/S sem contexto adicional.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
