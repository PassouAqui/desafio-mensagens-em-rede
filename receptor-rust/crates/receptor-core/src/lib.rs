//! Lógica do receptor, independente de interface.
//!
//! - [`config`]: o que capturar e onde salvar.
//! - [`mensagem`]: o tipo de mensagem e a extração da frase.
//! - [`captura`]: o socket UDP que recebe o broadcast.
//! - [`armazenamento`]: gravação em CSV.
//! - [`formato`]: hexdump e JSON formatado para exibir o payload original.
//! - [`sessao`]: estado da captura (agrupamento por IP e payload, grupos, dossiê).
//! - [`similaridade`]: frases parecidas entre IPs (sugestão de mesmo grupo).
//! - [`hostname`]: nome da máquina por trás de cada IP (NetBIOS, mDNS, DNS).
//! - [`tempo`]: horário local a partir do relógio do sistema.

pub mod armazenamento;
pub mod captura;
pub mod config;
pub mod dossie;
pub mod emissor;
pub mod error;
pub mod formato;
pub mod hostname;
pub mod mensagem;
pub mod recursos;
pub mod sessao;
pub mod similaridade;
pub mod tempo;

pub use error::ErroReceptor;
