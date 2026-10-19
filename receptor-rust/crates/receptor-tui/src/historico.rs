//! Séries dos gráficos do modo avançado: uma amostra por segundo, guardando
//! os últimos [`AMOSTRAS`] segundos.

use std::collections::VecDeque;

use receptor_core::recursos::Uso;

/// Quantos segundos cada gráfico mostra.
pub const AMOSTRAS: usize = 120;

/// Uma série de valores, a mais recente no fim.
#[derive(Default)]
pub struct Serie {
    valores: VecDeque<f64>,
}

impl Serie {
    pub fn adicionar(&mut self, valor: f64) {
        if self.valores.len() == AMOSTRAS {
            self.valores.pop_front();
        }
        self.valores.push_back(valor);
    }

    /// Pontos (x, y) para o gráfico, alinhados à direita: o valor mais recente
    /// fica sempre em x = `AMOSTRAS - 1`, e o gráfico "anda" para a esquerda.
    pub fn pontos(&self) -> Vec<(f64, f64)> {
        let inicio = AMOSTRAS - self.valores.len();
        self.valores
            .iter()
            .enumerate()
            .map(|(i, &v)| ((inicio + i) as f64, v))
            .collect()
    }

    pub fn ultimo(&self) -> f64 {
        self.valores.back().copied().unwrap_or(0.0)
    }

    pub fn maximo(&self) -> f64 {
        self.valores.iter().copied().fold(0.0, f64::max)
    }
}

/// Séries de recursos do receptor e do tráfego que ele recebeu.
#[derive(Default)]
pub struct Historico {
    /// CPU do processo do receptor (%).
    pub cpu: Serie,
    /// Memória do processo do receptor (MB).
    pub memoria: Serie,
    /// Mensagens recebidas por segundo.
    pub mensagens: Serie,
    /// Bytes de payload recebidos por segundo.
    pub bytes: Serie,
    mensagens_no_segundo: u64,
    bytes_no_segundo: u64,
}

impl Historico {
    /// Conta uma mensagem recebida no segundo atual.
    pub fn contar(&mut self, tamanho: usize) {
        self.mensagens_no_segundo += 1;
        self.bytes_no_segundo += tamanho as u64;
    }

    /// Fecha o segundo: registra a leitura de recursos e o tráfego contado.
    pub fn fechar_segundo(&mut self, uso: &Uso) {
        self.cpu.adicionar(f64::from(uso.cpu_processo));
        self.memoria
            .adicionar(uso.mem_processo as f64 / (1024.0 * 1024.0));
        self.mensagens.adicionar(self.mensagens_no_segundo as f64);
        self.bytes.adicionar(self.bytes_no_segundo as f64);
        self.mensagens_no_segundo = 0;
        self.bytes_no_segundo = 0;
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn serie_guarda_so_as_ultimas_amostras_alinhadas_a_direita() {
        let mut s = Serie::default();
        for i in 0..(AMOSTRAS + 5) {
            s.adicionar(i as f64);
        }
        let pontos = s.pontos();
        assert_eq!(pontos.len(), AMOSTRAS);
        assert_eq!(pontos[0], (0.0, 5.0));
        assert_eq!(
            pontos.last(),
            Some(&((AMOSTRAS - 1) as f64, (AMOSTRAS + 4) as f64))
        );
        assert_eq!(s.ultimo(), (AMOSTRAS + 4) as f64);
        assert_eq!(s.maximo(), (AMOSTRAS + 4) as f64);
    }

    #[test]
    fn poucas_amostras_ficam_no_fim_do_eixo() {
        let mut s = Serie::default();
        s.adicionar(7.0);
        assert_eq!(s.pontos(), [((AMOSTRAS - 1) as f64, 7.0)]);
    }

    #[test]
    fn trafego_e_zerado_a_cada_segundo() {
        let mut h = Historico::default();
        h.contar(10);
        h.contar(30);
        h.fechar_segundo(&Uso::default());
        h.fechar_segundo(&Uso::default());
        assert_eq!(
            h.mensagens.pontos().iter().map(|p| p.1).collect::<Vec<_>>(),
            [2.0, 0.0]
        );
        assert_eq!(h.bytes.maximo(), 40.0);
    }
}
