//! The entry of a shared format.

use indexmap::IndexMap;

use super::PageError;
use super::aside::quiet;
use super::examples::{caption, title};
use super::html::{block, classed, count, escape, hex, human, link, tag, with};
use super::marks::mark;
use super::panels::not_known;
use super::parts::{Cell, Kind, dumped, strip};
use super::routines::{port_pills, ports};
use super::show::{Entries, Names, evidence_of, field_name, show, text_of, topic, words};
use crate::ast::{Field, FieldType, Format, Layout, List, Page, PortPath, Senders};
use crate::decode::{FormatPiece, examples, read_format};
use crate::definitions::{Document, FiledRoutine};
use crate::known::{REGION, is_record};
use crate::layout::{Block, BlockPart, Place};
use crate::value::Value;
use crate::words::{Access, AttributeWord, FormatKind};

/// The words of a region with one rectangle, and with none.
const ONE_RECTANGLE: usize = 9;

const fn kind_word(kind: FormatKind) -> &'static str {
    match kind {
        FormatKind::Message => "message",
        FormatKind::Record => "record",
        FormatKind::Encoding => "data",
        FormatKind::Shmem => "memory",
    }
}

const fn direction(senders: Senders) -> &'static str {
    match senders {
        Senders::Server => "server → client",
        Senders::Client => "client → server",
        Senders::Both => "both directions",
    }
}

/// How the fields of a layout are found.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Finding {
    Offset,
    Key,
    Bits,
}

fn finding(layout: &Block<'_>) -> Finding {
    match layout.first().map(|part| part.place) {
        Some(Place::Key(_)) => Finding::Key,
        Some(Place::Bits { .. }) => Finding::Bits,
        _ => Finding::Offset,
    }
}

/// How many bytes a layout has, or `None` if that varies.
fn size_of(layout: &Block<'_>) -> Option<u64> {
    let last = layout.last()?;
    match last.place {
        Place::Offset(Some(at)) => Some(at + last.size?),
        _ => None,
    }
}

impl<'a> Entries<'a> {
    pub(super) fn format(&self, format: &'a Format) -> Result<String, PageError> {
        let name = &format.name.value;
        let page = format.page();
        let size = page.and_then(|page| page.size.as_ref());
        let layouts = format.layouts();
        let layouts = layouts.map(|layout| Ok((layout, self.layouts.block(layout, size)?)));
        let layouts: Vec<_> = layouts.collect::<Result<_, PageError>>()?;
        let fields = format.layouts().flat_map(|layout| layout.fields.values());
        let names = fields.filter_map(|field| self.layouts.block_field(field).name());
        let names: Vec<_> = names.map(str::to_owned).collect();

        let says = if format.kind == FormatKind::Shmem {
            format!("{:#x} bytes", size.map_or(0, |size| size.value))
        } else {
            let same = layouts.iter().map(|(_, layout)| layout);
            let same = same.filter(|layout| finding(layout) == Finding::Offset);
            let mut same: Vec<_> = same.map(size_of).collect();
            same.sort_unstable();
            same.dedup();
            match same[..] {
                [Some(size)] => format!("{size} bytes"),
                _ => "length varies".to_owned(),
            }
        };
        let chips = classed("span", "pill plain", kind_word(format.kind))
            + &classed("span", "pill plain", direction(format.senders))
            + &classed("span", "samples", says);
        let mut parts = vec![classed("div", "chips", chips)];
        let summary = text_of(&format.front);
        if !summary.is_empty() {
            let text = match format.front.evidence() {
                Some(evidence) => self.fact(summary, evidence, &names)?,
                None => self.text(summary, &names)?,
            };
            parts.push(tag("p", text));
        }
        if let Some(page) = page {
            parts.push(self.page(page)?);
        }
        let first = layouts.first().filter(|_| is_record(name));
        let first = first.map(|(_, block)| block);
        for (index, (layout, block)) in layouts.iter().enumerate() {
            let rust = match first {
                Some(first) if index == 0 => self.record_declaration(name, first)?,
                _ => String::new(),
            };
            parts.push(self.layout((layout, block), &names, page.is_some(), &rust)?);
        }
        if page.is_some() && layouts.is_empty() {
            parts.push(tag("p", "Nothing on this page is decoded."));
        }
        parts.extend(self.format_examples(name, first)?);
        parts.extend(self.said(name, format, &names)?);
        block(&parts)
    }

