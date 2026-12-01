//! Request bodies and multistatus parsing, byte for byte as PHP's DOMDocument and sabre/xml
//! produce and read them.

use indexmap::IndexMap;
use roxmltree::Node;

use super::DavError;

pub const NS_DAV: &str = "DAV:";
pub const NS_CARDDAV: &str = "urn:ietf:params:xml:ns:carddav";
const NS_SABRE: &str = "http://sabredav.org/ns";

/// A property value as sabre/xml deserializes it: text, a list of child elements, or the
/// child element names of a `{DAV:}resourcetype`. An empty element is `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Elements(Vec<Element>),
    ResourceType(Vec<String>),
}

/// A child element, with its name and attribute names in clark notation (`{DAV:}href`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub value: Option<Value>,
    pub attributes: IndexMap<String, String>,
}

impl Value {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The child elements, or none when the value is not a list of elements.
    pub fn elements(&self) -> &[Element] {
        match self {
            Value::Elements(elements) => elements,
            _ => &[],
        }
    }
}

/// Properties by clark name, in document order.
pub type Properties = IndexMap<String, Option<Value>>;

/// One `{DAV:}response` of a multistatus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResourceResponse {
    /// Properties by the status code of their propstat, such as `"200"` or `"404"`.
    pub properties: IndexMap<String, Properties>,
    /// The response's own status code, `"200"` when it has none.
    pub status: String,
}

/// A parsed `{DAV:}multistatus`: responses by href, and the sync token PHP stored under the
/// `synctoken` key of the same array.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MultiStatus {
    pub responses: IndexMap<String, ResourceResponse>,
    pub sync_token: Option<String>,
}

/// A property to request, in clark notation, with an optional value and attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prop {
    pub name: String,
    pub value: Option<String>,
    pub attributes: Vec<(String, String)>,
}

impl Prop {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: None,
            attributes: Vec::new(),
        }
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn attribute(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.push((name.into(), value.into()));
        self
    }
}

impl From<&str> for Prop {
    fn from(name: &str) -> Self {
        Self::new(name)
    }
}

impl From<String> for Prop {
    fn from(name: String) -> Self {
        Self::new(name)
    }
}

/// Parse a multistatus body as `DavClient::parseMultiStatus` does with sabre/xml.
pub fn parse_multistatus(body: &str) -> Result<MultiStatus, DavError> {
    let document = roxmltree::Document::parse(body)
        .map_err(|error| DavError::InvalidXml(error.to_string()))?;
    let root = document.root_element();
    if clark(root) != "{DAV:}multistatus" {
        return Err(DavError::InvalidXml(format!(
            "expected {{DAV:}}multistatus, found {}",
            clark(root)
        )));
    }

    let mut result = MultiStatus::default();
    for child in child_elements(root) {
        match clark(child).as_str() {
            "{DAV:}response" => {
                let (href, response) = parse_response(child);
                result.responses.insert(href, response);
            }
            "{DAV:}sync-token" => {
                result.sync_token = parse_value(child)
                    .and_then(|value| value.as_text().map(str::to_owned))
                    .filter(|token| !token.is_empty());
            }
            _ => {}
        }
    }

    Ok(result)
}

fn parse_response(node: Node) -> (String, ResourceResponse) {
    let mut href = String::new();
    let mut properties = IndexMap::new();
    let mut status = None;

    for child in child_elements(node) {
        match clark(child).as_str() {
            "{DAV:}href" => href = text(child).unwrap_or_default(),
            "{DAV:}status" => status = text(child).as_deref().and_then(status_code),
            "{DAV:}propstat" => {
                let mut code = None;
                let mut props = Properties::new();
                for element in child_elements(child) {
                    match clark(element).as_str() {
                        "{DAV:}status" => code = text(element).as_deref().and_then(status_code),
                        "{DAV:}prop" => {
                            props = child_elements(element)
                                .map(|prop| (clark(prop), parse_value(prop)))
                                .collect();
                        }
                        _ => {}
                    }
                }
                // sabre drops a propstat without properties.
                if let Some(code) = code
                    && !props.is_empty()
                {
                    properties.insert(code, props);
                }
            }
            _ => {}
        }
    }

    let status = status.unwrap_or_else(|| "200".to_owned());
    (href, ResourceResponse { properties, status })
}

/// `HTTP/1.1 404 Not Found` becomes `404`, as PHP's `explode(' ', $status, 3)[1]`.
fn status_code(status: &str) -> Option<String> {
    status.split(' ').nth(1).map(str::to_owned)
}

fn parse_value(node: Node) -> Option<Value> {
    if clark(node) == "{DAV:}resourcetype" {
        let types: Vec<String> = child_elements(node).map(clark).collect();
        return (!types.is_empty()).then_some(Value::ResourceType(types));
    }

    let children: Vec<Element> = child_elements(node)
        .map(|child| Element {
            name: clark(child),
            value: parse_value(child),
            attributes: child
                .attributes()
                .map(|attribute| {
                    let name = match attribute.namespace() {
                        Some(namespace) => format!("{{{namespace}}}{}", attribute.name()),
                        None => attribute.name().to_owned(),
                    };
                    (name, attribute.value().to_owned())
                })
                .collect(),
        })
        .collect();
    if !children.is_empty() {
        return Some(Value::Elements(children));
    }

    // XMLReader reports whitespace-only text as whitespace, which sabre skips.
    text(node)
        .filter(|text| !text.trim().is_empty())
        .map(Value::Text)
}

