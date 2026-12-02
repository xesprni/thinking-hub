import type { EditableContent } from "@/lib/api"
import { AboutContent } from "@/pages/About"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog"
import { AiPercentage, Category } from "@/components/common"
import { RichBody } from "@/components/RichBody"

export function PreviewDialog({
  preview,
  onClose,
}: {
  preview: EditableContent | null
  onClose: () => void
}) {
  return (
    <Dialog
      open={!!preview}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      <DialogContent className="journal-dialog preview-dialog">
        <DialogTitle>阅读预览</DialogTitle>
        <DialogDescription className="sr-only">
          当前草稿的阅读效果。
        </DialogDescription>
        {preview &&
          (preview.category === undefined ? (
            <AboutContent page={preview} preview />
          ) : (
            <article>
              <Category value={preview.category} />
              <h1>{preview.title || "无标题草稿"}</h1>
              <p className="preview-excerpt">{preview.excerpt}</p>
              <AiPercentage value={preview.aiPercentage} />
              <img
                className="preview-cover"
                src={preview.cover}
                alt="文章封面"
              />
              <RichBody body={preview.body} />
            </article>
          ))}
      </DialogContent>
    </Dialog>
  )
}