    /// Which of its ports the reply of a routine has a shared page in, if it has several.
    fn port_of(&self, page: &Page) -> String {
        let PortPath { routine, field } = &page.port;
        let routine = self.layouts.definitions.routines.get(&routine.value);
        let fields = routine.and_then(|routine| routine.content.routine.reply());
        let is_port = |field: &&Field| matches!(field.ty, Some(FieldType::Port { .. }));
        let ports: Vec<_> = fields
            .into_iter()
            .flat_map(List::values)
            .filter(is_port)
            .collect();
        let is_it = |port: &&Field| {
            port.name
                .as_ref()
                .is_some_and(|name| name.value == field.value)
        };
        match ports.iter().position(is_it) {
            Some(index) if ports.len() > 1 => format!("port {}", index + 1),
            _ => String::new(),
        }
    }

    /// Where a shared page comes from, and how large it is.
    fn page(&self, page: &Page) -> Result<String, PageError> {
        let port = self.port_of(page);
        let port = if port.is_empty() {
            port
        } else {
            format!(", {port}")
        };
        let from = self.text(&format!("[{}]", page.port.routine.value), &[])? + &port;
        let known = format!("&nbsp;{}", mark(evidence_of(&page.front)?));
        let is_ours = page.front.attributes.has(AttributeWord::OurSize);
        let size = page.size.as_ref().map(|size| {
            let size = format!("{:#x}", size.value);
            if is_ours {
                size + ", our choice"
            } else {
                size + &known
            }
        });
        let mapped = page.mapped.as_ref();
        let mapped = mapped.map(|size| format!("{:#x}{known}", size.value));
        let access = page.access.map(|access| {
            let access = match access {
                Access::Read => "read",
                Access::ReadWrite => "read and write",
            };
            format!("{access}{known}")
        });
        let lines = [
            ("From", Some(from + &known)),
            ("Size we make", size),
            ("Bytes the client maps", mapped),
            ("Client access", access),
        ];
        let lines = lines.map(|(title, text)| {
            tag("dt", title) + &tag("dd", text.unwrap_or_else(|| "unknown".to_owned()))
        });
        Ok(classed("dl", "life", lines.concat()))
    }

    /// Which request hands out which shared page. The one with the most pages is first.
    pub(super) fn pages(&self) -> Result<String, PageError> {
        let definitions = self.layouts.definitions;
        let mut rows: IndexMap<&str, Vec<(String, String)>> = IndexMap::new();
        for (name, Document { content, .. }) in &definitions.formats {
            if let Some(page) = content.page() {
                let link = link(&self.view.link(&topic(name))?, escape(&words(name)));
                let routine = page.port.routine.value.as_str();
                let row = rows.entry(routine).or_default();
                row.push((self.port_of(page), link));
            }
        }
        let mut rows: Vec<_> = rows.into_iter().collect();
        rows.sort_by_key(|(_, pages)| std::cmp::Reverse(pages.len()));
        let mut inner = String::new();
        for (name, mut pages) in rows {
            let routine = definitions.routines.get(name);
            let routine = routine.map(|Document { content, .. }| content);
            let served = routine.into_iter();
            let served = served.flat_map(|FiledRoutine { routine, .. }| ports(routine));
            let what = self.text(&format!("[{name}]"), &[])? + &port_pills(served);
            pages.sort();
            let pages = pages.iter().map(|(port, link)| {
                let port = if port.is_empty() {
                    String::new()
                } else {
                    tag("small", port)
                };
                tag("li", port + link)
            });
            let pages = tag("ul", pages.collect::<String>());
            inner += &tag("li", tag("span", what) + &pages);
        }
        block(&[classed("ul", "handout", inner)])
    }

