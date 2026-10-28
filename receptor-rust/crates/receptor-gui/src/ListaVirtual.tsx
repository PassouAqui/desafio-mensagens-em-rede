// Lista que só desenha as linhas visíveis: com milhares de mensagens (uma
// inundação), desenhar tudo travaria a janela.
//
// Com `quebrar`, o texto da linha quebra em várias linhas: cada linha é medida
// depois de desenhada e a posição das seguintes se ajusta. As que ainda não
// foram desenhadas contam com a altura de uma linha só.

import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";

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
  /** Deixa o texto quebrar em várias linhas (altura variável). */
  quebrar?: boolean;
  /** Quando muda (ex.: outro IP), esquece as alturas medidas. */
  chave?: string | null;
}

export function ListaVirtual({
  total,
  selecionado,
  emFoco,
  aoSelecionar,
  linha,
  vazio,
  quebrar = false,
  chave = null,
}: Props) {
  const caixa = useRef<HTMLDivElement>(null);
  const [rolagem, setRolagem] = useState(0);
  const [altura, setAltura] = useState(400);
  // Mudar a largura muda onde o texto quebra: as linhas são medidas de novo.
  const [, setLargura] = useState(0);
  // Alturas medidas por índice; `versao` refaz as posições quando alguma muda.
  const alturas = useRef<number[]>([]);
  const [versao, setVersao] = useState(0);

  useEffect(() => {
    alturas.current = [];
    setVersao((v) => v + 1);
  }, [chave]);

  useEffect(() => {
    const el = caixa.current;
    if (!el) return;
    const observador = new ResizeObserver(() => {
      setAltura(el.clientHeight);
      setLargura(el.clientWidth);
    });
    observador.observe(el);
    return () => observador.disconnect();
  }, []);

  // topos[i] = onde a linha i começa; topos[total] = altura de tudo.
  const topos = useMemo(() => {
    const t = new Array<number>(total + 1);
    t[0] = 0;
    for (let i = 0; i < total; i++) t[i + 1] = t[i] + (alturas.current[i] ?? ALTURA_LINHA);
    return t;
    // `versao` muda quando uma altura medida muda.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [total, versao]);

  // Mantém a linha selecionada à vista ao navegar pelo teclado.
  useEffect(() => {
    const el = caixa.current;
    if (!el || selecionado >= total) return;
    const topo = topos[selecionado];
    const fim = topos[selecionado + 1];
    if (topo < el.scrollTop) el.scrollTop = topo;
    else if (fim > el.scrollTop + el.clientHeight) el.scrollTop = fim - el.clientHeight;
    // Só ao trocar a seleção, não a cada medida.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selecionado]);

  // Com a mesma `ref`: o observador de tamanho precisa da caixa desde o início.
  if (total === 0)
    return (
      <div className="lista" ref={caixa}>
        {vazio}
      </div>
    );

  const medir = (i: number) => (el: HTMLDivElement | null) => {
    if (!el) return;
    const h = el.offsetHeight;
    if (alturas.current[i] !== h) {
      alturas.current[i] = h;
      setVersao((v) => v + 1);
    }
  };

  // Primeira linha visível: busca binária em `topos`.
  let baixo = 0;
  let alto = total - 1;
  while (baixo < alto) {
    const meio = (baixo + alto + 1) >> 1;
    if (topos[meio] <= rolagem) baixo = meio;
    else alto = meio - 1;
  }
  const primeira = Math.max(0, baixo - FOLGA);
  let ultima = baixo;
  while (ultima < total && topos[ultima] < rolagem + altura) ultima++;
  ultima = Math.min(total, ultima + FOLGA);

  const linhas = [];
  for (let i = primeira; i < ultima; i++) {
    const base = quebrar ? "linha quebra" : "linha";
    const classe =
      i === selecionado ? (emFoco ? `${base} selecionada foco` : `${base} selecionada`) : base;
    linhas.push(
      <div
        key={i}
        ref={quebrar ? medir(i) : undefined}
        className={classe}
        style={quebrar ? { top: topos[i] } : { top: topos[i], height: ALTURA_LINHA }}
        onClick={() => aoSelecionar(i)}
      >
        {linha(i)}
      </div>,
    );
  }
  return (
    <div className="lista" ref={caixa} onScroll={(e) => setRolagem(e.currentTarget.scrollTop)}>
      <div style={{ height: topos[total], position: "relative" }}>{linhas}</div>
    </div>
  );
}
