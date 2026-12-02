import StarterKit from "@tiptap/starter-kit"
import Image from "@tiptap/extension-image"
import Placeholder from "@tiptap/extension-placeholder"
import { covers, safeLink } from "@/lib/site"

function allowedImage(src: string) {
  return (
    covers.some((p) => p.src === src) ||
    /^\/media\/[a-f\d-]{36}\.jpg$/.test(src)
  )
}
const LocalImage = Image.extend({
  parseHTML() {
    return [
      {
        tag: "img[src]",
        getAttrs: (element) =>
          allowedImage(element.getAttribute("src") ?? "") ? null : false,
      },
    ]
  },
  addInputRules() {
    return []
  },
})
export const extensions = [
  StarterKit.configure({
    heading: { levels: [2, 3] },
    link: { openOnClick: false, isAllowedUri: (url) => safeLink(url) },
    trailingNode: false,
  }),
  LocalImage.configure({ allowBase64: false }),
  Placeholder.configure({ placeholder: "从这里写下第一段…" }),
]
