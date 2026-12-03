import { chartKinds, type ChartData, type ChartPoint } from "@/lib/chart"

const colors = [
  "var(--tag-forest)",
  "var(--rust)",
  "var(--tag-slate)",
  "var(--tag-ochre)",
]
function sliceColor(index: number) {
  return colors[index] ?? `hsl(${(index * 137.5) % 360} 38% 52%)`
}

function PiePlot({ points }: { points: ChartPoint[] }) {
  const max = Math.max(...points.map((p) => p.value))
  const weights = points.map((p) => p.value / max)
  const total = weights.reduce((a, b) => a + b, 0)
  let end = 0
  const stops = weights.map((weight, index) => {
    const start = end
    end += (100 * weight) / total
    return `${sliceColor(index)} ${start}% ${end}%`
  })
  return (
    <div className="chart-pie">
      <div
        className="chart-disc"
        aria-hidden="true"
        style={{
          background:
            stops.length === 1
              ? sliceColor(0)
              : `conic-gradient(${stops.join(",")})`,
        }}
      />
      <ul className="chart-key">
        {points.map(({ label, value }, i) => (
          <li key={i}>
            <span
              className="chart-swatch"
              aria-hidden="true"
              style={{ backgroundColor: sliceColor(i) }}
            />
            <span>{label}</span>
            <span className="chart-number">{value}</span>
          </li>
        ))}
      </ul>
    </div>
  )
}

function CartesianPlot({ kind, points }: Pick<ChartData, "kind" | "points">) {
  // 先归一化正负数，再计算零轴；很大的数值也能保留正确的相对高度。
  const scale = Math.max(...points.map((p) => Math.abs(p.value))) || 1
  const values = points.map((p) => p.value / scale)
  const min = Math.min(0, ...values)
  const max = Math.max(0, ...values) || (min === 0 ? 1 : 0)
  const y = (v: number) => 24 + ((max - v) / (max - min)) * 126
  const x = (i: number) => (100 * (i + 0.5)) / points.length
  const barWidth = Math.min(12, 48 / points.length)
  const zero = y(0)
  return (
    <div
      className="chart-scroll"
      tabIndex={0}
      role="region"
      aria-label="图表绘图区"
    >
      <svg
        width="100%"
        height="196"
        style={{ minWidth: points.length * 76 }}
        aria-hidden="true"
      >
        {[24, 87, 150].map((tick) => (
          <line
            key={tick}
            className="chart-gridline"
            x1="0"
            x2="100%"
            y1={tick}
            y2={tick}
          />
        ))}
        <line className="chart-baseline" x1="0" x2="100%" y1={zero} y2={zero} />
        {kind === "line" &&
          values
            .slice(1)
            .map((v, i) => (
              <line
                key={i}
                className="chart-line"
                x1={`${x(i)}%`}
                x2={`${x(i + 1)}%`}
                y1={y(values[i])}
                y2={y(v)}
              />
            ))}
        {points.map(({ label, value }, i) => {
          const center = `${x(i)}%`
          const top = y(values[i])
          const name = Array.from(label)
          const number = String(value)
          return (
            <g key={i}>
              <title>{`${label} · ${value}`}</title>
              {kind === "bar" ? (
                <rect
                  className="chart-bar"
                  x={`${x(i) - barWidth / 2}%`}
                  y={Math.min(zero, top)}
                  width={`${barWidth}%`}
                  height={Math.abs(zero - top)}
                  rx="2"
                />
              ) : (
                <circle className="chart-point" cx={center} cy={top} r="4" />
              )}
              <text
                className="chart-value"
                x={center}
                y={top + (value < 0 ? 16 : -9)}
              >
                {number.length > 10 ? value.toExponential(2) : number}
              </text>
              <text className="chart-label" x={center} y="187">
                {name.length > 5 ? name.slice(0, 4).join("") + "…" : label}
              </text>
            </g>
          )
        })}
      </svg>
    </div>
  )
}

export function ArticleChart({ chart }: { chart: ChartData }) {
  const { kind, title, points } = chart
  return (
    <figure className="article-chart">
      <figcaption>{title || chartKinds[kind]}</figcaption>
      {kind === "pie" ? (
        <PiePlot points={points} />
      ) : (
        <>
          <CartesianPlot kind={kind} points={points} />
          <details className="chart-data">
            <summary>查看图表数据</summary>
            <table aria-label={title || chartKinds[kind]}>
              <thead>
                <tr>
                  <th scope="col">标签</th>
                  <th scope="col">数值</th>
                </tr>
              </thead>
              <tbody>
                {points.map((p, i) => (
                  <tr key={i}>
                    <th scope="row">{p.label}</th>
                    <td>{p.value}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </details>
        </>
      )}
    </figure>
  )
}
