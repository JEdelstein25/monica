//! vCard and iCalendar documents, read and written byte for byte as sabre/vobject 4.5.4
//! does it in the PHP app.
//!
//! DAV ETags are the sha1 of the serialized text, so [`Document::serialize`] must
//! give exactly what `$document->serialize()` gives: children grouped by name in the
//! order each name first appeared, `VERSION` first and `VTIMEZONE` before other
//! components, CRLF line endings, lines folded at 75 octets without splitting UTF-8
//! sequences, and sabre's value escaping and parameter quoting. [`read`] parses like
//! `Reader::read($data, Reader::OPTION_FORGIVING + Reader::OPTION_IGNORE_INVALID_LINES)`,
//! which every Monica caller uses, and [`Splitter`] like `Splitter\VCard` with the same
//! options. Values are bytes, not `String`, because sabre does not require UTF-8.
//!
//! The golden fixtures in `tests/fixtures/vobject` come from sabre itself; see the
//! README there.

mod parser;
mod php;
mod property;

use std::cell::Cell;
use std::fmt;
use std::ops::{Deref, DerefMut};

pub use parser::{Splitter, read};
pub use property::{Parameter, Property, RecurParts, Value};

/// The sabre/vobject version the PHP app ships (composer.lock), as it appears in PRODID.
pub const SABRE_VERSION: &str = "4.5.4";

/// The PRODID sabre gives a new `VCard` or `VCalendar`.
pub const PRODID: &str = "-//Sabre//Sabre VObject 4.5.4//EN";

/// Why sabre would refuse a document. Monica only catches [`Error::is_parse_exception`]
/// errors (`Sabre\VObject\ParseException`); the others are PHP errors there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `ParseException`.
    Parse(String),
    /// `EofException`, a `ParseException` for input that ends inside a component.
    Eof,
    /// `InvalidDataException`, such as an unknown `VALUE` parameter.
    InvalidData(String),
    /// A PHP error or warning that Laravel turns into an exception.
    Php(String),
}

impl Error {
    /// Whether PHP would throw a `Sabre\VObject\ParseException` (or its `EofException`).
    pub fn is_parse_exception(&self) -> bool {
        matches!(self, Error::Parse(_) | Error::Eof)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Parse(m) | Error::InvalidData(m) | Error::Php(m) => f.write_str(m),
            Error::Eof => f.write_str("End of document reached prematurely"),
        }
    }
}

impl std::error::Error for Error {}

/// Which kind of document: decides the property classes and the defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    VCard,
    VCalendar,
}

/// `Document::getDocumentType()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentType {
    Unknown,
    ICalendar20,
    VCard21,
    VCard30,
    VCard40,
}

/// A child of a component.
#[derive(Debug, Clone)]
pub enum Node {
    Property(Property),
    Component(Component),
}

impl Node {
    /// The (upper-case) name the node is grouped under.
    pub fn name(&self) -> &[u8] {
        match self {
            Node::Property(p) => p.name(),
            Node::Component(c) => c.name(),
        }
    }
}

impl From<Property> for Node {
    fn from(p: Property) -> Self {
        Node::Property(p)
    }
}

impl From<Component> for Node {
    fn from(c: Component) -> Self {
        Node::Component(c)
    }
}

/// `Sabre\VObject\Component`. Children are kept grouped by name, in the order each name
/// was first added, as sabre's `$children[$name][]` array is.
#[derive(Debug, Clone)]
pub struct Component {
    name: Vec<u8>,
    groups: Vec<(Vec<u8>, Vec<Node>)>,
}

impl Component {
    /// An empty component (sabre's `$defaults = false`).
    pub fn new(name: impl AsRef<[u8]>) -> Self {
        Component {
            name: php::upper(name.as_ref()),
            groups: Vec::new(),
        }
    }

    pub fn name(&self) -> &[u8] {
        &self.name
    }

    /// `$component->add($node)`.
    pub fn add(&mut self, node: impl Into<Node>) {
        let node = node.into();
        match self
            .groups
            .iter_mut()
            .find(|(n, _)| n.as_slice() == node.name())
        {
            Some((_, list)) => list.push(node),
            None => self.groups.push((node.name().to_vec(), vec![node])),
        }
    }

