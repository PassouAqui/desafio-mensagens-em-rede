// Tipos espelhados das structs serializadas pelo backend (src-tauri/src/captura.rs).

export interface ConfigCaptura {
  porta: number;
  saida: string;
  filtro: string;
}

export interface InfoCaptura {
  porta: number;
  filtro: string | null;
  csv: string;
  identificacoes: string;
  dossie: string;
  inicio: string;
}

export interface ResumoMensagem {
  ip: string;
  indice: number;
  texto: string;
  bruto: boolean;
  alertas: string[];
  vezes: number;
  ultimo: string;
}

export interface Lote {
  total: number;
  com_alerta: number;
  atualizadas: ResumoMensagem[];
  erro_csv: string | null;
}

export interface Recursos {
  cpu_processo: number;
  /** Memória real do processo do receptor (a do monitor do sistema). */
  memoria_processo: number;
  /** Memória do WebView da janela; null no macOS (o WebKit não é filho do app). */
  memoria_janela: number | null;
  cpu_sistema: number;
  memoria_usada: number;
  memoria_total: number;
  mensagens_por_segundo: number;
  bytes_por_segundo: number;
}

export interface GrupoResumo {
  ip: string;
  nome: string | null;
  mensagens: ResumoMensagem[];
}

export interface Resumo {
  /** null se ainda não houve captura. */
  info: InfoCaptura | null;
  total: number;
  com_alerta: number;
  capturando: boolean;
  grupos: GrupoResumo[];
}

export interface AlertaDetalhe {
  rotulo: string;
  descricao: string;
}

export interface Detalhe {
  texto: string;
  tipo: string;
  bruto: boolean;
  hex: string[];
  json: string[] | null;
  alertas: AlertaDetalhe[];
  origem: string;
  tamanho: number;
  vezes: number;
  primeiro: string;
  ultimo: string;
  horarios: string[];
}