fn text(node: Node) -> Option<String> {
    let text: String = node.children().filter_map(|child| child.text()).collect();
    (!text.is_empty()).then_some(text)
}

fn child_elements<'a, 'input>(node: Node<'a, 'input>) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(Node::is_element)
}

fn clark(node: Node) -> String {
    let name = node.tag_name();
    format!("{{{}}}{}", name.namespace().unwrap_or(""), name.name())
}

/// Split `{namespace}name` into its namespace and local name.
fn split_clark(name: &str) -> (&str, &str) {
    name.strip_prefix('{')
        .and_then(|rest| rest.split_once('}'))
        .unwrap_or(("", name))
}

/// A request body as PHP's `DOMDocument::saveXML` writes it: the root declares `d` (and `card`
/// for CardDAV reports), and `children` holds the root's children.
pub(crate) fn dom_document(root: &str, carddav: bool, children: &str) -> String {
    let declarations = if carddav {
        format!(r#"xmlns:card="{NS_CARDDAV}" xmlns:d="{NS_DAV}""#)
    } else {
        format!(r#"xmlns:d="{NS_DAV}""#)
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<{root} {declarations}>{children}</{root}>\n"
    )
}

/// `<name>value</name>`, or `<name/>` without a value, as `DOMDocument::createElement` makes it.
pub(crate) fn dom_element(name: &str, value: &str) -> String {
    if value.is_empty() {
        format!("<{name}/>")
    } else {
        format!("<{name}>{}</{name}>", escape(value, false))
    }
}

/// The `<d:prop>` element of a request, as `DavClient::fetchProperties` fills it.
pub(crate) fn dom_prop(properties: &[Prop], carddav: bool) -> String {
    if properties.is_empty() {
        return "<d:prop/>".to_owned();
    }

    let mut xml = String::from("<d:prop>");
    for property in properties {
        let (namespace, local) = split_clark(&property.name);
        let prefix = match namespace {
            NS_DAV => Some("d"),
            NS_CARDDAV if carddav => Some("card"),
            _ => None,
        };
        match prefix {
            Some(prefix) => xml.push_str(&format!("<{prefix}:{local}")),
            None => xml.push_str(&format!(
                r#"<x:{local} xmlns:x="{}""#,
                escape_attribute(namespace)
            )),
        }
        for (name, value) in &property.attributes {
            xml.push_str(&format!(r#" {name}="{}""#, escape_attribute(value)));
        }
        match property.value.as_deref().filter(|value| !value.is_empty()) {
            Some(value) => {
                let name = prefix.map_or_else(
                    || format!("x:{local}"),
                    |prefix| format!("{prefix}:{local}"),
                );
                xml.push_str(&format!(">{}</{name}>", escape(value, false)));
            }
            None => xml.push_str("/>"),
        }
    }
    xml.push_str("</d:prop>");
    xml
}

/// A `{DAV:}propertyupdate` body as sabre/xml's indented writer serializes `PropPatch`: one
/// `d:set` (or `d:remove` for `None`) per property.
pub(crate) fn proppatch_body(properties: &[(&str, Option<&str>)]) -> String {
    let mut xml = format!(
        "<?xml version=\"1.0\"?>\n<d:propertyupdate xmlns:d=\"{NS_DAV}\" xmlns:s=\"{NS_SABRE}\">\n"
    );
    let mut adhoc: Vec<&str> = Vec::new();

    for (name, value) in properties {
        let action = if value.is_some() { "set" } else { "remove" };
        let (namespace, local) = split_clark(name);
        let (qualified, declaration) = match namespace {
            NS_DAV => (format!("d:{local}"), String::new()),
            NS_SABRE => (format!("s:{local}"), String::new()),
            "" => (local.to_owned(), r#" xmlns="""#.to_owned()),
            _ => {
                let index = match adhoc.iter().position(|known| *known == namespace) {
                    Some(index) => index,
                    None => {
                        adhoc.push(namespace);
                        adhoc.len() - 1
                    }
                };
                let prefix = format!("x{}", index + 1);
                let declaration = format!(r#" xmlns:{prefix}="{}""#, escape_attribute(namespace));
                (format!("{prefix}:{local}"), declaration)
            }
        };
        let element = match value {
            Some(value) => format!(
                "<{qualified}{declaration}>{}</{qualified}>",
                escape(value, true)
            ),
            None => format!("<{qualified}{declaration}/>"),
        };
        xml.push_str(&format!(
            " <d:{action}>\n  <d:prop>\n   {element}\n  </d:prop>\n </d:{action}>\n"
        ));
    }

    xml.push_str("</d:propertyupdate>\n");
    xml
}

/// Escape text content. libxml's XMLWriter also escapes double quotes; DOMDocument does not.
fn escape(text: &str, quotes: bool) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '\r' => escaped.push_str("&#13;"),
            '"' if quotes => escaped.push_str("&quot;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

fn escape_attribute(text: &str) -> String {
    escape(text, true)
        .replace('\n', "&#10;")
        .replace('\t', "&#9;")
}
