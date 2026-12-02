import { useCallback, useEffect, useRef, useState } from "react"
import { Link, useBlocker, useParams } from "react-router"
import { EditorContent, useEditor, type Editor } from "@tiptap/react"
import { extensions } from "./extensions"
import {
  ChevronLeft,
  CircleAlert,
  Clock3,
  CloudCheck,
  CloudUpload,
  Eye,
  Save,
  Send,
} from "lucide-react"
import { Button } from "@/components/ui/button"
import { Textarea } from "@/components/ui/textarea"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogTitle,
} from "@/components/ui/dialog"
import { Failure, Loading, useTitle } from "@/components/common"
import { PreviewDialog } from "./PreviewDialog"
import { EditorSettings, type EditorFields } from "./EditorSettings"
import { PasskeyLogin } from "@/pages/admin/PasskeyLogin"
import {
  ApiError,
  useResource,
  type EditableContent,
  type EditorDraft,
} from "@/lib/api"
import { endpoints, limits, paths } from "@/lib/site"
import { Toolbar } from "./Toolbar"
import { useDraftSave } from "./useDraftSave"

const saveStates = {
  saved: { label: "草稿已保存", Icon: CloudCheck },
  dirty: { label: "有待保存的修改", Icon: Clock3 },
  saving: { label: "正在保存…", Icon: CloudUpload },
  error: { label: "保存需要处理", Icon: CircleAlert },
}

type EditorTarget = {
  endpoint: string
  publicPath: string
  filename: string
  about: boolean
}

