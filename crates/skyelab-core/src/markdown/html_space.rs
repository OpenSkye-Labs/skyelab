//! HTML written back with its white space folded, comments and the doctype left out, and end tags HTML lets go
//! omitted: the clean-up the old kit runs before converting HTML. The converter parses this output again, so text an
//! omitted end tag lets into an element, or an entity written back, lands where it lands on screen today.

use markup5ever_rcdom::{Handle, Node, NodeData};

/// Where a node sits: its parent, the parent's own place, and its siblings either side.
struct Place<'a> {
    parent: &'a Node,
    up: Option<&'a Place<'a>>,
    left: &'a [Handle],
    right: &'a [Handle],
}

impl Place<'_> {
    /// White space at the start of a text goes when the nearest element before it is a block, or, with none, when
    /// its parent is a block (or that parent's own start trims).
    fn trim_left(&self) -> bool {
        let up = || self.up.is_none_or(Place::trim_left);
        if self.left.is_empty() {
            is_block(self.parent) || up()
        } else {
            self.left
                .iter()
                .rev()
                .find_map(|n| element_is_block(n))
                .unwrap_or_else(up)
        }
    }

    fn trim_right(&self) -> bool {
        self.right
            .iter()
            .find_map(|n| element_is_block(n))
            .unwrap_or(true)
    }

    fn keeps_white_space(&self) -> bool {
        matches!(&self.parent.data, NodeData::Element { name, .. } if matches!(&*name.local, "pre" | "textarea"))
            || self.up.is_some_and(Place::keeps_white_space)
    }
}

/// `node` (a parsed document) written back as the old kit's clean-up writes it.
pub(super) fn write(node: &Node) -> String {
    let mut w = Writer::default();
    w.node(None, node);
    w.out
}

#[derive(Default)]
struct Writer {
    out: String,
    /// The text written last ended in white space that the next text's must fold into.
    preceding: bool,
}

impl Writer {
    fn node(&mut self, at: Option<&Place>, node: &Node) {
        match &node.data {
            NodeData::Text { contents } => self.text(at, &contents.borrow()),
            NodeData::Document => self.children(at, node),
            NodeData::Element { name, attrs, .. } => {
                let tag = &*name.local;
                let attrs = attrs.borrow();
                if is_void(tag) {
                    return self.start_tag(tag, &attrs);
                }
                let (omit_start, omit_end) = at.map_or((false, false), |at| {
                    omit_tags(at, node, tag, attrs.is_empty())
                });
                if !omit_start {
                    self.start_tag(tag, &attrs);
                }
                self.children(at, node);
                if !omit_end {
                    self.out.push_str("</");
                    self.out.push_str(&tag.to_ascii_lowercase());
                    self.out.push('>');
                }
            }
            _ => {}
        }
    }

    fn children(&mut self, at: Option<&Place>, node: &Node) {
        let children = node.children.borrow();
        for (i, child) in children.iter().enumerate() {
            if self.preceding && is_block(child) {
                self.preceding = false;
            }
            let place = Place {
                parent: node,
                up: at,
                left: &children[..i],
                right: &children[i + 1..],
            };
            self.node(Some(&place), child);
        }
    }

    fn text(&mut self, at: Option<&Place>, text: &str) {
        let parent = at.and_then(|at| match &at.parent.data {
            NodeData::Element { name, .. } => Some(&*name.local),
            _ => None,
        });
        if let Some(at) = at.filter(|at| at.keeps_white_space()) {
            // The parser drops a line feed right after `<pre>`, so a text that starts with one needs another to keep it.
            let first = matches!(parent, Some("pre" | "textarea"))
                && at
                    .left
                    .iter()
                    .all(|n| matches!(n.data, NodeData::Comment { .. }));
            if first && text.starts_with('\n') {
                self.out.push('\n');
            }
            return escape(&mut self.out, text, false);
        }
        if matches!(parent, Some("script" | "style")) {
            self.out
                .push_str(text.trim_matches(|c: char| c.is_ascii_whitespace()));
            return;
        }
        let (trim_left, trim_right) = at.map_or((true, true), |at| {
            (self.preceding || at.trim_left(), at.trim_right())
        });
        let ws = |c: char| c.is_ascii_whitespace();
        let text = match (trim_left, trim_right) {
            (true, true) => text.trim_matches(ws),
            (true, false) => text.trim_start_matches(ws),
            (false, true) => text.trim_end_matches(ws),
            (false, false) => text,
        };
        if text.is_empty() {
            return;
        }
        let text = text.replace(['\n', '\r'], " ");
        let preceding = self.preceding;
        self.collapsed(&text, preceding, false);
        self.preceding = !trim_right && text.ends_with(ws);
    }

    /// Writes `text` escaped, each run of white space kept to its first character (and dropped at the start when
    /// `preceding`).
    fn collapsed(&mut self, text: &str, mut preceding: bool, apos: bool) {
        let mut kept = String::with_capacity(text.len());
        for c in text.chars() {
            let ws = c.is_ascii_whitespace();
            if !(ws && preceding) {
                kept.push(c);
            }
            preceding = ws;
        }
        escape(&mut self.out, &kept, apos);
    }

