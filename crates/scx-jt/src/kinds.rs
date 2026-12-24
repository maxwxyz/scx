// Written for solidcorex. Apache-2.0.
//! The object types this crate reads and writes (Annex A).

use crate::guid::Guid;

/// The tail most of the scene graph's types share.
const fn graph(first: u32) -> Guid {
    let tail = [0x9b, 0x6b, 0x00, 0x80, 0xc7, 0xbb, 0x59, 0x97];
    Guid(first, 0x2ac8, 0x11d1, tail)
}

/// The tail the types of parts, assemblies and their data share.
const fn product(first: u32) -> Guid {
    let tail = [0xa5, 0x06, 0x00, 0x60, 0x97, 0xbd, 0xc6, 0xe1];
    Guid(first, 0x38fb, 0x11d1, tail)
}

/// The tail the primitive set's node and data share.
const fn primitives(first: u32) -> Guid {
    let tail = [0x9d, 0xaf, 0x00, 0xa0, 0xc9, 0xc7, 0xdd, 0xc2];
    Guid(first, 0x1ad9, 0x11d3, tail)
}

/// The tail the point set's node and data share.
const fn points(second: u16) -> Guid {
    let tail = [0x19, 0x98, 0x08, 0x00, 0x09, 0x83, 0x5d, 0x5a];
    Guid(0x9813_4716, second, 0x0818, tail)
}

// Nodes.
pub(crate) const BASE_NODE: Guid = graph(0x10dd_1035);
pub(crate) const PARTITION: Guid = graph(0x10dd_103e);
pub(crate) const GROUP: Guid = graph(0x10dd_101b);
pub(crate) const INSTANCE: Guid = graph(0x10dd_102a);
pub(crate) const LEVELS: Guid = graph(0x10dd_102c);
pub(crate) const RANGE_LEVELS: Guid = graph(0x10dd_104c);
pub(crate) const SWITCH: Guid = graph(0x10dd_10f3);
pub(crate) const PART: Guid = product(0xce35_7244);
pub(crate) const ASSEMBLY: Guid = product(0xce35_7245);
pub(crate) const BASE_SHAPE: Guid = graph(0x10dd_1059);
pub(crate) const VERTEX_SHAPE: Guid = graph(0x10dd_107f);
pub(crate) const TRIANGLES: Guid = graph(0x10dd_1077);
pub(crate) const POLYGONS: Guid = graph(0x10dd_1048);
pub(crate) const POLYLINES: Guid = graph(0x10dd_1046);
pub(crate) const POINTS: Guid = points(0x0010);
pub(crate) const PRIMITIVES: Guid = primitives(0xe403_73c1);
pub(crate) const NULL_SHAPE: Guid = {
    let tail = [0xa0, 0x7d, 0xb0, 0xee, 0x79, 0xf7, 0x94, 0x94];
    Guid(0xd239_e7b6, 0xdd77, 0x4289, tail)
};

// Attributes.
pub(crate) const MATERIAL: Guid = graph(0x10dd_1030);
pub(crate) const TRANSFORM: Guid = graph(0x10dd_1083);

// Property atoms.
pub(crate) const TEXT_ATOM: Guid = graph(0x10dd_106e);
pub(crate) const INTEGER_ATOM: Guid = graph(0x10dd_102b);
pub(crate) const FLOAT_ATOM: Guid = graph(0x10dd_1019);
pub(crate) const REFERENCE_ATOM: Guid = graph(0x10dd_1004);
pub(crate) const BASE_ATOM: Guid = graph(0x10dd_104b);
pub(crate) const DATE_ATOM: Guid = product(0xce35_7246);
pub(crate) const LATE_ATOM: Guid = {
    let tail = [0xa3, 0xa7, 0x00, 0xaa, 0x00, 0xd1, 0x09, 0x54];
    Guid(0xe0b0_5be5, 0xfbbd, 0x11d1, tail)
};
pub(crate) const VECTOR_ATOM: Guid = {
    let tail = [0x9d, 0x07, 0xc7, 0x22, 0x7e, 0x9f, 0xef, 0x76];
    Guid(0x2e7d_b4be, 0xc71a, 0x4b18, tail)
};

// Data in segments of their own.
pub(crate) const PROPERTIES: Guid = product(0xce35_7247);
pub(crate) const TRIANGLE_DATA: Guid = graph(0x10dd_10ab);
pub(crate) const XT: Guid = {
    let tail = [0x9b, 0x6b, 0x00, 0x80, 0xc7, 0xbb, 0x59, 0x97];
    Guid(0x873a_70e0, 0x2ac9, 0x11d1, tail)
};
