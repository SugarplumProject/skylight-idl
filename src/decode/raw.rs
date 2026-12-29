//! The bytes of a Mach message in front of its fields: the header, the number of descriptors, and the descriptors.

use zerocopy::little_endian::{U32, U64};
use zerocopy::{FromBytes, Immutable, KnownLayout, Unaligned};

/// This bit of the header says that descriptors follow it.
const IS_COMPLEX: u32 = 0x8000_0000;
/// The kind of a descriptor of a port. All others are of memory.
const PORT: u8 = 0;

/// `mach_msg_header_t`.
#[derive(FromBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
struct RawHeader {
    bits: U32,
    size: U32,
    remote_port: U32,
    local_port: U32,
    voucher_port: U32,
    id: U32,
}

/// `mach_msg_body_t`, behind the header of a message with descriptors.
#[derive(FromBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
struct RawBody {
    header: RawHeader,
    descriptor_count: U32,
}

/// `mach_msg_port_descriptor_t`. Every other descriptor has its kind at the same place.
#[derive(FromBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
struct RawPort {
    name: U32,
    padding: [u8; 6],
    disposition: u8,
    kind: u8,
}

/// `mach_msg_ool_descriptor64_t`.
#[derive(FromBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
struct RawMemory {
    address: U64,
    deallocate: u8,
    copy: u8,
    padding: u8,
    kind: u8,
    size: U32,
}

const _: () = assert!(size_of::<RawHeader>() == 24);
const _: () = assert!(size_of::<RawBody>() == 28);
const _: () = assert!(size_of::<RawPort>() == 12);
const _: () = assert!(size_of::<RawMemory>() == 16);

/// What the header of a message says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Header {
    /// Whether descriptors follow it.
    pub(crate) is_complex: bool,
    /// The size of the whole message.
    pub(crate) size: u32,
    /// The names of the ports that it goes to and that the reply goes to.
    pub(crate) ports: [u32; 2],
    /// The name of its voucher port.
    pub(crate) voucher_port: u32,
    /// The number of the message.
    pub(crate) id: u32,
}

impl From<&RawHeader> for Header {
    fn from(raw: &RawHeader) -> Self {
        Self {
            is_complex: raw.bits.get() & IS_COMPLEX != 0,
            size: raw.size.get(),
            ports: [raw.remote_port.get(), raw.local_port.get()],
            voucher_port: raw.voucher_port.get(),
            id: raw.id.get(),
        }
    }
}

impl Header {
    /// `None` if the message ends before its header does.
    pub(crate) fn read(message: &[u8]) -> Option<Self> {
        let (raw, _) = RawHeader::ref_from_prefix(message).ok()?;
        Some(raw.into())
    }
}

/// A port or memory that comes with a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Descriptor {
    /// The name of a port.
    Port(u32),
    /// Memory that is not in the message itself.
    Memory {
        /// Where it is in the process that sent it.
        address: u64,
        /// How many bytes it has.
        size: u32,
    },
}

impl Descriptor {
    /// The first descriptor in these bytes, and what is behind it. `None` if they end before it does.
    pub(super) fn read(bytes: &[u8]) -> Option<(Self, &[u8])> {
        let (port, behind_port) = RawPort::ref_from_prefix(bytes).ok()?;
        if port.kind == PORT {
            return Some((Self::Port(port.name.get()), behind_port));
        }
        let (memory, behind) = RawMemory::ref_from_prefix(bytes).ok()?;
        let memory = Self::Memory {
            address: memory.address.get(),
            size: memory.size.get(),
        };
        Some((memory, behind))
    }
}

/// The number of descriptors that a message says it has, if its header says that it has some. `None` if it ends before that.
pub(crate) fn descriptor_count(message: &[u8]) -> Option<u32> {
    let (raw, _) = RawBody::ref_from_prefix(message).ok()?;
    Some(raw.descriptor_count.get())
}

/// The descriptors of a message, as its own bytes say, or `None` if it ends before they do.
pub(crate) fn descriptors(message: &[u8]) -> Option<Vec<Descriptor>> {
    if !Header::read(message)?.is_complex {
        return Some(Vec::new());
    }
    let (body, mut rest) = RawBody::ref_from_prefix(message).ok()?;
    let mut found = Vec::new();
    for _ in 0..body.descriptor_count.get() {
        let (descriptor, behind) = Descriptor::read(rest)?;
        found.push(descriptor);
        rest = behind;
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definitions::Bytes;

    /// A message with a port and memory.
    fn message() -> Vec<u8> {
        let hex = "12000080 38000000 01000000 02000000 03000000 cb000000 02000000 \
                   04000000 00000000 00001100 \
                   05000000 06000000 01010001 10000000";
        Bytes::from_hex(hex).unwrap().0
    }

    #[test]
    fn a_header_and_its_descriptors() {
        let message = message();
        let header = Header {
            is_complex: true,
            size: 56,
            ports: [1, 2],
            voucher_port: 3,
            id: 203,
        };
        assert_eq!(Header::read(&message), Some(header));
        assert_eq!(descriptor_count(&message), Some(2));
        let memory = Descriptor::Memory {
            address: 0x6_0000_0005,
            size: 16,
        };
        let wanted = vec![Descriptor::Port(4), memory];
        assert_eq!(descriptors(&message), Some(wanted));
    }

    #[test]
    fn what_ends_too_early_is_not_read() {
        let message = message();
        for end in 0..message.len() {
            let short = &message[..end];
            assert_eq!(Header::read(short).is_some(), end >= 24, "{end}");
            assert_eq!(descriptor_count(short).is_some(), end >= 28, "{end}");
            assert_eq!(descriptors(short), None, "{end}");
        }
        // Without the bit there are none, whatever follows the header.
        let mut simple = message;
        simple[3] = 0;
        assert_eq!(descriptors(&simple[..24]), Some(Vec::new()));
    }

    #[test]
    fn a_large_number_of_descriptors_ends_with_the_message() {
        let mut message = message();
        message[24..28].fill(0xff);
        assert_eq!(descriptors(&message), None);
    }
}
