//! The recorded examples (C9).

use std::collections::{BTreeMap, BTreeSet};

use super::Checker;
use crate::ast::{Answer, FieldType, Routine};
use crate::decode::{
    Call, Descriptor, Header, ReadMessage, descriptor_count, descriptors, names_port, read_vector,
};
use crate::definitions::{Bytes, Origin, Vector, Way};
use crate::diagnostic::Diagnostic;
use crate::layout::{Items, Misfit, Role};
use crate::source::Span;
use crate::value::Value;

/// The number of a reply is that of its request and this.
const REPLY_ID: i128 = 100;

impl<'a> Checker<'a> {
    pub(super) fn of_vectors(&self, name: &str, vectors: &'a [Vector]) -> Vec<Diagnostic> {
        let definitions = self.definitions();
        let routine = definitions.routines.get(name);
        let is_format = definitions.formats.contains_key(name);
        if !is_format && routine.is_none() {
            let message = format!("no routine and no format `{name}`");
            return vec![Diagnostic::error(Span::default(), message)];
        }
        let mut found = Vec::new();
        let mut names = BTreeSet::new();
        for vector in vectors {
            let place = Span::from(vector.name.span());
            let mut messages = Vec::new();
            if !names.insert(vector.name.get_ref()) {
                messages.push("it is there twice".to_owned());
            }
            messages.extend(self.origin(vector));
            match routine {
                Some(routine) if !is_format => {
                    self.call(&routine.content.routine, vector, &mut messages);
                }
                _ => message(vector, &mut messages),
            }
            found.extend(messages.into_iter().map(|message| {
                let message = format!("`{}`: {message}", vector.name.get_ref());
                Diagnostic::error(place, message)
            }));
            let title = &vector.title;
            self.text(title.get_ref(), title.span().into(), &mut found);
        }
        found
    }

    /// A recording has it, or an evidence says how we know it.
    fn origin(&self, vector: &Vector) -> Option<String> {
        match vector.origin {
            Origin::Recorded => {
                let recordings = &self.definitions().recordings.content;
                let mut files = recordings.values().flat_map(|recording| &recording.files);
                let name = vector.recording.as_ref().map(|name| name.get_ref());
                let is_there = name.is_some_and(|name| files.any(|file| file == name));
                let name = name.map_or("", String::as_str);
                (!is_there).then(|| format!("`recordings.toml` has no file `{name}`"))
            }
            Origin::Constructed => vector
                .evidence
                .is_none()
                .then(|| "no evidence, which a constructed vector needs".to_owned()),
        }
    }

    /// A call of a routine.
    fn call(&self, routine: &'a Routine, vector: &'a Vector, found: &mut Vec<String>) {
        if vector.message.is_some() {
            found.push("only the vector of a format has a `message`".to_owned());
        }
        if vector.request.is_none() {
            found.push("no `request`".to_owned());
        }
        let is_one_way =
            matches!(&routine.answer, Some(answer) if matches!(answer.value, Answer::None(_)));
        let has_no_reply = is_one_way || vector.status.is_some() || vector.no_reply == Some(true);
        if vector.reply.is_some() == has_no_reply {
            let message = "it has a `reply`, or its routine has none, or it has the `status` of a \
                           refusal or `no_reply`";
            found.push(message.to_owned());
        }
        let call = match read_vector(&self.layouts, routine, vector) {
            Ok(call) => call,
            Err(Misfit(message)) => {
                found.push(format!("can't read it: {message}"));
                return;
            }
        };
        for way in Way::ALL {
            if let Some(Bytes(data)) = vector.bytes(way) {
                let Some(header) = Header::read(data) else {
                    found.push(format!("the {way} ends before its header does"));
                    continue;
                };
                self::header(routine, way, data, &header, found);
                if let Some(message) = call.message(way) {
                    memory_and_ports(way, data, &header, message, found);
                }
            }
            self.memory(way, &call, vector, found);
            // What was refused can have anything in it.
            if let Some(message) = call.message(way).filter(|_| vector.status.is_none()) {
                self.listed(message, found);
            }
        }
    }

    /// An `enum` has only values that its type lists.
    fn listed(&self, message: &ReadMessage<'_>, found: &mut Vec<String>) {
        for (part, piece) in message.parts() {
            let items = part.field.and_then(|field| field.items());
            if let (Role::Number, Some(items), Some(value)) = (part.role, items, &piece.value) {
                for one in self.not_listed(&items.ty, value) {
                    let message = format!("`{}` is {one}, which its type does not list", part.name);
                    found.push(message);
                }
            }
        }
    }

