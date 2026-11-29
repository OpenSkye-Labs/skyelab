//! Inline content: runs of marked text and images, with white space folded as `white-space: normal` draws it.

use super::blocks::{Cx, to_mdast};
use super::segments::{code_segments, text_segments};
use super::{Highlight, Image, Inline, Link, Mark, Paragraph};
use markdown::ParseOptions;
use markdown::mdast::Node;
use markdown::unist::Point;

/// The paragraph of `children`.
pub(super) fn paragraph(children: &[Node], cx: &mut Cx) -> Paragraph {
    let mut para = Paragraph::default();
    children_into(&mut para, children, cx);
    para
}

/// The paragraph of `children`, after `first`.
pub(super) fn paragraph_after(first: Inline, children: &[Node], cx: &mut Cx) -> Paragraph {
    let mut para = Paragraph {
        inlines: vec![first],
        span: None,
    };
    children_into(&mut para, children, cx);
    para
}

fn children_into(para: &mut Paragraph, children: &[Node], cx: &mut Cx) -> String {
    for group in groups(children) {
        match group {
            Group::Node(node) => {
                node_into(para, node, cx);
            }
            Group::Marked(mark, nodes) => {
                marked_into(para, nodes, mark, cx);
            }
        }
    }
    normalize(para)
}

enum Group<'a> {
    Node(&'a Node),
    Marked(Mark, &'a [Node]),
}

/// Raw inline tags arrive as their own nodes (`<b>`, `x`, `</b>`): a formatting tag paired with its closing tag
/// marks what lies between, as `**x**` would.
fn groups(children: &[Node]) -> Vec<Group<'_>> {
    let mut out = Vec::with_capacity(children.len());
    let mut i = 0;
    while i < children.len() {
        if let Some((false, name, attrs)) = html_tag(&children[i])
            && let Some(mark) = html_mark(&name, attrs)
            && let Some(close) = closing_tag(children, i, &name)
        {
            out.push(Group::Marked(mark, &children[i + 1..close]));
            i = close + 1;
            continue;
        }
        out.push(Group::Node(&children[i]));
        i += 1;
    }
    out
}

/// An inline HTML node's (closing, lowercase name, attributes), when it is one plain tag.
fn html_tag(node: &Node) -> Option<(bool, String, &str)> {
    let Node::Html(html) = node else { return None };
    let inner = html.value.trim().strip_prefix('<')?.strip_suffix('>')?;
    if inner.ends_with('/') {
        return None;
    }
    let (closing, rest) = match inner.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, inner),
    };
    let len = rest.chars().take_while(char::is_ascii_alphanumeric).count();
    let name = rest[..len].to_ascii_lowercase();
    (!name.is_empty()).then(|| (closing, name, rest[len..].trim()))
}

fn html_attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = attrs;
    while !rest.is_empty() {
        rest = rest.trim_start();
        let key_len = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '=' | '/' | '>'))
            .unwrap_or(rest.len());
        if key_len == 0 {
            break;
        }
        let key = &rest[..key_len];
        rest = rest[key_len..].trim_start();
        let value = if let Some(after) = rest.strip_prefix('=') {
            rest = after.trim_start();
            if let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') {
                rest = &rest[1..];
                let end = rest.find(quote)?;
                let value = &rest[..end];
                rest = &rest[end + 1..];
                value
            } else {
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                let value = &rest[..end];
                rest = &rest[end..];
                value
            }
        } else {
            ""
        };
        if key.eq_ignore_ascii_case(name) {
            return Some(value);
        }
    }
    None
}

fn html_mark(name: &str, attrs: &str) -> Option<Mark> {
    let mut mark = Mark::default();
    match name {
        "strong" | "b" => mark.bold = true,
        "em" | "i" => mark.italic = true,
        "u" => mark.underline = true,
        "s" | "del" | "strike" => mark.strikethrough = true,
        "mark" => {
            mark.highlight = Some(Highlight {
                color: html_attr(attrs, "color").map(str::to_owned),
                style: html_attr(attrs, "style").map(str::to_owned),
            })
        }
        _ => return None,
    }
    Some(mark)
}