    fn start_tag(&mut self, tag: &str, attrs: &[html5ever::Attribute]) {
        self.out.push('<');
        self.out.push_str(&tag.to_ascii_lowercase());
        for attr in attrs {
            self.out.push(' ');
            if let Some(prefix) = &attr.name.prefix {
                self.out.push_str(&prefix.to_ascii_lowercase());
                self.out.push(':');
            }
            self.out.push_str(&attr.name.local.to_ascii_lowercase());
            let value = attr.value.trim_matches(|c: char| c.is_ascii_whitespace());
            if value.is_empty() {
                continue;
            }
            self.out.push('=');
            let (mut unquoted, mut double, mut single) = (true, false, false);
            for c in value.chars() {
                double |= c == '"';
                single |= c == '\'';
                unquoted = unquoted && !double && !single && c != '=' && !c.is_ascii_whitespace();
            }
            if unquoted {
                self.out.push_str(value);
            } else {
                let quote = if double { '\'' } else { '"' };
                self.out.push(quote);
                self.collapsed(value, false, double);
                self.out.push(quote);
            }
        }
        self.out.push('>');
    }
}

fn escape(out: &mut String, text: &str, apos: bool) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&#38;"),
            '\'' if apos => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
}

/// Whether the start and end tags of `node` may be left out.
fn omit_tags(at: &Place, node: &Node, tag: &str, no_attrs: bool) -> (bool, bool) {
    // A text's verdict on an omission: `None` (skip it) when it is all white space, else whether it doesn't start
    // with white space.
    let text_says = |n: &Handle| match &n.data {
        NodeData::Text { contents } => {
            let t = contents.borrow();
            (!t.chars().all(|c| c.is_ascii_whitespace()))
                .then(|| !t.starts_with(|c: char| c.is_ascii_whitespace()))
        }
        _ => None,
    };
    let children = node.children.borrow();
    match tag {
        "html" => (no_attrs, true),
        "head" => {
            let omit_end = at
                .right
                .iter()
                .find_map(|n| match n.data {
                    NodeData::Text { .. } => text_says(n),
                    NodeData::Comment { .. } => None,
                    _ => Some(true),
                })
                .unwrap_or(true);
            let omit_start = no_attrs
                && omit_end
                && children
                    .iter()
                    .find_map(|n| match n.data {
                        NodeData::Text { .. } => text_says(n),
                        NodeData::Element { .. } => Some(true),
                        NodeData::Comment { .. } => None,
                        _ => Some(false),
                    })
                    .unwrap_or(true);
            (omit_start, omit_end)
        }
        "body" => {
            let omit_start = no_attrs
                && children
                    .iter()
                    .find_map(|n| match &n.data {
                        NodeData::Text { .. } => text_says(n),
                        NodeData::Element { name, .. } => {
                            Some(!matches!(&*name.local, "script" | "style"))
                        }
                        NodeData::Comment { .. } => None,
                        _ => Some(true),
                    })
                    .unwrap_or(true);
            (omit_start, true)
        }
        "p" => {
            let next = at
                .right
                .iter()
                .find(|n| matches!(n.data, NodeData::Element { .. }));
            let omit_end = next.is_none_or(|n| match &n.data {
                NodeData::Element { name, .. } => matches!(
                    name.local.to_ascii_lowercase().as_str(),
                    "address"
                        | "article"
                        | "aside"
                        | "blockquote"
                        | "div"
                        | "dl"
                        | "fieldset"
                        | "footer"
                        | "form"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                        | "header"
                        | "hr"
                        | "menu"
                        | "nav"
                        | "ol"
                        | "p"
                        | "pre"
                        | "section"
                        | "table"
                        | "ul"
                ),
                _ => false,
            });
            (false, omit_end)
        }
        _ => (
            false,
            matches!(
                tag,
                "basefont"
                    | "colgroup"
                    | "dd"
                    | "dt"
                    | "frame"
                    | "isindex"
                    | "li"
                    | "option"
                    | "p"
                    | "tbody"
                    | "td"
                    | "tfoot"
                    | "th"
                    | "thead"
                    | "tr"
            ),
        ),
    }
}

fn element_is_block(node: &Node) -> Option<bool> {
    match &node.data {
        NodeData::Element { name, .. } => Some(is_block_name(&name.local)),
        _ => None,
    }
}

fn is_block(node: &Node) -> bool {
    match &node.data {
        NodeData::Element { name, .. } => is_block_name(&name.local),
        NodeData::Document => true,
        _ => false,
    }
}

fn is_block_name(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "body"
            | "br"
            | "details"
            | "dialog"
            | "dd"
            | "div"
            | "dl"
            | "dt"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "head"
            | "header"
            | "hgroup"
            | "hr"
            | "html"
            | "li"
            | "link"
            | "main"
            | "meta"
            | "nav"
            | "ol"
            | "option"
            | "p"
            | "pre"
            | "script"
            | "section"
            | "source"
            | "table"
            | "td"
            | "th"
            | "title"
            | "tr"
            | "ul"
    )
}

/// Elements written as a start tag alone.
fn is_void(name: &str) -> bool {
    matches!(
        name,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
            | "command"
            | "keygen"
            | "menuitem"
    )
}