    /// `$component->remove('NAME')`, or `'group.NAME'` / `'group.'` for grouped properties.
    pub fn remove(&mut self, name: &str) {
        let name = php::upper(name.as_bytes());
        let Some(dot) = name.iter().position(|&b| b == b'.') else {
            self.groups.retain(|(n, _)| *n != name);
            return;
        };
        let (group, prop) = (&name[..dot], &name[dot + 1..]);
        for (n, list) in &mut self.groups {
            if !prop.is_empty() && n.as_slice() != prop {
                continue;
            }
            list.retain(|node| match node {
                Node::Property(p) => php::upper(p.group().unwrap_or_default()) != group,
                Node::Component(_) => true,
            });
        }
    }

    /// `$component->NAME = $node`: removes every child with that name, then adds it.
    pub fn set(&mut self, node: impl Into<Node>) {
        let node = node.into();
        let name = node.name().to_vec();
        self.groups.retain(|(n, _)| *n != name);
        self.add(node);
    }

    /// `$component->children()`.
    pub fn children(&self) -> impl Iterator<Item = &Node> {
        self.groups.iter().flat_map(|(_, list)| list.iter())
    }

    /// `$component->select('NAME')` (also `'group.NAME'` and `'group.'`).
    pub fn select(&self, name: &str) -> Vec<&Node> {
        let name = php::upper(name.as_bytes());
        let (group, name) = match name.iter().position(|&b| b == b'.') {
            Some(dot) => (Some(name[..dot].to_vec()), name[dot + 1..].to_vec()),
            None => (None, name),
        };
        let in_group = |node: &Node| match (&group, node) {
            (None, _) => true,
            (Some(g), Node::Property(p)) => php::upper(p.group().unwrap_or_default()) == *g,
            (Some(_), Node::Component(_)) => false,
        };
        self.children()
            .filter(|node| (name.is_empty() || node.name() == name.as_slice()) && in_group(node))
            .filter(|node| !name.is_empty() || matches!(node, Node::Property(_)))
            .collect()
    }

    /// The first property with this name (`$component->NAME`).
    pub fn property(&self, name: &str) -> Option<&Property> {
        self.properties()
            .find(|p| p.name().eq_ignore_ascii_case(name.as_bytes()))
    }

    pub fn properties(&self) -> impl Iterator<Item = &Property> {
        self.children().filter_map(|n| match n {
            Node::Property(p) => Some(p),
            Node::Component(_) => None,
        })
    }

    pub fn components(&self) -> impl Iterator<Item = &Component> {
        self.children().filter_map(|n| match n {
            Node::Component(c) => Some(c),
            Node::Property(_) => None,
        })
    }

    pub fn properties_mut(&mut self) -> impl Iterator<Item = &mut Property> {
        self.groups
            .iter_mut()
            .flat_map(|(_, l)| l.iter_mut())
            .filter_map(|n| match n {
                Node::Property(p) => Some(p),
                Node::Component(_) => None,
            })
    }

    pub fn components_mut(&mut self) -> impl Iterator<Item = &mut Component> {
        self.groups
            .iter_mut()
            .flat_map(|(_, l)| l.iter_mut())
            .filter_map(|n| match n {
                Node::Component(c) => Some(c),
                Node::Property(_) => None,
            })
    }

    /// `$component->serialize()`; `doc` is the document the component belongs to.
    pub fn serialize(&self, doc: &Document) -> Vec<u8> {
        let mut out = Vec::new();
        self.write(doc.document_type(), &mut out);
        out
    }

