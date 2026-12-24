// Written for solidcorex. Apache-2.0.
//! [`Limits`]: what a read refuses beyond.

/// What a read refuses beyond. The default is meant for files of a few gigabytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Limits {
    /// The most segments a file's contents may list.
    pub segments: usize,
    /// The most bytes one segment may unpack to.
    pub unpacked: usize,
    /// The most elements in the scene graph.
    pub elements: usize,
    /// The deepest nesting of the scene graph.
    pub depth: usize,
    /// The most placed occurrences: every path from the root to a part or an assembly.
    pub instances: usize,
    /// The most points, and the most triangles, of one shape.
    pub mesh: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            segments: 4 << 20,
            unpacked: 1 << 30,
            elements: 16 << 20,
            depth: 256,
            instances: 1 << 20,
            mesh: 1 << 28,
        }
    }
}
