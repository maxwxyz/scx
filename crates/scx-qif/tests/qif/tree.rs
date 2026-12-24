// Written for solidcorex. Apache-2.0.
//! A document as a tree, read with `scx-xml` and nothing of `scx-qif`.

use std::collections::BTreeMap;

use scx_qif::NAMESPACE;
use scx_xml::{Event, Reader};

#[derive(Clone, Debug, Default)]
pub struct Node {
    pub name: String,
    pub attributes: BTreeMap<String, String>,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    pub fn read(text: &str) -> Node {
        let mut reader = Reader::new(text);
        let mut open = vec![Node::default()];
        while let Some(event) = reader.next_event().unwrap() {
            match event {
                Event::Start(e) => {
                    assert_eq!(e.name.namespace(), Some(NAMESPACE));
                    open.push(Node {
                        name: e.name.local().to_owned(),
                        attributes: e
                            .attributes
                            .iter()
                            .map(|a| (a.name.local().to_owned(), a.value.to_string()))
                            .collect(),
                        ..Node::default()
                    });
                }
                Event::Text(t) if !t.is_blank() => {
                    open.last_mut().unwrap().text.push_str(&t.text);
                }
                Event::End(_) => {
                    let done = open.pop().unwrap();
                    open.last_mut().unwrap().children.push(done);
                }
                _ => {}
            }
        }
        open.remove(0).children.remove(0)
    }

    /// The first element at `path`, names joined with `/`.
    pub fn find(&self, path: &str) -> Option<&Node> {
        path.split('/')
            .try_fold(self, |n, name| n.children.iter().find(|c| c.name == name))
    }

    pub fn at(&self, path: &str) -> &Node {
        self.find(path)
            .unwrap_or_else(|| panic!("no {path} in {}", self.name))
    }

    pub fn given(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    pub fn id(&self) -> u32 {
        self.given("id").unwrap().parse().unwrap()
    }

    pub fn numbers(&self) -> Vec<f64> {
        numbers(&self.text)
    }

    pub fn number(&self) -> f64 {
        self.text.parse().unwrap()
    }

    pub fn point(&self) -> [f64; 3] {
        self.numbers().try_into().unwrap()
    }

    /// The element and everything in it.
    pub fn all(&self) -> Vec<&Node> {
        let mut out = vec![self];
        let mut k = 0;
        while k < out.len() {
            out.extend(out[k].children.iter());
            k += 1;
        }
        out
    }

    pub fn named(&self, name: &str) -> Vec<&Node> {
        self.all().into_iter().filter(|n| n.name == name).collect()
    }

    /// The numbers a list such as `FaceIds` names.
    pub fn ids(&self) -> Vec<u32> {
        self.children
            .iter()
            .map(|i| {
                assert_eq!(i.name, "Id");
                i.text.parse().unwrap()
            })
            .collect()
    }
}

pub fn numbers(text: &str) -> Vec<f64> {
    text.split_whitespace()
        .map(|x| x.parse().unwrap())
        .collect()
}
