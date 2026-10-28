//! Medição de uso de CPU e memória (do sistema e do próprio processo).
//!
//! A memória de um processo é medida como o monitor do sistema mostra
//! ([`memoria_real`]), e não pelo RSS: o RSS conta as bibliotecas do sistema
//! compartilhadas com outros programas e chega a ser 3x maior que o uso real.

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// Uma leitura de uso de recursos. Memória em bytes, CPU em porcentagem.
#[derive(Clone, Copy, Default, Debug)]
pub struct Uso {
    pub cpu_sistema: f32,
    pub mem_usada: u64,
    pub mem_total: u64,
    pub cpu_processo: f32,
    /// Memória real do próprio processo (ver [`memoria_real`]).
    pub mem_processo: u64,
    /// Memória real somada dos processos filhos (na GUI, o WebView que desenha
    /// a janela). `None` quando não medida: no macOS os processos do WebKit não
    /// são filhos do app, e o Monitor de Atividade é quem os mostra.
    pub mem_filhos: Option<u64>,
}

/// Mantém o estado do `sysinfo` entre leituras (necessário para calcular CPU).
pub struct Monitor {
    sistema: System,
    pid: Option<Pid>,
    com_filhos: bool,
}

impl Monitor {
    pub fn novo() -> Self {
        Self {
            sistema: System::new(),
            pid: sysinfo::get_current_pid().ok(),
            com_filhos: false,
        }
    }

    /// Como [`Monitor::novo`], mas também soma a memória dos processos filhos
    /// (onde o sistema permite: Windows e Linux).
    pub fn com_filhos() -> Self {
        Self {
            com_filhos: true,
            ..Self::novo()
        }
    }

    /// Atualiza e devolve a leitura atual. A CPU só fica significativa a partir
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
                uso.mem_processo = memoria_real(pid.as_u32()).unwrap_or_else(|| processo.memory());
            }
            if self.com_filhos && filhos_medidos() {
                uso.mem_filhos = Some(self.memoria_dos_descendentes(pid));
            }
        }

        uso
    }

    /// Soma a memória real de todos os descendentes de `pid` (filhos, netos...).
    fn memoria_dos_descendentes(&mut self, pid: Pid) -> u64 {
        self.sistema.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        let processos = self.sistema.processes();
        processos
            .iter()
            .filter(|(&p, _)| p != pid && descende_de(processos, p, pid))
            .filter_map(|(p, _)| memoria_real(p.as_u32()))
            .sum()
    }
}

impl Default for Monitor {
    fn default() -> Self {
        Self::novo()
    }
}

/// Se o sistema permite somar os processos filhos como a memória da janela.
/// No macOS, o WebKit roda em processos lançados pelo sistema (pai = launchd).
pub fn filhos_medidos() -> bool {
    cfg!(any(target_os = "linux", windows))
}

/// `true` se `pid` é descendente de `ancestral` (sobe a cadeia de pais).
fn descende_de(
    processos: &std::collections::HashMap<Pid, sysinfo::Process>,
    mut pid: Pid,
    ancestral: Pid,
) -> bool {
    // Limite de passos: protege contra ciclos se um PID for reaproveitado.
    for _ in 0..64 {
        match processos.get(&pid).and_then(sysinfo::Process::parent) {
            Some(pai) if pai == ancestral => return true,
            Some(pai) if pai != pid => pid = pai,
            _ => return false,
        }
    }
    false
}

/// Memória que o processo usa de fato, em bytes, igual à que o monitor do
/// sistema mostra:
///
/// - **macOS:** *physical footprint* (coluna "Memória" do Monitor de Atividade);
/// - **Windows:** memória privada (`PrivateUsage`, a do `Get-Process`);
/// - **Linux:** memória não compartilhada (`Private_Clean + Private_Dirty` de
///   `/proc/<pid>/smaps_rollup`).
///
/// `None` se o processo não existe ou o sistema não deixa ler.
pub fn memoria_real(pid: u32) -> Option<u64> {
    sistema::memoria_real(pid)
}

#[cfg(target_os = "macos")]
mod sistema {
    pub fn memoria_real(pid: u32) -> Option<u64> {
        let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
        // SAFETY: `info` é um rusage_info_v2 válido e do tamanho do sabor pedido
        // (RUSAGE_INFO_V2); a função só escreve nele.
        let resultado = unsafe {
            libc::proc_pid_rusage(
                pid as libc::c_int,
                libc::RUSAGE_INFO_V2,
                (&mut info as *mut libc::rusage_info_v2).cast::<libc::rusage_info_t>(),
            )
        };
        (resultado == 0).then_some(info.ri_phys_footprint)
    }
}

#[cfg(target_os = "linux")]
mod sistema {
    pub fn memoria_real(pid: u32) -> Option<u64> {
        let texto = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
        Some(privada_de_smaps(&texto))
    }

    /// Soma `Private_Clean` e `Private_Dirty` (em kB) e devolve em bytes.
    pub fn privada_de_smaps(texto: &str) -> u64 {
        texto
            .lines()
            .filter(|l| l.starts_with("Private_Clean:") || l.starts_with("Private_Dirty:"))
            .filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
            .sum::<u64>()
            * 1024
    }

    #[cfg(test)]
    mod testes {
        #[test]
        fn soma_so_as_linhas_privadas() {
            let texto = "Rss:  5000 kB\nPss:  3000 kB\nShared_Clean: 900 kB\n\
                         Private_Clean:  100 kB\nPrivate_Dirty:  250 kB\n";
            assert_eq!(super::privada_de_smaps(texto), 350 * 1024);
        }
    }
}

#[cfg(windows)]
mod sistema {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };

    pub fn memoria_real(pid: u32) -> Option<u64> {
        // SAFETY: chamadas Win32 com um handle verificado e fechado ao final;
        // `contadores` tem o tamanho informado em `cb`.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut contadores: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
            contadores.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            let ok = GetProcessMemoryInfo(
                handle,
                (&mut contadores as *mut PROCESS_MEMORY_COUNTERS_EX)
                    .cast::<PROCESS_MEMORY_COUNTERS>(),
                contadores.cb,
            );
            CloseHandle(handle);
            (ok != 0).then_some(contadores.PrivateUsage as u64)
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod sistema {
    pub fn memoria_real(_pid: u32) -> Option<u64> {
        None
    }
}
