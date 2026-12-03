import { useState } from "react"
import {
  Node,
  NodeViewWrapper,
  ReactNodeViewRenderer,
  type NodeViewProps,
} from "@tiptap/react"
import { Pencil } from "lucide-react"
import { ArticleChart } from "@/components/ArticleChart"
import { chartKinds, readChart } from "@/lib/chart"
import { ChartDialog } from "./ChartDialog"

function ChartView({ node, updateAttributes }: NodeViewProps) {
  const chart = readChart(node.attrs)
  const [editing, setEditing] = useState(false)
  return (
    <NodeViewWrapper className="editor-chart" contentEditable={false}>
      {chart && (
        <>
          <ArticleChart chart={chart} />
          <button
            type="button"
            className="chart-edit"
            onClick={() => setEditing(true)}
          >
            <Pencil size={14} />
            编辑图表
          </button>
          {editing && (
            <ChartDialog
              initial={chart}
              onSave={updateAttributes}
              onClose={() => setEditing(false)}
            />
          )}
        </>
      )}
    </NodeViewWrapper>
  )
}

export const ChartNode = Node.create({
  name: "chart",
  group: "block",
  atom: true,
  addAttributes() {
    return {
      kind: { default: "bar", rendered: false },
      title: { default: "", rendered: false },
      points: { default: [], rendered: false },
    }
  },
  parseHTML() {
    return [
      {
        tag: "figure[data-journal-chart]",
        getAttrs: (element) => {
          try {
            return (
              readChart(
                JSON.parse(element.getAttribute("data-journal-chart") ?? ""),
              ) ?? false
            )
          } catch {
            return false
          }
        },
      },
    ]
  },
  renderHTML({ node }) {
    const chart = readChart(node.attrs)
    if (!chart) return ["figure"]
    return [
      "figure",
      { "data-journal-chart": JSON.stringify(chart) },
      ["figcaption", chart.title || chartKinds[chart.kind]],
      ["ul", ...chart.points.map((p) => ["li", `${p.label} · ${p.value}`])],
    ]
  },
  addNodeView() {
    return ReactNodeViewRenderer(ChartView)
  },
})
