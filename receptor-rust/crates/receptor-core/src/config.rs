//! Configuração do que capturar e onde salvar.

use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    /// Porta UDP a escutar (o desafio usa 80).
    pub porta: u16,
    /// Caminho do CSV de saída.
    pub saida: PathBuf,
    /// Se preenchido, só aceita mensagens vindas desse IP. `None` = todos.
    pub filtro_ip: Option<String>,
    /// Fuso para exibir o horário (Teresina/Brasília = -3).
    pub offset_horas: i64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            porta: 80,
            saida: PathBuf::from("mensagens_recebidas.csv"),
            filtro_ip: None,
            offset_horas: -3,
        }
    }
}
