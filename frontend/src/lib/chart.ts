import { limits } from "./site"

export const chartKinds = {
  bar: "柱状图",
  line: "折线图",
  pie: "饼图",
} as const
export type ChartKind = keyof typeof chartKinds
export type ChartPoint = { label: string; value: number }
export type ChartData = { kind: ChartKind; title: string; points: ChartPoint[] }

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

function singleLine(value: unknown, limit: number): value is string {
  return (
    typeof value === "string" &&
    Array.from(value).length <= limit &&
    !/\p{Cc}/u.test(value)
  )
}

export function parseChart(data: unknown): ChartData {
  if (
    !record(data) ||
    (data.kind !== "bar" && data.kind !== "line" && data.kind !== "pie")
  )
    throw new Error("请选择图表类型。")
  if (!singleLine(data.title, limits.titleChars))
    throw new Error(`图表标题最多 ${limits.titleChars} 字，需写在一行内。`)
  if (
    !Array.isArray(data.points) ||
    !data.points.length ||
    data.points.length > limits.chartPoints
  )
    throw new Error(`请输入 1 至 ${limits.chartPoints} 行数据。`)

  const points = data.points.map((point: unknown, index) => {
    if (
      !record(point) ||
      !singleLine(point.label, limits.chartLabelChars) ||
      !point.label.trim()
    )
      throw new Error(
        `第 ${index + 1} 行需要 1 至 ${limits.chartLabelChars} 字的标签。`,
      )
    if (typeof point.value !== "number" || !Number.isFinite(point.value))
      throw new Error(`第 ${index + 1} 行需要有效的数值。`)
    return { label: point.label.trim(), value: point.value }
  })
  if (
    data.kind === "pie" &&
    (points.some((p) => p.value < 0) || !points.some((p) => p.value > 0))
  )
    throw new Error("饼图的数值必须非负，且至少有一项大于零。")
  return { kind: data.kind, title: data.title.trim(), points }
}

export function readChart(data: unknown) {
  try {
    return parseChart(data)
  } catch {
    return null
  }
}
