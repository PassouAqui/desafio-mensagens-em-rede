// Divisória arrastável entre os quadros da tela de captura, e o tamanho dos
// quadros salvo entre uma abertura e outra.

import { useState, type PointerEvent } from "react";

/** Tamanhos ajustáveis da tela de captura, em pixels. */
export interface Layout {
  /** Largura da coluna de IPs. */
  ips: number;
  /** Largura da coluna de mensagens (o detalhe fica com o resto). */
  mensagens: number;
  /** Altura da faixa de gráficos. */
  graficos: number;
}

export const LAYOUT_PADRAO: Layout = { ips: 240, mensagens: 420, graficos: 150 };

/** Limites: nenhum quadro some ao arrastar. */
export const LIMITES = {
  ips: [140, 600],
  mensagens: [220, 1200],
  graficos: [90, 420],
  /** Largura mínima que sobra para o detalhe. */
  detalhe: 320,
} as const;

const CHAVE = "receptor.layout";

function carregar(): Layout {
  try {
    const salvo = JSON.parse(localStorage.getItem(CHAVE) ?? "null");
    if (salvo && typeof salvo === "object") return { ...LAYOUT_PADRAO, ...salvo };
  } catch {
    // Sem armazenamento (ou valor estragado): usa o padrão.
  }
  return LAYOUT_PADRAO;
}

/** Layout da tela, salvo a cada mudança. */
export function useLayout(): [Layout, (mudar: (l: Layout) => Layout) => void] {
  const [layout, setLayout] = useState<Layout>(carregar);
  const atualizar = (mudar: (l: Layout) => Layout) =>
    setLayout((l) => {
      const novo = mudar(l);
      try {
        localStorage.setItem(CHAVE, JSON.stringify(novo));
      } catch {
        // Não salvar só faz o tamanho voltar ao padrão na próxima vez.
      }
      return novo;
    });
  return [layout, atualizar];
}

export function limitar(valor: number, [minimo, maximo]: readonly [number, number]): number {
  return Math.min(Math.max(valor, minimo), maximo);
}

interface Props {
  /** `vertical`: barra em pé, arrasta para os lados (entre colunas). */
  sentido: "vertical" | "horizontal";
  /** Recebe quanto o ponteiro andou desde o início do arraste, em pixels. */
  aoArrastar: (deslocamento: number) => void;
  /** Começo do arraste: guarde aqui o tamanho de partida. */
  aoComecar: () => void;
  /** Duplo clique: volta ao tamanho padrão. */
  aoRestaurar: () => void;
  titulo: string;
}

export function Divisoria({ sentido, aoArrastar, aoComecar, aoRestaurar, titulo }: Props) {
  const [arrastando, setArrastando] = useState(false);
  const [origem, setOrigem] = useState(0);
  const posicao = (e: PointerEvent) => (sentido === "vertical" ? e.clientX : e.clientY);

  return (
    <div
      className={`divisoria ${sentido} ${arrastando ? "arrastando" : ""}`}
      title={`${titulo} (arraste; duplo clique volta ao padrão)`}
      role="separator"
      aria-orientation={sentido}
      onPointerDown={(e) => {
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        setOrigem(posicao(e));
        setArrastando(true);
        aoComecar();
      }}
      onPointerMove={(e) => arrastando && aoArrastar(posicao(e) - origem)}
      onPointerUp={(e) => {
        e.currentTarget.releasePointerCapture(e.pointerId);
        setArrastando(false);
      }}
      onDoubleClick={aoRestaurar}
    />
  );
}
