import { useRef, useState } from "react"
import { type Editor, useEditorState } from "@tiptap/react"
import {
  Bold,
  ChartColumn,
  Code2,
  Heading2,
  Heading3,
  ImagePlus,
  Italic,
  Link2,
  List,
  ListOrdered,
  Quote,
  Redo2,
  Table2,
  Underline,
  Undo2,
  Unlink,
  type LucideIcon,
} from "lucide-react"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogTitle,
} from "@/components/ui/dialog"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { errorMessage, uploadPhoto } from "@/lib/api"
import { safeLink, view } from "@/lib/site"
import { readChart } from "@/lib/chart"
import { ChartDialog } from "./ChartDialog"

type Tool = {
  label: string
  Icon: LucideIcon
  active?: boolean
  disabled?: boolean
  run: () => void
}

const tableActions = [
  ["addRowAfter", "下方加行"],
  ["addColumnAfter", "右侧加列"],
  ["toggleHeaderRow", "切换表头"],
  ["mergeCells", "合并单元格"],
  ["splitCell", "拆分单元格"],
  ["deleteRow", "删除行"],
  ["deleteColumn", "删除列"],
  ["deleteTable", "删除表格"],
] as const

export function Toolbar({
  editor,
  onUploading,
}: {
  editor: Editor
  onUploading: (busy: boolean) => void
}) {
  const file = useRef<HTMLInputElement>(null)
  const [uploading, setUploading] = useState(false)
  const [error, setError] = useState("")
  const [linkOpen, setLinkOpen] = useState(false)
  const [chartOpen, setChartOpen] = useState(false)
  const [url, setUrl] = useState("")
  const [linkError, setLinkError] = useState("")
  // 订阅按钮选中态，而不是整棵文档；移动光标不会让写作页和侧栏全部重绘。
  const state = useEditorState({
    editor,
    selector: ({ editor: e }) => {
      const table = e.isActive("table")
      const can = e.can()
      return {
        bold: e.isActive("bold"),
        italic: e.isActive("italic"),
        underline: e.isActive("underline"),
        h2: e.isActive("heading", { level: 2 }),
        h3: e.isActive("heading", { level: 3 }),
        bullet: e.isActive("bulletList"),
        ordered: e.isActive("orderedList"),
        quote: e.isActive("blockquote"),
        code: e.isActive("codeBlock"),
        link: e.isActive("link"),
        chart: e.isActive("chart"),
        table,
        tableActions: table
          ? tableActions.map(([command, label]) => ({
              command,
              label,
              enabled: can[command](),
            }))
          : [],
        undo: can.undo(),
        redo: can.redo(),
      }
    },
  })
  const chain = () => editor.chain().focus()
  const groups: { label: string; tools: Tool[] }[] = [
    {
      label: "标题级别",
      tools: [
        {
          label: "二级标题",
          Icon: Heading2,
          active: state.h2,
          run: () => chain().toggleHeading({ level: 2 }).run(),
        },
        {
          label: "三级标题",
          Icon: Heading3,
          active: state.h3,
          run: () => chain().toggleHeading({ level: 3 }).run(),
        },
      ],
    },
    {
      label: "文字样式",
      tools: [
        {
          label: "加粗",
          Icon: Bold,
          active: state.bold,
          run: () => chain().toggleBold().run(),
        },
        {
          label: "斜体",
          Icon: Italic,
          active: state.italic,
          run: () => chain().toggleItalic().run(),
        },
        {
          label: "下划线",
          Icon: Underline,
          active: state.underline,
          run: () => chain().toggleUnderline().run(),
        },
      ],
    },
    {
      label: "插入内容",
      tools: [
        {
          label: "链接",
          Icon: Link2,
          active: state.link,
          run: () => {
            setUrl(editor.getAttributes("link").href ?? "")
            setLinkError("")
            setLinkOpen(true)
          },
        },
        {
          label: "插入图片",
          Icon: ImagePlus,
          disabled: uploading,
          run: () => file.current?.click(),
        },
        {
          label: "插入表格",
          Icon: Table2,
          active: state.table,
          disabled: state.table,
          run: () =>
            chain()
              .insertTable({ rows: 3, cols: 3, withHeaderRow: true })
              .run(),
        },
        {
          label: state.chart ? "编辑选中图表" : "插入图表",
          Icon: ChartColumn,
          active: state.chart,
          run: () => setChartOpen(true),
        },
      ],
    },
    {
      label: "段落格式",
      tools: [
        {
          label: "无序列表",
          Icon: List,
          active: state.bullet,
          run: () => chain().toggleBulletList().run(),
        },
        {
          label: "有序列表",
          Icon: ListOrdered,
          active: state.ordered,
          run: () => chain().toggleOrderedList().run(),
        },
        {
          label: "引用",
          Icon: Quote,
          active: state.quote,
          run: () => chain().toggleBlockquote().run(),
        },
        {
          label: "代码块",
          Icon: Code2,
          active: state.code,
          run: () => chain().toggleCodeBlock().run(),
        },
      ],
    },
    {
      label: "编辑历史",
      tools: [
        {
          label: "撤销",
          Icon: Undo2,
          disabled: !state.undo,
          run: () => chain().undo().run(),
        },
        {
          label: "重做",
          Icon: Redo2,
          disabled: !state.redo,
          run: () => chain().redo().run(),
        },
      ],
    },
  ]
  async function image(selected?: File) {
    if (!selected) return
    setUploading(true)
    onUploading(true)
    setError("")
    try {
      const src = await uploadPhoto(selected)
      if (!editor.isDestroyed)
        chain()
          .setImage({ src, alt: selected.name.replace(/\.[^.]+$/, "") })
          .run()
    } catch (e) {
      setError(errorMessage(e))
    } finally {
      setUploading(false)
      onUploading(false)
    }
  }
  function applyLink() {
    const href = url.trim()
    if (!safeLink(href)) {
      setLinkError("请输入完整的 http 或 https 地址。")
      return
    }
    const command = chain().extendMarkRange("link")
    if (editor.state.selection.empty && !state.link) {
      command
        .insertContent({
          type: "text",
          text: href,
          marks: [{ type: "link", attrs: { href } }],
        })
        .run()
    } else command.setLink({ href }).run()
    setLinkOpen(false)
  }
  return (
    <>
      <div className="editor-tools" role="group" aria-label="正文格式">
        {groups.map((group) => (
          <div
            className={
              group.label === "编辑历史"
                ? "tool-group history-tools"
                : "tool-group"
            }
            key={group.label}
            role="group"
            aria-label={group.label}
          >
            {group.tools.map(({ label, Icon, active, disabled, run }) => (
              <button
                key={label}
                type="button"
                title={label}
                aria-label={label}
                aria-pressed={active}
                disabled={disabled}
                onMouseDown={(e) => e.preventDefault()}
                onClick={run}
              >
                <Icon />
              </button>
            ))}
          </div>
        ))}
        {state.table && (
          <div
            className="table-tools"
            role="group"
            aria-label="表格操作"
            onMouseDown={(e) => e.preventDefault()}
          >
            {state.tableActions.map(({ command, label, enabled }) =>
              !enabled &&
              (command === "mergeCells" || command === "splitCell") ? null : (
                <button
                  key={command}
                  type="button"
                  disabled={!enabled}
                  onClick={() => chain()[command]().run()}
                >
                  {label}
                </button>
              ),
            )}
          </div>
        )}
      </div>
      <input
        type="file"
        hidden
        aria-label="选择正文图片"
        accept={view.uploadTypes}
        ref={file}
        onChange={(e) => {
          void image(e.target.files?.[0])
          e.target.value = ""
        }}
      />
      {uploading && (
        <p className="field-help" role="status">
          正在处理图片…
        </p>
      )}
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      {chartOpen && (
        <ChartDialog
          initial={
            state.chart
              ? (readChart(editor.getAttributes("chart")) ?? undefined)
              : undefined
          }
          onSave={(chart) =>
            state.chart
              ? chain().updateAttributes("chart", chart).run()
              : chain().insertContent({ type: "chart", attrs: chart }).run()
          }
          onClose={() => setChartOpen(false)}
        />
      )}
      <Dialog open={linkOpen} onOpenChange={setLinkOpen}>
        <DialogContent
          className="journal-dialog"
          onCloseAutoFocus={(e) => {
            e.preventDefault()
            editor.commands.focus()
          }}
        >
          <DialogTitle>插入链接</DialogTitle>
          <DialogDescription>
            为选中的文字添加网址，或直接插入网址。
          </DialogDescription>
          <form
            onSubmit={(e) => {
              e.preventDefault()
              applyLink()
            }}
          >
            <label className="field">
              链接地址
              <Input
                value={url}
                onChange={(e) => setUrl(e.target.value)}
                autoFocus
                inputMode="url"
                placeholder="https://"
              />
            </label>
            {linkError && <p className="form-error">{linkError}</p>}
            <DialogFooter>
              {state.link && (
                <Button
                  type="button"
                  variant="outline"
                  onClick={() => {
                    chain().extendMarkRange("link").unsetLink().run()
                    setLinkOpen(false)
                  }}
                >
                  <Unlink />
                  移除链接
                </Button>
              )}
              <Button type="submit">应用链接</Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </>
  )
}
