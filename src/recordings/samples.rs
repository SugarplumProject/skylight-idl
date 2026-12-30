//! Takes the recorded calls apart, with the layouts of their routines.

use std::collections::{BTreeMap, BTreeSet};

use indexmap::IndexMap;

use super::Traces;
use super::trace::RecordedCall;
use crate::ast::Routine;
use crate::decode::{Descriptor, decode, read_u32};
use crate::definitions::{Bytes, Way};
use crate::diagnostic::Diagnostic;
use crate::layout::{Layouts, Message, Misfit, Role};
use crate::source::Source;
use crate::value::Value;

/// The offset of the status of a reply that has one.
const STATUS_AT: usize = 32;

/// What the fields of one message say.
#[derive(Clone, Debug, Default)]
pub(super) struct Fields {
    /// Each field with its value, or with `None` where that is nothing one can compare.
    pub(super) values: BTreeMap<String, Option<Value>>,
    /// The fields in memory whose bytes the recording does not have, or not all of them.
    pub(super) not_saved: BTreeSet<String>,
}

/// One call of a routine.
#[derive(Clone, Debug)]
pub(super) struct Sample {
    pub(super) request: Fields,
    /// Empty for a refusal, and if there is no reply.
    pub(super) reply: Fields,
    pub(super) status: i32,
    pub(super) request_size: usize,
    /// `None` if there is no reply with fields.
    pub(super) reply_size: Option<usize>,
    pub(super) is_one_way: bool,
}

impl Sample {
    pub(super) const fn fields(&self, way: Way) -> &Fields {
        match way {
            Way::Request => &self.request,
            Way::Reply => &self.reply,
        }
    }
}

/// The layouts of both messages of a routine.
#[derive(Clone, Debug)]
pub(super) struct Messages<'a> {
    pub(super) request: Option<Message<'a>>,
    pub(super) reply: Option<Message<'a>>,
}

impl<'a> Messages<'a> {
    fn new(layouts: &Layouts<'a>, routine: &'a Routine) -> Result<Self, Diagnostic> {
        Ok(Self {
            request: layouts.message(routine, Way::Request)?,
            reply: layouts.message(routine, Way::Reply)?,
        })
    }

    pub(super) const fn of(&self, way: Way) -> Option<&Message<'a>> {
        match way {
            Way::Request => self.request.as_ref(),
            Way::Reply => self.reply.as_ref(),
        }
    }
}

/// A routine with what the recordings have of it.
#[derive(Clone, Debug)]
pub(super) struct RecordedRoutine<'a> {
    pub(super) source: &'a Source,
    pub(super) routine: &'a Routine,
    pub(super) messages: Messages<'a>,
    /// Its samples by recording. The list is empty for one that has none.
    pub(super) samples: IndexMap<&'a str, Vec<Sample>>,
}

/// The calls of all routines that have a definition, read with it.
#[derive(Clone, Debug)]
pub struct Recorded<'a> {
    pub(super) layouts: &'a Layouts<'a>,
    pub(super) traces: &'a Traces,
    pub(super) routines: IndexMap<&'a str, RecordedRoutine<'a>>,
}

impl<'a> Recorded<'a> {
    /// Reads all calls.
    ///
    /// # Errors
    ///
    /// If a routine has no layout, or if a call has another one. That is told once for each routine.
    pub fn new(
        layouts: &'a Layouts<'a>,
        traces: &'a Traces,
    ) -> Result<Self, Vec<(&'a Source, Vec<Diagnostic>)>> {
        // The calls are looked through once, and not once for each routine.
        let mut calls: BTreeMap<(&str, &str), Vec<(&str, &RecordedCall)>> = BTreeMap::new();
        for (recording, runs) in &traces.recordings {
            for (run, call) in traces.calls(runs) {
                if let Some(routine) = &call.routine {
                    let key = (routine.as_str(), recording.as_str());
                    calls.entry(key).or_default().push((run, call));
                }
            }
        }
        let mut routines = IndexMap::new();
        let mut problems = Vec::new();
        for (name, document) in &layouts.definitions.routines {
            let routine = &document.content.routine;
            let read = || {
                let messages = Messages::new(layouts, routine)?;
                let mut samples = IndexMap::new();
                for recording in traces.recordings.keys() {
                    let calls = calls.get(&(name.as_str(), recording.as_str()));
                    let calls = calls.into_iter().flatten().map(|(run, call)| {
                        read_sample(layouts, &messages, call).map_err(|Misfit(message)| {
                            let message = format!("can't read a call in `{run}`: {message}");
                            Diagnostic::error(routine.name.span, message)
                        })
                    });
                    samples.insert(recording.as_str(), calls.collect::<Result<Vec<_>, _>>()?);
                }
                Ok(RecordedRoutine {
                    source: &document.source,
                    routine,
                    messages,
                    samples,
                })
            };
            match read() {
                Ok(found) => {
                    routines.insert(name.as_str(), found);
                }
                Err(error) => problems.push((&document.source, vec![error])),
            }
        }
        if problems.is_empty() {
            Ok(Self {
                layouts,
                traces,
                routines,
            })
        } else {
            Err(problems)
        }
    }

