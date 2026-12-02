use crate::{
    ApiError, ApiResult,
    config::{JOURNAL, document},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use url::Url;
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Article {
    pub title: String,
    pub excerpt: String,
    pub category: String,
    pub cover: String,
    pub body: Node,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_percentage: Option<u8>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content: Vec<Node>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub attrs: Map<String, Value>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub attrs: Map<String, Value>,
}

pub fn local_image(src: &str) -> bool {
    if JOURNAL.covers.iter().any(|cover| src == cover.src) {
        return true;
    }
    src.strip_prefix("/media/")
        .and_then(|s| s.strip_suffix(".jpg"))
        .and_then(|id| Uuid::parse_str(id).ok().map(|uuid| uuid.to_string() == id))
        .unwrap_or(false)
}

fn valid_link(href: &str) -> bool {
    href.len() <= document::MAX_HREF
        && !href.chars().any(|ch| ch.is_control() || ch.is_whitespace())
        && Url::parse(href).is_ok_and(|url| {
            matches!(url.scheme(), "https" | "http")
                && url.host().is_some()
                && url.username().is_empty()
                && url.password().is_none()
        })
}

fn is_block(kind: &str) -> bool {
    matches!(
        kind,
        "paragraph"
            | "heading"
            | "blockquote"
            | "bulletList"
            | "orderedList"
            | "codeBlock"
            | "image"
            | "horizontalRule"
    )
}

#[derive(Default)]
struct Size {
    nodes: usize,
    characters: usize,
    images: usize,
}

// 校验树结构并只保留编辑器支持的属性。阅读页按节点渲染，无需执行作者提交的 HTML。
fn validate_node(node: &mut Node, depth: usize, size: &mut Size) -> ApiResult<()> {
    let invalid = || ApiError::bad("正文包含无法识别的格式。");
    size.nodes += 1;
    if depth > document::MAX_DEPTH
        || size.nodes > document::MAX_NODES
        || node.marks.len() > document::MAX_MARKS
    {
        return Err(ApiError::bad("正文层级或格式过多，请分成两篇文章。"));
    }
    let children_valid = match node.kind.as_str() {
        "doc" | "blockquote" => {
            !node.content.is_empty() && node.content.iter().all(|n| is_block(&n.kind))
        }
        "listItem" => {
            node.content.first().is_some_and(|n| n.kind == "paragraph")
                && node.content.iter().all(|n| is_block(&n.kind))
        }
        "orderedList" | "bulletList" => {
            !node.content.is_empty() && node.content.iter().all(|n| n.kind == "listItem")
        }
        "paragraph" | "heading" => node
            .content
            .iter()
            .all(|n| matches!(n.kind.as_str(), "text" | "hardBreak")),
        "codeBlock" => node
            .content
            .iter()
            .all(|n| n.kind == "text" && n.marks.is_empty()),
        "text" | "image" | "hardBreak" | "horizontalRule" => node.content.is_empty(),
        _ => false,
    };
    if !children_valid
        || (node.kind != "text" && node.text.is_some())
        || (!matches!(node.kind.as_str(), "text" | "hardBreak") && !node.marks.is_empty())
    {
        return Err(invalid());
    }
    for mark in &mut node.marks {
        match mark.kind.as_str() {
            "link" => {
                if !mark
                    .attrs
                    .get("href")
                    .and_then(Value::as_str)
                    .is_some_and(valid_link)
                {
                    return Err(ApiError::bad("链接需要使用完整的 http 或 https 地址。"));
                }
                mark.attrs.retain(|key, _| key == "href");
            }
            "bold" | "italic" | "underline" | "strike" | "code" => mark.attrs.clear(),
            _ => return Err(invalid()),
        }
    }
    match node.kind.as_str() {
        "text" => {
            let text = node
                .text
                .as_deref()
                .filter(|s| !s.is_empty())
                .ok_or_else(invalid)?;
            size.characters += text.trim().chars().count();
            node.attrs.clear();
        }
        "image" => {
            if !node
                .attrs
                .get("src")
                .and_then(Value::as_str)
                .is_some_and(local_image)
            {
                return Err(ApiError::bad("请选择本站图库中的图片，或上传一张图片。"));
            }
            node.attrs.retain(|key, value| {
                key == "src"
                    || (key == "alt"
                        && value
                            .as_str()
                            .is_some_and(|v| v.chars().count() <= document::MAX_ALT))
            });
            size.images += 1;
        }
        "heading" => {
            if !matches!(node.attrs.get("level").and_then(Value::as_u64), Some(2 | 3)) {
                return Err(invalid());
            }
            node.attrs.retain(|key, _| key == "level");
        }
        "orderedList" => {
            let start = node
                .attrs
                .get("start")
                .and_then(Value::as_u64)
                .unwrap_or(1)
                .clamp(1, document::MAX_LIST_START);
            node.attrs.clear();
            node.attrs.insert("start".into(), json!(start));
        }
        _ => node.attrs.clear(),
    }
    for child in &mut node.content {
        validate_node(child, depth + 1, size)?;
    }
    Ok(())
}

impl Article {
    pub fn blank(category: String) -> Self {
        Self {
            title: String::new(),
            excerpt: String::new(),
            category,
            cover: JOURNAL.defaults.cover.clone(),
            body: serde_json::from_value(json!({"type":"doc","content":[{"type":"paragraph"}]}))
                .unwrap(),
            ai_percentage: None,
        }
    }

    pub fn summary(&self, minutes: i64) -> Value {
        json!({"title":self.title, "excerpt":self.excerpt, "category":self.category, "cover":self.cover, "minutes":minutes})
    }

    pub fn validate(&mut self, publish: bool) -> ApiResult<i64> {
        if self.ai_percentage.is_some_and(|value| value > 100) {
            return Err(ApiError::bad("AI 占比必须是 0 到 100 之间的整数。"));
        }
        validate_document(
            &mut self.title,
            &mut self.excerpt,
            &self.cover,
            &mut self.body,
            publish,
        )
    }
}

// 单页和文章使用相同的富文本与媒体约束，避免两个发布入口接受不同的内容。
pub fn validate_document(
    title: &mut String,
    excerpt: &mut String,
    cover: &str,
    body: &mut Node,
    publish: bool,
) -> ApiResult<i64> {
    *title = title.trim().to_owned();
    *excerpt = excerpt.trim().to_owned();
    if title.chars().count() > JOURNAL.limits.title_chars
        || excerpt.chars().count() > JOURNAL.limits.excerpt_chars
    {
        return Err(ApiError::bad(&format!(
            "标题最多 {} 字，摘要最多 {} 字。",
            JOURNAL.limits.title_chars, JOURNAL.limits.excerpt_chars
        )));
    }
    if !local_image(cover) || body.kind != "doc" {
        return Err(ApiError::bad("请选择有效的封面和正文。"));
    }
    let mut size = Size::default();
    validate_node(body, 0, &mut size)?;
    if publish && (title.is_empty() || (size.characters == 0 && size.images == 0)) {
        return Err(ApiError::bad("发布前请填写标题和正文。"));
    }
    i64::try_from(
        size.characters
            .div_ceil(JOURNAL.limits.characters_per_minute)
            .max(1),
    )
    .map_err(|_| ApiError::bad("正文过长。"))
}
