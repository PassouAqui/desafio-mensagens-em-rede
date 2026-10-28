// Gráfico de linha dos últimos AMOSTRAS segundos, em SVG puro (sem biblioteca).

export const AMOSTRAS = 120;

/** Acrescenta um valor à série, guardando só as últimas AMOSTRAS. */
export function adicionar(serie: number[], valor: number): number[] {
  const nova = [...serie, valor];
  return nova.length > AMOSTRAS ? nova.slice(nova.length - AMOSTRAS) : nova;
}

interface Props {
  titulo: string;
  /** Explicação ao passar o mouse no título. */
  dica?: string;
  serie: number[];
  cor: string;
  rotulo: (valor: number) => string;
}

export function Grafico({ titulo, dica, serie, cor, rotulo }: Props) {
  const largura = 300;
  const altura = 90;
  const maximo = Math.max(1, ...serie) * 1.2;
  // Alinhado à direita: o valor mais recente fica sempre no fim do eixo.
  const inicio = AMOSTRAS - serie.length;
  const pontos = serie
    .map((v, i) => {
      const x = ((inicio + i) / (AMOSTRAS - 1)) * largura;
      const y = altura - (v / maximo) * altura;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
  return (
    <section className="painel grafico">
      <h3 title={dica}>{titulo}</h3>
      <div className="grafico-corpo">
        <span className="grafico-max">{rotulo(maximo)}</span>
        <svg viewBox={`0 0 ${largura} ${altura}`} preserveAspectRatio="none">
          {serie.length > 1 && (
            <>
              <polygon
                points={`${pontos} ${largura},${altura} ${(inicio / (AMOSTRAS - 1)) * largura},${altura}`}
                fill={cor}
                opacity={0.12}
              />
              <polyline points={pontos} fill="none" stroke={cor} strokeWidth={1.6} />
            </>
          )}
        </svg>
      </div>
    </section>
  );
}
