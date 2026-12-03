import { useState, type ComponentProps } from "react"
import { Maximize, Minimize, X } from "lucide-react"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogTitle,
  DialogTrigger,
} from "./ui/dialog"

type Props = Pick<
  ComponentProps<"img">,
  "width" | "height" | "loading" | "decoding" | "className"
> & {
  src: string
  alt: string
}

export function ArticleImage({ src, alt, className = "", ...props }: Props) {
  const [original, setOriginal] = useState(false)
  return (
    <Dialog
      onOpenChange={(open) => {
        if (open) setOriginal(false)
      }}
    >
      <DialogTrigger asChild>
        <button
          type="button"
          className={`article-image ${className}`}
          aria-label={alt ? `查看大图 · ${alt}` : "查看大图"}
        >
          <img src={src} alt={alt} {...props} />
        </button>
      </DialogTrigger>
      <DialogContent
        className="image-lightbox"
        showCloseButton={false}
        aria-describedby={undefined}
      >
        <div className="lightbox-tools">
          <DialogTitle className="sr-only">{alt || "图片大图"}</DialogTitle>
          <button type="button" onClick={() => setOriginal(!original)}>
            {original ? <Minimize /> : <Maximize />}
            {original ? "适应屏幕" : "原始尺寸"}
          </button>
          <DialogClose asChild>
            <button type="button" aria-label="关闭大图">
              <X />
            </button>
          </DialogClose>
        </div>
        <div
          className="lightbox-view"
          data-original={original}
          tabIndex={original ? 0 : undefined}
          role="region"
          aria-label="大图"
        >
          <img src={src} alt={alt} />
        </div>
      </DialogContent>
    </Dialog>
  )
}
