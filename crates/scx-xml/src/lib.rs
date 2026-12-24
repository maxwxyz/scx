// Written for solidcorex. Apache-2.0.
//! XML 1.0 (fifth edition) with Namespaces in XML 1.0 (third edition), read and written, on
//! the standard library only.
//!
//! - [`decode`] turns a file's bytes (UTF-8 or UTF-16) into text, borrowed when it can be.
//! - [`Reader`] reads that text as a stream of [`Event`]s: start, end, text, processing
//!   instruction. Names are resolved to their namespaces, and each event has its [`Position`].
//! - [`Writer`] writes a document. The same calls give the same bytes.
//!
//! ```
//! use scx_xml::{Event, Reader, decode};
//!
//! let text = decode(br#"<p:a xmlns:p="urn:x" b="1 &lt; 2">x&#x2300;</p:a>"#)?;
//! let mut reader = Reader::new(&text);
//! while let Some(event) = reader.next_event()? {
//!     match event {
//!         Event::Start(e) => {
//!             assert!(e.name.is(Some("urn:x"), "a"));
//!             assert_eq!(e.attribute(None, "b"), Some("1 < 2"));
//!         }
//!         Event::Text(t) => assert_eq!(t.text, "x⌀"),
//!         _ => {}
//!     }
//! }
//! # Ok::<(), scx_xml::XmlError>(())
//! ```
//!
//! **Hostile input.** The reader follows no reference to a file or entity: a document type
//! declaration is refused where it starts, so only the five predefined entities and character
//! references are replaced, and replacing one never makes the text longer. What the reader holds
//! grows with the text it has read, never with a size the text claims. [`Limits`] bounds what
//! the document can make a caller build. Nothing recurses.
//!
//! **What is checked.** Well-formedness and the namespace constraints. Nothing is validated
//! against a schema.
//!
//! Section numbers (§) are those of XML 1.0; "NS §" are those of Namespaces in XML 1.0.
//!
//! Modules, bottom to top: `chars`, `error`, `name`, `read`, then `decode` and `write`.

#![cfg_attr(not(test), deny(clippy::let_underscore_must_use))]

mod chars;
mod decode;
mod error;
mod name;
mod read;
mod write;

pub use decode::decode;
pub use error::{Encoding, Limit, Position, Refusal, Unsupported, WriteError, XmlError};
pub use name::{Name, XML_NAMESPACE};
pub use read::{Attribute, Element, End, Event, Instruction, Limits, Reader, Text};
pub use write::Writer;