    fn write(&self, doc_type: DocumentType, out: &mut Vec<u8>) {
        out.extend_from_slice(b"BEGIN:");
        out.extend_from_slice(&self.name);
        out.extend_from_slice(b"\r\n");
        let mut children: Vec<&Node> = self.children().collect();
        // The stable sort keeps each category in children() order, as sabre's scores do.
        children.sort_by_key(|node| match node {
            Node::Property(p) if p.name() == b"VERSION" => 1,
            Node::Property(_) => 2,
            Node::Component(c) if c.name == b"VTIMEZONE" => 3,
            Node::Component(_) => 4,
        });
        for child in children {
            match child {
                Node::Property(p) => p.write(doc_type, out),
                Node::Component(c) => c.write(doc_type, out),
            }
        }
        out.extend_from_slice(b"END:");
        out.extend_from_slice(&self.name);
        out.extend_from_slice(b"\r\n");
    }
}

/// `Sabre\VObject\Component\VCard` or `VCalendar`: the root component and its kind.
#[derive(Debug, Clone)]
pub struct Document {
    kind: Kind,
    root: Component,
    /// `VCard::$version`, cached the first time it is known.
    version: Cell<Option<DocumentType>>,
}

impl Document {
    /// An empty document, as the parser creates it (no defaults).
    pub fn empty(kind: Kind) -> Self {
        let name = match kind {
            Kind::VCard => "VCARD",
            Kind::VCalendar => "VCALENDAR",
        };
        Document {
            kind,
            root: Component::new(name),
            version: Cell::new(None),
        }
    }

    /// `new VCard([...])`: VERSION 4.0, PRODID and a random UID, where each entry of
    /// `children` replaces the default with the same key or is added after them.
    pub fn vcard(children: &[(&str, &str)]) -> Self {
        let uid = format!("sabre-vobject-{}", uuid::Uuid::new_v4());
        Self::with_defaults(
            Kind::VCard,
            &[("VERSION", "4.0"), ("PRODID", PRODID), ("UID", &uid)],
            children,
        )
    }

    /// `new VCalendar([...])`: VERSION 2.0, PRODID and CALSCALE GREGORIAN.
    pub fn vcalendar(children: &[(&str, &str)]) -> Self {
        Self::with_defaults(
            Kind::VCalendar,
            &[
                ("VERSION", "2.0"),
                ("PRODID", PRODID),
                ("CALSCALE", "GREGORIAN"),
            ],
            children,
        )
    }

    fn with_defaults(kind: Kind, defaults: &[(&str, &str)], children: &[(&str, &str)]) -> Self {
        let mut doc = Document::empty(kind);
        let mut list: Vec<(&str, &str)> = defaults.to_vec();
        for &(key, value) in children {
            match list.iter_mut().find(|(k, _)| *k == key) {
                Some(entry) => entry.1 = value,
                None => list.push((key, value)),
            }
        }
        for (key, value) in list {
            let node = doc.create(key, value);
            doc.root.add(node);
        }
        doc
    }