    /// One layout of a format. Its rows have an offset, or the number of an event's field, or the bits of a word. `below`
    /// is the HTML behind them.
    fn layout(
        &self,
        (layout, parts): (&'a Layout, &Block<'a>),
        names: &Names,
        in_hex: bool,
        below: &str,
    ) -> Result<String, PageError> {
        let finding = finding(parts);
        let mut rows = String::new();
        for part in parts {
            rows += &self.layout_row(part, names, in_hex)?;
        }
        let cells = parts.iter().map(|part| Cell::of_block_part(part, in_hex));
        let cells: Vec<_> = cells.collect();
        let (size, strip) = match finding {
            Finding::Key => {
                let number = u64::try_from(cells.len()).unwrap_or(u64::MAX);
                (count(number, "field") + ", by id", String::new())
            }
            Finding::Bits => {
                let bits = cells.iter().filter_map(|cell| cell.size).sum();
                (count(bits, "bit"), strip(&cells, "bit"))
            }
            Finding::Offset => {
                let size = match size_of(parts) {
                    None => "length varies".to_owned(),
                    Some(size) if in_hex => format!("{size:#x} bytes"),
                    Some(size) => count(size, "byte"),
                };
                (size, strip(&cells, "byte"))
            }
        };
        let summary = match &layout.front.text {
            Some(text) => classed("p", "note lead", self.text(&text.value, names)?),
            None => String::new(),
        };
        let title = escape(&layout.title.value);
        let head = format!("{title} {}", classed("span", "size", size));
        let inner = summary + &strip + &classed("ul", "wire", rows) + below;
        Ok(if layout.front.attributes.has(AttributeWord::Folded) {
            let head = classed("summary", "head", head);
            classed("details", "msg group", head + &inner)
        } else {
            classed("section", "msg", classed("p", "head", head) + &inner)
        })
    }

    /// The row of a part, or nothing for one that no field explains.
    fn layout_row(
        &self,
        part: &BlockPart<'a>,
        names: &Names,
        in_hex: bool,
    ) -> Result<String, PageError> {
        let Some(field) = part.field else {
            return Ok(String::new());
        };
        let front = &field.written.front;
        let mut text = String::new();
        if !front.is_ignored() {
            text = self.text(text_of(front), names)?;
        }
        if front.is_unknown() {
            text = not_known(&text);
        }
        if let Some(events) = front.attributes.events() {
            text += &tag("small", format!("In: {}", escape(&events.value)));
        }
        let mut cases = String::new();
        for value in field.written.values.iter().flat_map(List::values) {
            let says = self.fact(text_of(&value.front), evidence_of(&value.front)?, names)?;
            cases += &tag("li", tag("code", value.number.value) + &tag("span", says));
        }
        // The marks of the cases are enough.
        let shown = if cases.is_empty() {
            mark(evidence_of(front)?)
        } else {
            text += &classed("ul", "cases", cases);
            tag("span", "")
        };
        for (title, says) in [
            ("Seen", front.attributes.seen()),
            ("Notes", front.attributes.note()),
        ] {
            if let Some(says) = says {
                text += &quiet(title, &[self.text(&says.value, names)?]);
            }
        }
        let cell = Cell::of_block_part(part, in_hex);
        let what = match (part.place, field.ty()) {
            (Place::Bits { .. }, _) => tag("samp", count(cell.size.unwrap_or_default(), "bit")),
            (_, Some(ty)) => self.type_of(ty)?,
            (_, None) => String::new(),
        };
        let name = field_name(field.name());
        let row = [
            classed("span", "off", &cell.place),
            classed("span", "what", format!("{name} {what}")),
            classed("span", "means", text),
            shown,
        ];
        Ok(classed("li", cell.kind.class(), row.concat()))
    }

