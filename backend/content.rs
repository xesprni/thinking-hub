use crate::{
    ApiError, ApiResult,
    config::{JOURNAL, document},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use url::Url;
use uuid::Uuid;

pub(crate) mod html;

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

pub(crate) fn valid_link(href: &str) -> bool {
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
            | "table"
            | "chart"
            | "horizontalRule"
    )
}

#[derive(Default)]
struct Size {
    nodes: usize,
    characters: usize,
    images: usize,
}

fn cell_span(cell: &Node, key: &str) -> Option<usize> {
    match cell.attrs.get(key) {
        None => Some(1),
        Some(value) => usize::try_from(value.as_u64()?)
            .ok()
            .filter(|n| (1..=document::MAX_NODES).contains(n)),
    }
}

// 每列记录当前单元格结束的行号，保证跨行、跨列的格子无重叠或空洞。
fn valid_table(rows: &[Node]) -> bool {
    let Some(first) = rows.first() else {
        return false;
    };
    let Some(width) = first
        .content
        .iter()
        .try_fold(0usize, |n, cell| n.checked_add(cell_span(cell, "colspan")?))
    else {
        return false;
    };
    if width == 0 || width > document::MAX_NODES / rows.len() {
        return false;
    }
    let mut occupied_until = vec![0; width];
    for (index, row) in rows.iter().enumerate() {
        if row.kind != "tableRow" {
            return false;
        }
        let mut column = 0;
        for cell in &row.content {
            while column < width && occupied_until[column] > index {
                column += 1;
            }
            let (Some(cols), Some(lines)) =
                (cell_span(cell, "colspan"), cell_span(cell, "rowspan"))
            else {
                return false;
            };
            if column + cols > width || index + lines > rows.len() {
                return false;
            }
            let slots = &mut occupied_until[column..column + cols];
            if slots.iter().any(|&end| end > index) {
                return false;
            }
            slots.fill(index + lines);
            column += cols;
        }
        if occupied_until.iter().any(|&end| end <= index) {
            return false;
        }
    }
    true
}

fn validate_chart(attrs: &mut Map<String, Value>) -> ApiResult<usize> {
    let invalid = || ApiError::bad("图表需要有效的类型、标签和数值。");
    let pie = match attrs.get("kind").and_then(Value::as_str) {
        Some("bar" | "line") => false,
        Some("pie") => true,
        _ => return Err(invalid()),
    };
    let title = attrs
        .get("title")
        .and_then(Value::as_str)
        .ok_or_else(invalid)?;
    let mut characters = title.chars().count();
    if characters > JOURNAL.limits.title_chars || title.chars().any(char::is_control) {
        return Err(invalid());
    }
    let points = attrs
        .get_mut("points")
        .and_then(Value::as_array_mut)
        .ok_or_else(invalid)?;
    if points.is_empty() || points.len() > JOURNAL.limits.chart_points {
        return Err(invalid());
    }
    let mut has_positive = false;
    for point in points {
        let point = point.as_object_mut().ok_or_else(invalid)?;
        let label = point
            .get("label")
            .and_then(Value::as_str)
            .ok_or_else(invalid)?;
        let length = label.chars().count();
        let value = point
            .get("value")
            .and_then(Value::as_f64)
            .ok_or_else(invalid)?;
        if label.trim().is_empty()
            || length > JOURNAL.limits.chart_label_chars
            || label.chars().any(char::is_control)
            || !value.is_finite()
            || (pie && value < 0.0)
        {
            return Err(invalid());
        }
        characters += length;
        has_positive |= value > 0.0;
        point.retain(|key, _| matches!(key.as_str(), "label" | "value"));
    }
    if pie && !has_positive {
        return Err(ApiError::bad("饼图至少需要一个大于零的数值。"));
    }
    attrs.retain(|key, _| matches!(key.as_str(), "kind" | "title" | "points"));
    Ok(characters)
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
        "doc" | "blockquote" | "tableCell" | "tableHeader" => {
            !node.content.is_empty() && node.content.iter().all(|n| is_block(&n.kind))
        }
        "listItem" => {
            node.content.first().is_some_and(|n| n.kind == "paragraph")
                && node.content.iter().all(|n| is_block(&n.kind))
        }
        "orderedList" | "bulletList" => {
            !node.content.is_empty() && node.content.iter().all(|n| n.kind == "listItem")
        }
        "table" => valid_table(&node.content),
        "tableRow" => node
            .content
            .iter()
            .all(|n| matches!(n.kind.as_str(), "tableCell" | "tableHeader")),
        "paragraph" | "heading" => node
            .content
            .iter()
            .all(|n| matches!(n.kind.as_str(), "text" | "hardBreak")),
        "codeBlock" => node
            .content
            .iter()
            .all(|n| n.kind == "text" && n.marks.is_empty()),
        "text" | "image" | "chart" | "hardBreak" | "horizontalRule" => node.content.is_empty(),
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
        "chart" => size.characters += validate_chart(&mut node.attrs)?,
        "tableCell" | "tableHeader" => {
            let colspan = cell_span(node, "colspan").ok_or_else(invalid)?;
            node.attrs.retain(|key, value| match key.as_str() {
                "colspan" | "rowspan" => true,
                "align" => matches!(value.as_str(), Some("left" | "center" | "right")),
                "colwidth" => value.as_array().is_some_and(|widths| {
                    widths.len() == colspan
                        && widths.iter().all(|w| w.as_u64().is_some_and(|n| n <= 8192))
                }),
                _ => false,
            });
        }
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
