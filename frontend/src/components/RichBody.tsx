import { Fragment, type ReactNode } from "react"
import type { JSONContent } from "@tiptap/react"
import { photoInfo, safeLink } from "@/lib/site"
import { readChart } from "@/lib/chart"
import { ArticleChart } from "./ArticleChart"
import { ArticleImage } from "./ArticleImage"

function render(node: JSONContent, index: number): ReactNode {
  const children = node.content?.map(render)
  switch (node.type) {
    case "doc":
      return <Fragment key={index}>{children}</Fragment>
    case "paragraph":
      return <p key={index}>{children ?? <br />}</p>
    case "heading":
      return node.attrs?.level === 3 ? (
        <h3 key={index}>{children}</h3>
      ) : (
        <h2 key={index}>{children}</h2>
      )
    case "blockquote":
      return <blockquote key={index}>{children}</blockquote>
    case "bulletList":
      return <ul key={index}>{children}</ul>
    case "orderedList":
      return (
        <ol key={index} start={node.attrs?.start}>
          {children}
        </ol>
      )
    case "listItem":
      return <li key={index}>{children}</li>
    case "codeBlock":
      return (
        <pre key={index}>
          <code>{children}</code>
        </pre>
      )
    case "horizontalRule":
      return <hr key={index} />
    case "hardBreak":
      return <br key={index} />
    case "table":
      return (
        <div
          key={index}
          className="tableWrapper"
          role="region"
          aria-label="文章表格"
          tabIndex={0}
        >
          <table>
            <tbody>{children}</tbody>
          </table>
        </div>
      )
    case "tableRow":
      return <tr key={index}>{children}</tr>
    case "tableHeader":
    case "tableCell": {
      const Cell = node.type === "tableHeader" ? "th" : "td"
      const widths: number[] | undefined = node.attrs?.colwidth
      return (
        <Cell
          key={index}
          colSpan={node.attrs?.colspan}
          rowSpan={node.attrs?.rowspan}
          style={{
            textAlign: node.attrs?.align,
            width: widths?.reduce((sum, width) => sum + width, 0) || undefined,
          }}
        >
          {children}
        </Cell>
      )
    }
    case "chart": {
      const chart = readChart(node.attrs)
      return chart && <ArticleChart key={index} chart={chart} />
    }
    case "image":
      return (
        <ArticleImage
          key={index}
          src={node.attrs?.src}
          alt={node.attrs?.alt || photoInfo(node.attrs?.src)?.alt || ""}
          loading="lazy"
          decoding="async"
        />
      )
    case "text": {
      let text: ReactNode = node.text
      for (const mark of node.marks ?? []) {
        switch (mark.type) {
          case "bold":
            text = <strong>{text}</strong>
            break
          case "italic":
            text = <em>{text}</em>
            break
          case "underline":
            text = <u>{text}</u>
            break
          case "strike":
            text = <s>{text}</s>
            break
          case "code":
            text = <code>{text}</code>
            break
          case "link":
            if (safeLink(mark.attrs?.href))
              text = (
                <a href={mark.attrs?.href} rel="noopener noreferrer">
                  {text}
                </a>
              )
            break
        }
      }
      return <Fragment key={index}>{text}</Fragment>
    }
    default:
      return null
  }
}

// 阅读页只需这个节点渲染器，无需加载编辑器或把字符串作为 HTML 插入 DOM。
export function RichBody({ body }: { body: JSONContent }) {
  return <div className="prose">{render(body, 0)}</div>
}