    /// How many routines have a definition.
    #[must_use]
    pub fn routines(&self) -> usize {
        self.routines.len()
    }
}

fn read_sample<'a>(
    layouts: &Layouts<'a>,
    messages: &Messages<'a>,
    call: &RecordedCall,
) -> Result<Sample, Misfit> {
    let request = messages.request.as_ref();
    let request = request.ok_or_else(|| Misfit("the routine has no request".to_owned()))?;
    let mut sample = Sample {
        request: read_message(layouts, request, &call.request, &call.request_memory)?,
        reply: Fields::default(),
        status: 0,
        request_size: call.request.len(),
        reply_size: None,
        is_one_way: call.is_one_way,
    };
    if let Some(reply) = call.reply.as_ref().filter(|reply| !reply.is_empty()) {
        sample.status = status(reply).ok_or_else(|| Misfit("a reply ends too early".to_owned()))?;
        if let Some(message) = messages.reply.as_ref().filter(|_| sample.status == 0) {
            sample.reply = read_message(layouts, message, reply, &call.reply_memory)?;
            sample.reply_size = Some(reply.len());
        }
    }
    Ok(sample)
}

/// The status of a reply, which is 0 for one with memory or ports. `None` if it ends too early.
pub(super) fn status(reply: &[u8]) -> Option<i32> {
    let is_complex = crate::decode::Header::read(reply)?.is_complex;
    if is_complex {
        return Some(0);
    }
    read_u32(reply, STATUS_AT).map(u32::cast_signed)
}

/// The values of one message. `saved` is its memory, as far as the recording has it.
fn read_message<'a>(
    layouts: &Layouts<'a>,
    message: &Message<'a>,
    data: &[u8],
    saved: &BTreeMap<usize, Vec<u8>>,
) -> Result<Fields, Misfit> {
    let mut fields = Fields::default();
    let mut memory = Vec::new();
    let regions = message.parts.iter();
    let regions = regions.filter(|part| matches!(part.role, Role::Memory | Role::Port));
    for (index, part) in regions.enumerate() {
        if part.role == Role::Port {
            continue;
        }
        let descriptor = usize::try_from(part.at).ok().and_then(|at| data.get(at..));
        let descriptor = descriptor.and_then(Descriptor::read);
        let Some((Descriptor::Memory { size, .. }, _)) = descriptor else {
            let message = format!("`{}` is no memory in it", part.name);
            return Err(Misfit(message));
        };
        let bytes = saved.get(&index).map_or(&[][..], Vec::as_slice);
        // Of memory that is not whole nothing is read, so it doesn't matter what is given for it.
        let is_whole = size == 0 || bytes.len() == size as usize;
        memory.push(Bytes(if is_whole && size > 0 {
            bytes.to_vec()
        } else {
            Vec::new()
        }));
        if !is_whole {
            fields.not_saved.insert(part.name.clone());
        }
    }
    let pieces = decode(&layouts.types, message, data, &memory)?;
    for (part, piece) in message.parts.iter().zip(pieces) {
        if part.field.is_some() {
            let value = piece.value;
            let value = value.filter(|_| !fields.not_saved.contains(&part.name));
            fields.values.insert(part.name.clone(), value);
        }
    }
    Ok(fields)
}