    /// The memory, its descriptor and the count in the message agree.
    fn memory(&self, way: Way, call: &Call<'_>, vector: &Vector, found: &mut Vec<String>) {
        let given = vector.memory(way);
        let parts = || call.message(way).into_iter().flat_map(ReadMessage::parts);
        let regions: Vec<_> = parts()
            .filter(|(part, _)| part.role == Role::Memory)
            .collect();
        if regions.len() != given.len() {
            found.push(format!(
                "the {way} has {} pieces of memory, and the vector the bytes of {}",
                regions.len(),
                given.len()
            ));
        }
        let mut sizes = BTreeMap::new();
        for ((part, piece), Bytes(data)) in regions.iter().zip(given) {
            let size = match piece.descriptor {
                Some(Descriptor::Memory { size, .. }) => size,
                Some(Descriptor::Port(_)) | None => 0,
            };
            let items = part.field.and_then(|field| field.items());
            sizes.insert(part.name.as_str(), (size, items));
            let is_cut = vector.cut == Some(true) && data.len() < size as usize;
            if data.len() != size as usize && !is_cut {
                found.push(format!(
                    "`{}` has {} bytes, and its descriptor says {size}",
                    part.name,
                    data.len()
                ));
            }
        }
        for (part, piece) in parts() {
            let field = part.field.and_then(|field| field.written());
            let (of, is_items) = match field.and_then(|field| field.ty.as_ref()) {
                Some(FieldType::SizeOf(of)) => (of, false),
                Some(FieldType::CountOf(of)) => (of, true),
                _ => continue,
            };
            let Some((size, items)) = sizes.get(of.value.as_str()) else {
                continue;
            };
            let each = items
                .as_ref()
                .filter(|_| is_items)
                .map_or(Ok(1), |items: &Items<'_>| {
                    self.layouts.types.item_size(&items.ty)
                });
            let Some(Value::Integer(count)) = piece.value else {
                continue;
            };
            if each.is_ok_and(|each| count * i128::from(each) != i128::from(*size)) {
                found.push(format!(
                    "`{}` is {count}, and `{}` has {size} bytes",
                    part.name, of.value
                ));
            }
        }
    }
}

/// A message says that it has memory and ports, and how many, if and only if its routine has them.
fn memory_and_ports(
    way: Way,
    data: &[u8],
    header: &Header,
    message: &ReadMessage<'_>,
    found: &mut Vec<String>,
) {
    let count = |role| {
        message
            .parts()
            .filter(|(part, _)| part.role == role)
            .count()
    };
    let wanted = count(Role::Memory) + count(Role::Port);
    match (header.is_complex, wanted > 0) {
        (true, false) => found.push(format!(
            "the header of the {way} says that it has memory or ports, and it has none"
        )),
        (false, true) => found.push(format!(
            "the {way} has memory or ports, and its header does not say so"
        )),
        _ => {}
    }
    if descriptors(data).is_none() {
        found.push(format!("the {way} ends before its memory and ports do"));
    }
    let written = descriptor_count(data).filter(|_| count(Role::DescriptorCount) > 0);
    if let Some(written) = written.filter(|written| *written as usize != wanted) {
        found.push(format!(
            "the {way} says that it has {written} pieces of memory and ports, and it has {wanted}"
        ));
    }
}

/// The header of a call's message.
fn header(routine: &Routine, way: Way, data: &[u8], header: &Header, found: &mut Vec<String>) {
    let size = header.size;
    if size as usize != data.len() {
        let length = data.len();
        found.push(format!(
            "the {way} is {length} bytes, and its header says {size}"
        ));
    }
    let id = i128::from(header.id);
    let extra = match way {
        Way::Request => 0,
        Way::Reply => REPLY_ID,
    };
    if id != routine.id.value + extra {
        found.push(format!("the {way} has the id {id}"));
    }
    if names_port(data) {
        found.push(format!(
            "the {way} has a port name or an address in it, which should be 0"
        ));
    }
}

/// A message that is no call of a routine, such as a wakeup.
fn message(vector: &Vector, found: &mut Vec<String>) {
    let is_call = [Way::Request, Way::Reply]
        .into_iter()
        .any(|way| vector.bytes(way).is_some() || !vector.memory(way).is_empty())
        || vector.status.is_some()
        || vector.cut.is_some()
        || vector.no_reply.is_some();
    if is_call {
        found.push("the vector of a format has only a `message`, and is no call".to_owned());
    }
    let Some(Bytes(data)) = &vector.message else {
        found.push("no `message`".to_owned());
        return;
    };
    let header = Header::read(data).filter(|header| header.size as usize == data.len());
    let Some(header) = header else {
        let length = data.len();
        found.push(format!(
            "it is {length} bytes, and its header does not say so"
        ));
        return;
    };
    if names_port(data) || header.voucher_port != 0 {
        found.push("it has a port name or an address in it, which should be 0".to_owned());
    }
    let has_none = descriptors(data).is_none_or(|all| all.is_empty());
    if header.is_complex && has_none {
        let message = "its header says that it has memory or ports, and they are not there";
        found.push(message.to_owned());
    }
}