    /// The examples of a format, taken apart, in a fold. Those of a region with one rectangle or none are drawn, and open.
    fn format_examples(
        &self,
        name: &str,
        first: Option<&Block<'a>>,
    ) -> Result<Vec<String>, PageError> {
        let (mut drawn, mut shown) = (Vec::new(), Vec::new());
        for (vector, data) in examples(self.layouts, name)? {
            let pieces = read_format(self.layouts, name, data)?;
            if name == REGION && pieces.len() <= ONE_RECTANGLE {
                drawn.push(region(&pieces));
                continue;
            }
            let blocks = pieces.iter().map(|piece| {
                let cell = Cell::of_piece(piece);
                let value = piece.value.as_ref().map(|value| {
                    let value = if name == REGION {
                        limit(value)
                    } else {
                        let in_hex = piece
                            .field
                            .is_some_and(|field| self.layouts.is_block_hex(field));
                        show(value, in_hex)
                    };
                    format!(": {}", tag("b", escape(&value)))
                });
                let says = format!("{}{}", cell.label, value.unwrap_or_default());
                dumped(&cell, &hex(piece.data), &says)
            });
            let blocks = classed("div", "wire dump", blocks.collect::<String>());
            let title = self.text(vector.title.get_ref(), &[])?;
            let mut caption = caption(&title, vector.origin) + ".";
            if vector.message.is_some() {
                caption += " The port names are set to 0.";
            }
            let value = match first {
                Some(first) => self.record_value(name, first, &pieces)?,
                None => String::new(),
            };
            shown.push(classed("p", "note", caption) + &blocks + &value);
        }
        if !shown.is_empty() {
            let summary = tag("summary", title(shown.len()));
            let fold = classed("details", "ex", summary + &shown.concat());
            drawn.push(classed("section", "msg", fold));
        }
        Ok(drawn)
    }
}

/// A word of a region. Those at its ends have names.
fn limit(value: &Value) -> String {
    match value {
        Value::Integer(number) if *number == i32::MIN.into() => "INT_MIN".to_owned(),
        Value::Integer(number) if *number == i32::MAX.into() => "INT_MAX".to_owned(),
        value => value.to_string(),
    }
}

/// The words of a region with one rectangle, and the rectangle. An empty one has no picture.
fn region(pieces: &[FormatPiece<'_, '_>]) -> String {
    let value = |index: usize| {
        let value = pieces.get(index).and_then(|piece| piece.value.as_ref());
        value.map(limit).unwrap_or_default()
    };
    let blocks = pieces.iter().enumerate().map(|(index, piece)| {
        let kind = match piece.name.as_str() {
            "x" => Kind::Number,
            "y" => Kind::Port,
            _ => Kind::Fixed,
        };
        let text = tag("i", Cell::of_piece(piece).place)
            + &tag("span", human(&piece.name))
            + &tag("strong", value(index));
        classed("div", &format!("b {}", kind.class()), text)
    });
    let strip = classed("div", "strip", blocks.collect::<String>());
    let (title, picture) = if pieces.len() == ONE_RECTANGLE {
        let picture = rectangle([2, 4, 5, 6].map(value));
        ("One rectangle", picture)
    } else {
        ("An empty region", String::new())
    };
    let size = pieces.iter().map(|piece| piece.data.len()).sum::<usize>();
    let size = count(u64::try_from(size).unwrap_or(u64::MAX), "byte");
    let head = format!("{title} {}", classed("span", "size", size));
    let head = classed("p", "head", head);
    classed("section", "msg", head + &strip + &picture)
}

/// A picture of one rectangle.
fn rectangle([top, left, right, bottom]: [String; 4]) -> String {
    let text = |x: &str, y: &str, says: String, class: &str, anchor: &str| {
        let attributes = [
            ("class", class),
            ("x", x),
            ("y", y),
            ("text-anchor", anchor),
        ];
        with("text", &attributes, says)
    };
    let inner = [
        "<rect x=\"90\" y=\"26\" width=\"180\" height=\"58\" rx=\"2\"/>".to_owned(),
        text("180", "18", format!("y = {top}"), "edge-y", "middle"),
        text("180", "102", format!("y = {bottom}"), "edge-y", "middle"),
        text("82", "59", format!("x = {left}"), "edge-x", "end"),
        text("278", "59", format!("x = {right}"), "edge-x", "start"),
    ];
    let says = format!("A rectangle from x {left} to {right} and from y {top} to {bottom}");
    let attributes = [
        ("class", "region"),
        ("viewBox", "0 0 360 110"),
        ("role", "img"),
        ("aria-label", &says),
    ];
    with("svg", &attributes, inner.concat())
}
