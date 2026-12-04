use super::{Node, local_image, valid_link};
use serde_json::Value;

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub(crate) fn first_paragraph(node: &Node) -> Option<String> {
    if node.kind == "paragraph" {
        let text: String = node
            .content
            .iter()
            .map(|n| n.text.as_deref().unwrap_or(" "))
            .collect();
        let text = text.trim();
        if !text.is_empty() {
            return Some(text.chars().take(160).collect());
        }
    }
    node.content.iter().find_map(first_paragraph)
}

fn element(tag: &str, inner: &str) -> String {
    format!("<{tag}>{inner}</{tag}>")
}

fn marked_text(node: &Node) -> String {
    let mut text = escape(node.text.as_deref().unwrap_or_default());
    for mark in &node.marks {
        text = match mark.kind.as_str() {
            "bold" => element("strong", &text),
            "italic" => element("em", &text),
            "underline" => element("u", &text),
            "strike" => element("s", &text),
            "code" => element("code", &text),
            "link" => {
                let Some(href) = mark
                    .attrs
                    .get("href")
                    .and_then(Value::as_str)
                    .filter(|s| valid_link(s))
                else {
                    continue;
                };
                format!(
                    "<a href=\"{}\" rel=\"noopener noreferrer\">{text}</a>",
                    escape(href)
                )
            }
            _ => continue,
        };
    }
    text
}

fn chart(node: &Node) -> String {
    let title = node
        .attrs
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut html = format!(
        "<figure><figcaption>{}</figcaption><table><tbody>",
        escape(title)
    );
    if let Some(points) = node.attrs.get("points").and_then(Value::as_array) {
        for point in points {
            if let (Some(label), Some(value)) =
                (point["label"].as_str(), point["value"].as_number())
            {
                html.push_str(&format!(
                    "<tr><th scope=\"row\">{}</th><td>{value}</td></tr>",
                    escape(label)
                ));
            }
        }
    }
    html.push_str("</tbody></table></figure>");
    html
}

// 标签来自编辑器支持的节点类型。文本、链接和图片属性在写入 HTML 前单独处理。
pub(crate) fn render(node: &Node) -> String {
    let children: String = node.content.iter().map(render).collect();
    match node.kind.as_str() {
        "text" => marked_text(node),
        "paragraph" => element("p", &children),
        "heading" if node.attrs.get("level").and_then(Value::as_u64) == Some(3) => {
            element("h3", &children)
        }
        "heading" => element("h2", &children),
        "blockquote" => element("blockquote", &children),
        "bulletList" => element("ul", &children),
        "orderedList" => {
            let start = node.attrs.get("start").and_then(Value::as_u64).unwrap_or(1);
            format!("<ol start=\"{start}\">{children}</ol>")
        }
        "listItem" => element("li", &children),
        "codeBlock" => format!("<pre><code>{children}</code></pre>"),
        "hardBreak" => "<br>".into(),
        "horizontalRule" => "<hr>".into(),
        "image" => {
            let Some(src) = node
                .attrs
                .get("src")
                .and_then(Value::as_str)
                .filter(|s| local_image(s))
            else {
                return String::new();
            };
            let alt = node
                .attrs
                .get("alt")
                .and_then(Value::as_str)
                .unwrap_or_default();
            format!(
                "<img src=\"{}\" alt=\"{}\" loading=\"lazy\">",
                escape(src),
                escape(alt)
            )
        }
        "table" => {
            format!("<div class=\"tableWrapper\"><table><tbody>{children}</tbody></table></div>")
        }
        "tableRow" => element("tr", &children),
        "tableCell" | "tableHeader" => {
            let tag = if node.kind == "tableHeader" {
                "th"
            } else {
                "td"
            };
            let span = |name| node.attrs.get(name).and_then(Value::as_u64).unwrap_or(1);
            format!(
                "<{tag} colspan=\"{}\" rowspan=\"{}\">{children}</{tag}>",
                span("colspan"),
                span("rowspan")
            )
        }
        "chart" => chart(node),
        _ => children,
    }
}
