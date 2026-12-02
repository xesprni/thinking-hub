import { useLayoutEffect, useRef, useState } from "react"
import {
  Check,
  ChevronDown,
  ImagePlus,
  SlidersHorizontal,
  Upload,
} from "lucide-react"
import { Button } from "@/components/ui/button"
import { Textarea } from "@/components/ui/textarea"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { errorMessage, uploadPhoto, type EditableContent } from "@/lib/api"
import { covers, limits, photoInfo, view } from "@/lib/site"
import { useCategories } from "@/lib/categories"

export type EditorFields = Omit<EditableContent, "body">
export function EditorSettings({
  fields,
  change,
}: {
  fields: EditorFields
  change: <K extends keyof EditorFields>(name: K, value: EditorFields[K]) => void
}) {
  const [coverOpen, setCoverOpen] = useState(false)
  const isPage = fields.category === undefined
  const categories = useCategories()
  const [mediaBusy, setMediaBusy] = useState(false)
  const [mediaError, setMediaError] = useState("")
  const photoInput = useRef<HTMLInputElement>(null)
  const settings = useRef<HTMLDetailsElement>(null)
  useLayoutEffect(() => {
    const desktop = window.matchMedia("(min-width: 52rem)")
    function fitLayout() {
      if (settings.current) settings.current.open = desktop.matches
    }
    fitLayout()
    desktop.addEventListener("change", fitLayout)
    return () => desktop.removeEventListener("change", fitLayout)
  }, [])
  async function coverUpload(file?: File) {
    if (!file) return
    setMediaBusy(true)
    setMediaError("")
    try {
      change("cover", await uploadPhoto(file))
      setCoverOpen(false)
    } catch (e) {
      setMediaError(errorMessage(e))
    } finally {
      setMediaBusy(false)
    }
  }
  return (
    <Dialog
      open={coverOpen}
      onOpenChange={(open) => {
        if (!mediaBusy) setCoverOpen(open)
      }}
    >
      <aside className="edit-side" aria-labelledby="settings-heading">
        <details ref={settings}>
          <summary>
            <h2 id="settings-heading">
              <SlidersHorizontal size={17} />
              {isPage ? "页面设置" : "文章设置"}
              <ChevronDown size={16} className="settings-chevron" />
            </h2>
          </summary>
          <div className="settings-fields">
            {!isPage && (
              <div className="field">
                <label htmlFor="post-category">分类</label>
                <select
                  id="post-category"
                  value={fields.category}
                  disabled={!categories.data}
                  onChange={(e) => change("category", e.target.value)}
                >
                  {!categories.data?.some(
                    (c) => c.name === fields.category,
                  ) && <option disabled>{fields.category}</option>}
                  {categories.data?.map((c) => (
                    <option key={c.id}>{c.name}</option>
                  ))}
                </select>
                {categories.error && (
                  <Button
                    type="button"
                    variant="outline"
                    onClick={categories.refresh}
                  >
                    重新加载分类
                  </Button>
                )}
              </div>
            )}
            <div className="field">
              <div className="field-heading">
                <label htmlFor="post-excerpt">
                  {isPage ? "页面简介" : "文章摘要"}
                </label>
                <span className="field-count">
                  {fields.excerpt.length} / {limits.excerptChars}
                </span>
              </div>
              <Textarea
                id="post-excerpt"
                rows={4}
                maxLength={limits.excerptChars}
                value={fields.excerpt}
                onChange={(e) => change("excerpt", e.target.value)}
                placeholder={
                  isPage ? "写一段关于本站的介绍…" : "写一段显示在列表里的简介…"
                }
              />
            </div>
            {!isPage && (
              <div className="field ai-setting">
                <label>
                  <input
                    type="checkbox"
                    checked={fields.aiPercentage != null}
                    onChange={(e) =>
                      change(
                        "aiPercentage",
                        e.currentTarget.checked ? 0 : undefined,
                      )
                    }
                  />
                  显示 AI 占比
                </label>
                {fields.aiPercentage != null && (
                  <div className="ai-setting-range">
                    <input
                      type="range"
                      aria-label="AI 占比"
                      aria-valuetext={`${fields.aiPercentage}%`}
                      min={0}
                      max={100}
                      step={1}
                      value={fields.aiPercentage}
                      onChange={(e) =>
                        change("aiPercentage", e.currentTarget.valueAsNumber)
                      }
                    />
                    <span aria-hidden="true">{fields.aiPercentage}%</span>
                  </div>
                )}
              </div>
            )}
            <div className="field">
              封面图片
              <DialogTrigger asChild>
                <button
                  type="button"
                  className="cover-picker"
                  aria-label="更换封面"
                  onClick={() => setMediaError("")}
                >
                  <img
                    src={fields.cover}
                    alt={photoInfo(fields.cover)?.alt ?? "当前封面"}
                  />
                  <span>
                    <ImagePlus size={14} />
                    更换封面
                  </span>
                </button>
              </DialogTrigger>
            </div>
          </div>
        </details>
      </aside>
      <DialogContent className="journal-dialog">
        <DialogTitle>选择封面</DialogTitle>
        <DialogDescription>从图库选择，或上传自己的照片。</DialogDescription>
        <div className="cover-choices">
          {covers.map((p) => (
            <button
              key={p.src}
              disabled={mediaBusy}
              aria-label={p.caption}
              aria-pressed={fields.cover === p.src}
              onClick={() => {
                change("cover", p.src)
                setCoverOpen(false)
              }}
            >
              <img src={p.src} alt={p.alt} />
              {fields.cover === p.src && <Check />}
            </button>
          ))}
        </div>
        {mediaError && (
          <p className="form-error" role="alert">
            {mediaError}
          </p>
        )}
        <input
          ref={photoInput}
          type="file"
          hidden
          aria-label="选择封面文件"
          accept={view.uploadTypes}
          onChange={(e) => {
            void coverUpload(e.target.files?.[0])
            e.target.value = ""
          }}
        />
        <Button
          variant="outline"
          disabled={mediaBusy}
          onClick={() => photoInput.current?.click()}
        >
          <Upload />
          {mediaBusy ? "正在处理…" : "上传图片"}
        </Button>
      </DialogContent>
    </Dialog>
  )
}
