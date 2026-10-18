//! Medição de uso de CPU e memória (do sistema e do próprio processo).

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// Uma leitura de uso de recursos. Memória em bytes, CPU em porcentagem.
#[derive(Clone, Copy, Default, Debug)]
pub struct Uso {
    pub cpu_sistema: f32,
    pub mem_usada: u64,
    pub mem_total: u64,
    pub cpu_processo: f32,
    pub mem_processo: u64,
}

/// Mantém o estado do `sysinfo` entre leituras (necessário para calcular CPU).
pub struct Monitor {
    sistema: System,
    pid: Option<Pid>,
}

impl Monitor {
    pub fn novo() -> Self {
        Self {
            sistema: System::new(),
            pid: sysinfo::get_current_pid().ok(),
        }
    }

    /// Atualiza e devolve a leitura atual. A CPO só fica significativa a partir
    /// da segunda chamada (precisa de duas amostras para calcular a diferença).
    pub fn atualizar(&mut self) -> Uso {
        self.sistema.refresh_cpu_usage();
        self.sistema.refresh_memory();

        let mut uso = Uso {
            cpu_sistema: self.sistema.global_cpu_usage(),
            mem_usada: self.sistema.used_memory(),
            mem_total: self.sistema.total_memory(),
            ..Default::default()
        };

        if let Some(pid) = self.pid {
            self.sistema.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[pid]),
                true,
                ProcessRefreshKind::nothing().with_cpu().with_memory(),
            );
            if let Some(processo) = self.sistema.process(pid) {
                uso.cpu_processo = processo.cpu_usage();
                uso.mem_processo = processo.memory();
            }
        }

        uso
    }
}

impl Default for Monitor {
    fn default() -> Self {
        Self::novo()
    }
}
