import { useId, useRef, useState, type FormEvent } from "react"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogTitle,
} from "@/components/ui/dialog"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Textarea } from "@/components/ui/textarea"
import {
  chartKinds,
  parseChart,
  type ChartData,
  type ChartKind,
} from "@/lib/chart"
import { limits } from "@/lib/site"

function parseRows(text: string) {
  const rows = text
    .trim()
    .split(/\r?\n/)
    .filter((line) => line.trim())
  return rows.map((line, i) => {
    const parts = line.includes("\t") ? line.split("\t") : line.split(/[,，]/)
    if (parts.length !== 2 || !parts[1].trim())
      throw new Error(
        `第 ${i + 1} 行需要一组标签和数值，请用逗号或制表符分隔。`,
      )
    return { label: parts[0].trim(), value: Number(parts[1].trim()) }
  })
}

export function ChartDialog({
  initial,
  onSave,
  onClose,
}: {
  initial?: ChartData
  onSave: (chart: ChartData) => void
  onClose: () => void
}) {
  const returnFocus = useRef(document.activeElement)
  const id = useId()
  const [kind, setKind] = useState<ChartKind>(initial?.kind ?? "bar")
  const [title, setTitle] = useState(initial?.title ?? "")
  const [rows, setRows] = useState(
    initial?.points.map((p) => `${p.label}\t${p.value}`).join("\n") ?? "",
  )
  const [error, setError] = useState("")
  function submit(event: FormEvent) {
    event.preventDefault()
    try {
      onSave(parseChart({ title, kind, points: parseRows(rows) }))
      onClose()
    } catch (err) {
      setError(err instanceof Error ? err.message : "请检查图表数据。")
    }
  }
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      <DialogContent
        className="journal-dialog"
        onCloseAutoFocus={(event) => {
          event.preventDefault()
          if (returnFocus.current instanceof HTMLElement)
            returnFocus.current.focus({ preventScroll: true })
        }}
      >
        <DialogTitle>{initial ? "编辑图表" : "插入图表"}</DialogTitle>
        <DialogDescription className="sr-only">
          选择类型并填写图表数据。
        </DialogDescription>
        <form className="chart-form" onSubmit={submit}>
          <div className="field">
            <label htmlFor={`${id}-kind`}>图表类型</label>
            <select
              id={`${id}-kind`}
              value={kind}
              onChange={(e) => setKind(e.target.value as ChartKind)}
            >
              {Object.entries(chartKinds).map(([key, label]) => (
                <option key={key} value={key}>
                  {label}
                </option>
              ))}
            </select>
          </div>
          <div className="field">
            <label htmlFor={`${id}-title`}>图表标题（选填）</label>
            <Input
              id={`${id}-title`}
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              maxLength={limits.titleChars}
            />
          </div>
          <div className="field">
            <label htmlFor={`${id}-data`}>图表数据</label>
            <Textarea
              id={`${id}-data`}
              value={rows}
              onChange={(e) => setRows(e.target.value)}
              rows={5}
              aria-describedby={`${id}-help`}
              placeholder={"周一，12\n周二，18\n周三，15"}
              required
            />
          </div>
          <p className="field-help" id={`${id}-help`}>
            每行填写标签和数值，用逗号分隔，也可以从表格粘贴两列数据。最多{" "}
            {limits.chartPoints} 行。
          </p>
          {error && (
            <p className="form-error" role="alert">
              {error}
            </p>
          )}
          <DialogFooter>
            <Button type="submit">{initial ? "保存图表" : "插入图表"}</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