fn closing_tag(children: &[Node], open: usize, name: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, child) in children.iter().enumerate().skip(open + 1) {
        match html_tag(child) {
            Some((false, tag, _)) if tag == name => depth += 1,
            Some((true, tag, _)) if tag == name => {
                if depth == 0 {
                    return Some(i);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

/// Whether raw inline HTML is a line break.
fn is_br(raw: &str) -> bool {
    let Some(inner) = raw
        .trim()
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
    else {
        return false;
    };
    inner
        .trim_end_matches('/')
        .trim()
        .eq_ignore_ascii_case("br")
}

/// Text with its source segments, when its node has a span.
fn mapped(text: String, node: &Node, cx: &Cx) -> Inline {
    let segments = text_segments(
        cx.src,
        &text,
        cx.span(node.position()),
        cx.offset,
        matches!(node, Node::Text(_)),
    );
    Inline {
        text,
        segments,
        ..Default::default()
    }
}

fn mark_of(f: impl FnOnce(&mut Mark)) -> Mark {
    let mut mark = Mark::default();
    f(&mut mark);
    mark
}

/// Converts one inline node into `para`; returns its text.
fn node_into(para: &mut Paragraph, node: &Node, cx: &mut Cx) -> String {
    let span = cx.span(node.position());
    if span.is_some() {
        para.span.clone_from(&span);
    }
    match node {
        Node::Paragraph(p) => children_into(para, &p.children, cx),
        Node::Text(t) => {
            let text = collapse(&t.value.replace("\r\n", " ").replace(['\n', '\r'], " "));
            para.inlines.push(mapped(text.clone(), node, cx));
            text
        }
        Node::Emphasis(e) => marked_into(para, &e.children, mark_of(|m| m.italic = true), cx),
        Node::Strong(s) => marked_into(para, &s.children, mark_of(|m| m.bold = true), cx),
        Node::Delete(d) => marked_into(para, &d.children, mark_of(|m| m.strikethrough = true), cx),
        Node::InlineCode(c) => {
            let text = c.value.clone();
            para.inlines.push(Inline {
                segments: code_segments(cx.src, &text, span, cx.offset),
                marks: vec![(0..text.len(), mark_of(|m| m.code = true))],
                text: text.clone(),
                ..Default::default()
            });
            text
        }
        Node::Link(l) => {
            let link = Link {
                url: l.url.clone(),
                title: l.title.clone(),
                identifier: None,
            };
            marked_into(para, &l.children, mark_of(|m| m.link = Some(link)), cx)
        }
        Node::LinkReference(l) => {
            let link = Link {
                url: String::new(),
                title: l.label.clone(),
                identifier: Some(l.identifier.clone()),
            };
            marked_into(para, &l.children, mark_of(|m| m.link = Some(link)), cx)
        }
        Node::Image(i) => {
            push_image(para, i.url.clone(), i.title.clone(), i.alt.clone(), span);
            String::new()
        }
        Node::ImageReference(i) => {
            if let Some(def) = cx.definitions.get(&i.identifier) {
                let (url, title) = (def.url.clone(), def.title.clone());
                push_image(para, url, title, i.alt.clone(), span);
            }
            String::new()
        }
        Node::Break(_) => {
            para.inlines.push(mapped("\n".into(), node, cx));
            "\n".into()
        }
        Node::InlineMath(m) => {
            // Unclaimed math shows as written, dollars and all.
            let text = cx
                .node_source(node)
                .map_or_else(|| m.value.clone(), str::to_owned);
            para.inlines.push(mapped(text.clone(), node, cx));
            text
        }
        Node::Html(h) if is_br(&h.value) => {
            para.inlines.push(Inline {
                text: "\n".into(),
                ..Default::default()
            });
            "\n".into()
        }
        Node::Html(h) => {
            para.inlines.push(Inline {
                html: Some(h.value.clone()),
                ..Default::default()
            });
            String::new()
        }
        Node::FootnoteReference(f) => {
            let text = format!("[{}]", f.identifier);
            let mut inline = mapped(text.clone(), node, cx);
            inline.marks = vec![(0..text.len(), mark_of(|m| m.italic = true))];
            para.inlines.push(inline);
            text
        }
        _ => String::new(),
    }
}

fn push_image(
    para: &mut Paragraph,
    url: String,
    title: Option<String>,
    alt: String,
    span: Option<std::ops::Range<usize>>,
) {
    para.inlines.push(Inline {
        image: Some(Image {
            url,
            title,
            alt: Some(alt),
            link: None,
            span,
        }),
        ..Default::default()
    });
}

/// Converts `children` with `mark` over each text run they make, keeping their own marks inside it (`**_x_**` is
/// bold and italic). An image splits the run. Returns the children's text.
fn marked_into(para: &mut Paragraph, children: &[Node], mark: Mark, cx: &mut Cx) -> String {
    let mut text = String::new();
    let mut run = Inline::default();
    for group in groups(children) {
        let mut inner = Paragraph::default();
        text.push_str(&match group {
            Group::Node(child) => node_into(&mut inner, child, cx),
            Group::Marked(child_mark, nodes) => marked_into(&mut inner, nodes, child_mark, cx),
        });
        for node in inner.inlines {
            let at = run.text.len();
            run.text.push_str(&node.text);
            run.segments.extend(node.segments.into_iter().map(|mut s| {
                s.rendered = s.rendered.start + at..s.rendered.end + at;
                s
            }));
            run.marks.extend(
                node.marks
                    .into_iter()
                    .map(|(r, m)| (r.start + at..r.end + at, m)),
            );
            if let Some(mut image) = node.image {
                if let Some(link) = &mark.link {
                    image.link = Some(link.clone());
                }
                push_merged(para, std::mem::take(&mut run), &mark);
                para.inlines.push(Inline {
                    image: Some(image),
                    ..Default::default()
                });
            } else if node.html.is_some() {
                push_merged(para, std::mem::take(&mut run), &mark);
                para.inlines.push(Inline {
                    html: node.html,
                    ..Default::default()
                });
            }
        }
    }
    push_merged(para, run, &mark);
    text
}

/// Pushes `run` with `mark` over all of it, merged into its last mark when that one already covers it.
fn push_merged(para: &mut Paragraph, mut run: Inline, mark: &Mark) {
    if run.text.is_empty() {
        return;
    }
    let len = run.text.len();
    match run.marks.last_mut() {
        Some((range, last)) if range.start == 0 && range.end == len => last.merge(mark),
        _ => run.marks.push((0..len, mark.clone())),
    }
    para.inlines.push(run);
}

/// Drops a run's leading white space after white space or a line break, so a folded run stays one space and
/// nothing follows a break. Returns the paragraph's text.
fn normalize(para: &mut Paragraph) -> String {
    let mut line_start = true;
    let mut after_space = false;
    let mut text = String::new();
    for node in &mut para.inlines {
        if node.image.is_some() {
            line_start = false;
            after_space = false;
            continue;
        }
        if node.text == "\n" && node.marks.is_empty() {
            line_start = true;
            after_space = false;
            text.push('\n');
            continue;
        }
        let leading = node.text.len() - node.text.trim_start_matches([' ', '\t']).len();
        // Inline code keeps its white space: the fold stops where a code mark begins.
        let code_start = node
            .marks
            .iter()
            .filter(|(r, m)| m.code && r.end > 0)
            .map(|(r, _)| r.start)
            .min();
        let leading = leading.min(code_start.unwrap_or(leading));
        if leading > 0 && (line_start || after_space) {
            trim_leading(node, leading);
        }
        if node.text.is_empty() {
            continue;
        }
        line_start = false;
        after_space = node.text.ends_with([' ', '\t']);
        text.push_str(&node.text);
    }
    para.inlines
        .retain(|n| n.image.is_some() || n.html.is_some() || !n.text.is_empty());
    text
}

/// Removes `count` leading bytes of white space, moving the marks and segments with the text.
fn trim_leading(node: &mut Inline, count: usize) {
    node.text.drain(..count);
    let len = node.text.len();
    for (range, _) in &mut node.marks {
        let start = range.start.saturating_sub(count).min(len);
        let end = range.end.saturating_sub(count).min(len);
        *range = start..end.max(start);
    }
    node.marks.retain(|(r, _)| r.start < r.end);
    for s in &mut node.segments {
        if s.rendered.end <= count {
            s.rendered = 0..0;
        } else if s.rendered.start >= count {
            s.rendered = s.rendered.start - count..s.rendered.end - count;
        } else if s.linear {
            s.source.start += count;
            s.rendered = 0..s.rendered.end - count;
        } else {
            // No exact mapping for what survives of a whole-mapped piece.
            s.rendered = 0..0;
        }
    }
    node.segments
        .retain(|s| s.rendered.start < s.rendered.end && s.source.start < s.source.end);
}

/// Folds each run of spaces and tabs to one space.
fn collapse(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for ch in text.chars() {
        if matches!(ch, ' ' | '\t') {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(ch);
            in_space = false;
        }
    }
    out
}

/// Math is on, so prose with two dollar signs ("$5 and $10") parses as inline math. Nothing claims math, so its
/// source is parsed again without math and spliced in when it holds markup; plain prose stays one literal node.
pub(super) fn flatten_unclaimed_math(node: &mut Node, src: &str, prose: &ParseOptions) {
    let Some(children) = node.children_mut() else {
        return;
    };
    let mut i = 0;
    while i < children.len() {
        if matches!(children[i], Node::InlineMath(_))
            && let Some(nodes) = reparse_as_prose(&children[i], src, prose)
        {
            let n = nodes.len();
            children.splice(i..=i, nodes);
            i += n;
            continue;
        }
        flatten_unclaimed_math(&mut children[i], src, prose);
        i += 1;
    }
}

fn reparse_as_prose(node: &Node, src: &str, prose: &ParseOptions) -> Option<Vec<Node>> {
    let position = node.position()?.clone();
    let literal = src.get(position.start.offset..position.end.offset)?;
    let may_hold_markup = literal.bytes().any(|b| {
        matches!(
            b,
            b'<' | b'*' | b'_' | b'[' | b'`' | b'~' | b'\\' | b'!' | b'&'
        )
    }) || literal.contains("://")
        || literal.contains("www.");
    if !may_hold_markup {
        return None;
    }
    let Some(Node::Root(mut root)) = to_mdast(literal, prose) else {
        return None;
    };
    let [Node::Paragraph(para)] = root.children.as_mut_slice() else {
        return None;
    };
    if para.children.iter().all(|c| matches!(c, Node::Text(_))) {
        return None;
    }
    let mut nodes = std::mem::take(&mut para.children);
    for n in &mut nodes {
        shift(n, &position.start);
    }
    Some(nodes)
}

fn shift(node: &mut Node, origin: &Point) {
    if let Some(p) = node.position_mut() {
        for point in [&mut p.start, &mut p.end] {
            let first_line = point.line == 1;
            point.offset += origin.offset;
            point.line += origin.line - 1;
            if first_line {
                point.column += origin.column - 1;
            }
        }
    }
    for child in node.children_mut().into_iter().flatten() {
        shift(child, origin);
    }
}