    /// `$document->create($name, $value)`: a component when the name is one, else a property.
    fn create(&self, name: &str, value: &str) -> Node {
        let is_component = self.kind == Kind::VCalendar
            && matches!(
                php::upper(name.as_bytes()).as_slice(),
                b"VCALENDAR"
                    | b"VALARM"
                    | b"VEVENT"
                    | b"VFREEBUSY"
                    | b"VAVAILABILITY"
                    | b"AVAILABLE"
                    | b"VJOURNAL"
                    | b"VTIMEZONE"
                    | b"VTODO"
            );
        if is_component {
            Node::Component(self.create_component(name, &[]))
        } else {
            Node::Property(self.create_property(name, &[value]))
        }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn root(&self) -> &Component {
        &self.root
    }

    pub fn root_mut(&mut self) -> &mut Component {
        &mut self.root
    }

    /// `getDocumentType()`.
    pub fn document_type(&self) -> DocumentType {
        if self.kind == Kind::VCalendar {
            return DocumentType::ICalendar20;
        }
        if let Some(cached) = self.version.get() {
            return cached;
        }
        let version = self
            .root
            .groups
            .iter()
            .find(|(n, _)| n.as_slice() == b"VERSION")
            .and_then(|(_, list)| list.first())
            .map(|node| match node {
                Node::Property(p) => p.value_string(),
                Node::Component(_) => Vec::new(),
            });
        let doc_type = match version.as_deref() {
            Some(b"2.1") => DocumentType::VCard21,
            Some(b"3.0") => DocumentType::VCard30,
            Some(b"4.0") => DocumentType::VCard40,
            _ => return DocumentType::Unknown,
        };
        self.version.set(Some(doc_type));
        doc_type
    }

    /// `$document->createComponent($name, $children)` with defaults: VEVENT, VTODO and
    /// VJOURNAL get a random UID and the current DTSTAMP first.
    pub fn create_component(&self, name: &str, children: &[(&str, &str)]) -> Component {
        let mut component = Component::new(name);
        let mut list: Vec<(String, String)> = Vec::new();
        if matches!(
            component.name.as_slice(),
            b"VEVENT" | b"VTODO" | b"VJOURNAL"
        ) {
            list.push((
                "UID".into(),
                format!("sabre-vobject-{}", uuid::Uuid::new_v4()),
            ));
            list.push(("DTSTAMP".into(), php::utc_now_ical()));
        }
        for &(key, value) in children {
            match list.iter_mut().find(|(k, _)| k == key) {
                Some(entry) => entry.1 = value.to_string(),
                None => list.push((key.to_string(), value.to_string())),
            }
        }
        for (key, value) in list {
            component.add(self.create(&key, &value));
        }
        component
    }

    /// `$document->createProperty($name, $value)` for a text value; pass several parts for
    /// a structured value such as `N`. A `group.` prefix sets the property group.
    pub fn create_property<S: AsRef<[u8]>>(&self, name: &str, parts: &[S]) -> Property {
        let (group, name) = Self::split_name(name);
        let class = property::class_for_name(self, &name);
        Property::with_value(
            group,
            name,
            class,
            parts.iter().map(|p| p.as_ref().to_vec()).collect(),
        )
    }

    /// `$component->add($name, $value, $parameters)`'s `createProperty`: a `VALUE`
    /// parameter picks the value class, and fails as sabre does when it is unknown.
    pub fn create_property_with<S: AsRef<[u8]>>(
        &self,
        name: &str,
        parts: &[S],
        parameters: &[(&str, &[&str])],
    ) -> Result<Property, Error> {
        let (group, name) = Self::split_name(name);
        let class = match parameters.iter().find(|(k, _)| *k == "VALUE") {
            Some((_, [value])) => property::class_for_value(self.kind, value.as_bytes())
                .ok_or_else(|| {
                    Error::InvalidData(format!(
                        "Unsupported VALUE parameter for {} property. You supplied \"{value}\"",
                        String::from_utf8_lossy(&name)
                    ))
                })?,
            Some(_) => {
                return Err(Error::Php(
                    "strtoupper(): Argument #1 ($string) must be of type string, array given"
                        .into(),
                ));
            }
            None => property::class_for_name(self, &name),
        };
        let mut prop = Property::with_value(
            group,
            name,
            class,
            parts.iter().map(|p| p.as_ref().to_vec()).collect(),
        );
        for (key, values) in parameters {
            if values.is_empty() && prop.parameter(key).is_none() {
                prop.set_parameter(key, Vec::new());
            }
            for value in *values {
                prop.add_parameter(Some(key.as_bytes()), Some(value.as_bytes().to_vec()));
            }
        }
        Ok(prop)
    }

    /// `createProperty`'s `group.NAME` split: the group keeps its case, the name is upper-cased.
    fn split_name(name: &str) -> (Option<Vec<u8>>, Vec<u8>) {
        match name.find('.') {
            Some(dot) => (
                Some(name.as_bytes()[..dot].to_vec()),
                php::upper(&name.as_bytes()[dot + 1..]),
            ),
            None => (None, php::upper(name.as_bytes())),
        }
    }

    /// `$document->serialize()`.
    pub fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.root.write(self.document_type(), &mut out);
        out
    }
}

impl Deref for Document {
    type Target = Component;

    fn deref(&self) -> &Component {
        &self.root
    }
}

impl DerefMut for Document {
    fn deref_mut(&mut self) -> &mut Component {
        &mut self.root
    }
}
