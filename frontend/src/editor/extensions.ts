import StarterKit from "@tiptap/starter-kit"
import Image from "@tiptap/extension-image"
import Placeholder from "@tiptap/extension-placeholder"
import { TableKit } from "@tiptap/extension-table"
import { covers, safeLink } from "@/lib/site"
import { ChartNode } from "./ChartNode"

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
    // 放在文末的表格和图表下方也要有一个可以继续写作的段落。
    trailingNode: {
      notAfter: [
        "heading",
        "blockquote",
        "bulletList",
        "orderedList",
        "codeBlock",
        "horizontalRule",
        "image",
      ],
    },
  }),
  LocalImage.configure({ allowBase64: false }),
  TableKit.configure({ table: { renderWrapper: true } }),
  ChartNode,
  Placeholder.configure({ placeholder: "从这里写下第一段…" }),
]
