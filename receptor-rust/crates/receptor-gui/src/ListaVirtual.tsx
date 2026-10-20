// Lista que só desenha as linhas visíveis: com milhares de mensagens (uma
// inundação), desenhar tudo travaria a janela.

import { useEffect, useRef, useState, type ReactNode } from "react";

const ALTURA_LINHA = 26;
/** Linhas extras desenhadas acima e abaixo da área visível. */
const FOLGA = 8;

interface Props {
  total: number;
  selecionado: number;
  emFoco: boolean;
  aoSelecionar: (indice: number) => void;
  linha: (indice: number) => ReactNode;
  vazio?: ReactNode;
}

export function ListaVirtual({ total, selecionado, emFoco, aoSelecionar, linha, vazio }: Props) {
  const caixa = useRef<HTMLDivElement>(null);
  const [rolagem, setRolagem] = useState(0);
  const [altura, setAltura] = useState(400);

  useEffect(() => {
    const el = caixa.current;
    if (!el) return;
    const observador = new ResizeObserver(() => setAltura(el.clientHeight));
    observador.observe(el);
    return () => observador.disconnect();
  }, []);

  // Mantém a linha selecionada à vista ao navegar pelo teclado.
  useEffect(() => {
    const el = caixa.current;
    if (!el) return;
    const topo = selecionado * ALTURA_LINHA;
    if (topo < el.scrollTop) el.scrollTop = topo;
    else if (topo + ALTURA_LINHA > el.scrollTop + el.clientHeight)
      el.scrollTop = topo + ALTURA_LINHA - el.clientHeight;
  }, [selecionado]);

  if (total === 0) return <div className="lista">{vazio}</div>;

  const primeira = Math.max(0, Math.floor(rolagem / ALTURA_LINHA) - FOLGA);
  const ultima = Math.min(total, Math.ceil((rolagem + altura) / ALTURA_LINHA) + FOLGA);
  const linhas = [];
  for (let i = primeira; i < ultima; i++) {
    const classe =
      i === selecionado ? (emFoco ? "linha selecionada foco" : "linha selecionada") : "linha";
    linhas.push(
      <div
        key={i}
        className={classe}
        style={{ top: i * ALTURA_LINHA, height: ALTURA_LINHA }}
        onClick={() => aoSelecionar(i)}
      >
        {linha(i)}
      </div>,
    );
  }
  return (
    <div className="lista" ref={caixa} onScroll={(e) => setRolagem(e.currentTarget.scrollTop)}>
      <div style={{ height: total * ALTURA_LINHA, position: "relative" }}>{linhas}</div>
    </div>
  );
}