function EditorForm({
  initial,
  target,
}: {
  initial: EditorDraft
  target: EditorTarget
}) {
  const [fields, setFields] = useState<EditorFields>(() => ({
    title: initial.article.title,
    excerpt: initial.article.excerpt,
    category: initial.article.category,
    cover: initial.article.cover,
    aiPercentage: initial.article.aiPercentage,
  }))
  const fieldsRef = useRef(fields)
  const editorRef = useRef<Editor | null>(null)
  const [preview, setPreview] = useState<EditableContent | null>(null)
  const [unlockOpen, setUnlockOpen] = useState(false)
  const [uploading, setUploading] = useState(false)
  const [publishedNote, setPublishedNote] = useState(false)
  const snapshot = useCallback(
    () => ({
      ...fieldsRef.current,
      body: editorRef.current?.getJSON() ?? initial.article.body,
    }),
    [initial],
  )
  const composing = useCallback(
    () => editorRef.current?.view.composing ?? false,
    [],
  )
  const save = useDraftSave(target.endpoint, initial, snapshot, composing)
  const editor = useEditor(
    {
      extensions,
      content: initial.article.body,
      injectCSS: false,
      injectNonce: document.querySelector<HTMLMetaElement>(
        'meta[name="journal-style-nonce"]',
      )?.content,
      immediatelyRender: false,
      shouldRerenderOnTransaction: false,
      editorProps: {
        attributes: {
          class: "prose edit-body",
          role: "textbox",
          "aria-label": target.about ? "页面正文" : "文章正文",
          "aria-multiline": "true",
        },
      },
      onUpdate: () => {
        setPublishedNote(false)
        save.changed()
      },
    },
    [target.endpoint],
  )
  useEffect(() => {
    editorRef.current = editor
    return () => {
      editorRef.current = null
    }
  }, [editor])
  useTitle(target.about ? "编辑关于页" : initial.article.title || "新建文章")
  const blocker = useBlocker(() => uploading || save.isDirty())
  function change<K extends keyof EditorFields>(name: K, value: EditorFields[K]) {
    const next = { ...fieldsRef.current, [name]: value }
    fieldsRef.current = next
    setFields(next)
    setPublishedNote(false)
    save.changed()
  }
  useEffect(() => {
    function shortcut(e: KeyboardEvent) {
      if (
        (e.metaKey || e.ctrlKey) &&
        e.key.toLowerCase() === "s" &&
        !e.isComposing
      ) {
        e.preventDefault()
        void save.persist()
      }
    }
    window.addEventListener("keydown", shortcut)
    return () => window.removeEventListener("keydown", shortcut)
  }, [save.persist])
  function exportDraft() {
    const url = URL.createObjectURL(
      new Blob([JSON.stringify(snapshot(), null, 2)], {
        type: "application/json",
      }),
    )
    const a = document.createElement("a")
    a.href = url
    a.download = target.filename
    a.click()
    window.setTimeout(() => URL.revokeObjectURL(url), 1000)
  }
  const { label: saveLabel, Icon: SaveIcon } = saveStates[save.status]
  const showPublished = publishedNote && save.status === "saved"
  return (
    <div className="wrap document-page studio-editor">
      <Link className="back-link" to={paths.admin}>
        <ChevronLeft />
        返回写作台
      </Link>
      <header className="edit-heading">
        <div className="edit-heading-main">
          <h1>
            {target.about
              ? "编辑关于页"
              : save.meta.published || initial.article.title
                ? "编辑手记"
                : "新建手记"}
          </h1>
          <div className="save-line" role="status">
            <span className="save-state" data-status={save.status}>
              <SaveIcon size={15} />
              {showPublished ? "已发布" : saveLabel}
            </span>
            {showPublished && (
              <Link to={target.publicPath}>
                {target.about ? "查看关于页" : "查看文章"}
              </Link>
            )}
            {save.meta.hasChanges && <span>公开版本待更新</span>}
          </div>
        </div>
        <div
          className="button-row edit-buttons"
          role="group"
          aria-label={target.about ? "页面操作" : "手记操作"}
        >
          <Button variant="outline" onClick={() => setPreview(snapshot())}>
            <Eye />
            预览
          </Button>
          <Button
            variant="outline"
            onClick={() => {
              void save.persist()
            }}
            disabled={save.status === "saving"}
          >
            <Save />
            保存草稿
          </Button>
          <Button
            onClick={async () => {
              if (await save.persist(true)) setPublishedNote(!save.isDirty())
            }}
            disabled={save.status === "saving" || uploading}
          >
            <Send />
            {save.meta.published ? "发布更新" : "发布文章"}
          </Button>
        </div>
      </header>
      {save.error && (
        <div className="save-error" role="alert">
          <span>{save.error.message}</span>
          {save.error instanceof ApiError && save.error.status === 401 ? (
            <Button size="sm" onClick={() => setUnlockOpen(true)}>
              重新登录
            </Button>
          ) : (
            <Button size="sm" variant="outline" onClick={exportDraft}>
              下载当前草稿
            </Button>
          )}
        </div>
      )}
      <div className="editor-layout">
        <EditorSettings fields={fields} change={change} />
        <section
          className="writing-sheet"
          aria-label={target.about ? "页面内容" : "手记内容"}
        >
          <div className="sheet-title">
            <label className="title-field" htmlFor="post-title">
              {target.about ? "页面标题" : "文章标题"}
            </label>
            <div className="title-entry" data-title={fields.title}>
              <Textarea
                id="post-title"
                className="title-input"
                rows={1}
                maxLength={limits.titleChars}
                value={fields.title}
                onChange={(e) =>
                  change("title", e.target.value.replace(/[\r\n]+/g, " "))
                }
                onKeyDown={(e) => {
                  if (
                    e.key === "Enter" &&
                    !e.nativeEvent.isComposing &&
                    e.nativeEvent.keyCode !== 229
                  ) {
                    e.preventDefault()
                    editor?.commands.focus("start")
                  }
                }}
                placeholder={
                  target.about ? "给关于页起个标题" : "给手记起个标题"
                }
              />
            </div>
          </div>
          {editor ? (
            <>
              <Toolbar editor={editor} onUploading={setUploading} />
              <EditorContent editor={editor} />
            </>
          ) : (
            <Loading />
          )}
        </section>
      </div>
      <PreviewDialog preview={preview} onClose={() => setPreview(null)} />
      <Dialog open={unlockOpen} onOpenChange={setUnlockOpen}>
        <DialogContent className="journal-dialog">
          <DialogTitle>重新登录写作台</DialogTitle>
          <DialogDescription>登录后会自动保存当前修改。</DialogDescription>
          <PasskeyLogin
            onSuccess={() => {
              setUnlockOpen(false)
              void save.persist()
            }}
          />
        </DialogContent>
      </Dialog>
      <Dialog
        open={blocker.state === "blocked"}
        onOpenChange={(open) => {
          if (!open) blocker.reset?.()
        }}
      >
        <DialogContent className="journal-dialog">
          <DialogTitle>离开前保存修改？</DialogTitle>
          <DialogDescription>本次编辑的内容尚未确认保存。</DialogDescription>
          {save.error && <p className="form-error">{save.error.message}</p>}
          <DialogFooter>
            <Button variant="ghost" onClick={() => blocker.proceed?.()}>
              放弃修改并离开
            </Button>
            <Button variant="outline" onClick={() => blocker.reset?.()}>
              继续编辑
            </Button>
            <Button
              disabled={uploading}
              onClick={async () => {
                if (await save.persist()) blocker.proceed?.()
              }}
            >
              保存并离开
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  )
}

export default function Workspace({ about = false }: { about?: boolean }) {
  const { id = "" } = useParams()
  const [revision, refresh] = useState(0)
  const target: EditorTarget = about
    ? {
        about,
        endpoint: endpoints.adminAbout,
        publicPath: paths.about,
        filename: "关于页.json",
      }
    : {
        about,
        endpoint: endpoints.draft(id),
        publicPath: paths.post(id),
        filename: `手记-${id}.json`,
      }
  const { data, error } = useResource<EditorDraft>(target.endpoint, revision)
  if (error)
    return <Failure error={error} retry={() => refresh((n) => n + 1)} />
  return data ? (
    <EditorForm key={target.endpoint} initial={data} target={target} />
  ) : (
    <Loading />
  )
}
