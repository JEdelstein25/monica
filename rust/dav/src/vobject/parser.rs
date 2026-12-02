//! `Sabre\VObject\Parser\MimeDir` with `OPTION_FORGIVING | OPTION_IGNORE_INVALID_LINES`.

use super::php::{self, upper};
use super::property::{self, Parameter, Property};
use super::{Component, Document, Error, Kind, Node};

/// `Reader::read($data, Reader::OPTION_FORGIVING + Reader::OPTION_IGNORE_INVALID_LINES)`:
/// the first document in `input`.
pub fn read(input: &[u8]) -> Result<Document, Error> {
    Parser::new(input).parse()
}

/// `new Splitter\VCard($input, Reader::OPTION_FORGIVING + Reader::OPTION_IGNORE_INVALID_LINES)`:
/// the vCards of a file, one at a time.
pub struct Splitter<'a> {
    parser: Parser<'a>,
}

impl<'a> Splitter<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        Splitter {
            parser: Parser::new(input),
        }
    }

    /// `getNext()`: the next vCard, or `None` at the end of the input. Like sabre, input
    /// that ends inside a component also ends the iteration.
    pub fn next_vcard(&mut self) -> Result<Option<Document>, Error> {
        match self.parser.parse() {
            Ok(doc) if doc.kind() == Kind::VCard => Ok(Some(doc)),
            Ok(_) => Err(Error::Parse(
                "The supplied input contained non-VCARD data.".into(),
            )),
            Err(Error::Eof) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

/// A parameter value while a line is read: `null`, a string, or an array.
enum ParamValue {
    Null,
    One(Vec<u8>),
    Many(Vec<Vec<u8>>),
}

struct Parser<'a> {
    /// The input split as `fgets` reads it: on "\n" only.
    lines: Vec<&'a [u8]>,
    pos: usize,
    /// `$lineBuffer`: the line read ahead while looking for folded lines.
    buffer: Option<Vec<u8>>,
    /// `$rawLine`: the current line with its folds kept as "\n ".
    raw_line: Vec<u8>,
}

impl<'a> Parser<'a> {
    fn new(input: &'a [u8]) -> Self {
        Parser {
            lines: input.split(|&b| b == b'\n').collect(),
            pos: 0,
            buffer: None,
            raw_line: Vec::new(),
        }
    }

    fn next_raw(&mut self) -> Option<&'a [u8]> {
        let line = self.lines.get(self.pos)?;
        self.pos += 1;
        Some(php::rtrim_crlf(line))
    }

    /// `readLine()`: the next non-empty line, unfolded.
    fn read_line(&mut self) -> Result<Vec<u8>, Error> {
        let raw = match self.buffer.take() {
            Some(raw) => raw,
            None => loop {
                match self.next_raw() {
                    None => return Err(Error::Eof),
                    Some([]) => continue,
                    Some(l) => break l.to_vec(),
                }
            },
        };
        let mut line = raw.clone();
        let mut raw_line = raw;
        loop {
            let next = self.next_raw().unwrap_or_default();
            // `if (!$nextLine) break;` also stops at a line that is just "0".
            if next.is_empty() || next == b"0" {
                break;
            }
            if next[0] == b'\t' || next[0] == b' ' {
                line.extend_from_slice(&next[1..]);
                raw_line.extend_from_slice(b"\n ");
                raw_line.extend_from_slice(&next[1..]);
            } else {
                self.buffer = Some(next.to_vec());
                break;
            }
        }
        self.raw_line = raw_line;
        Ok(line)
    }

    /// `parseDocument()`.
    fn parse(&mut self) -> Result<Document, Error> {
        let mut line = self.read_line()?;
        if line.starts_with(b"\xef\xbb\xbf") {
            line.drain(..3);
        }
        let kind = match upper(&line).as_slice() {
            b"BEGIN:VCALENDAR" => Kind::VCalendar,
            b"BEGIN:VCARD" => Kind::VCard,
            _ => {
                return Err(Error::Parse(
                    "This parser only supports VCARD and VCALENDAR files".into(),
                ));
            }
        };
        let mut doc = Document::empty(kind);
        let line = loop {
            let line = match self.read_line() {
                Ok(line) => line,
                Err(Error::Eof) => [b"END:", doc.root().name()].concat(),
                Err(e) => return Err(e),
            };
            if is_end(&line) {
                break line;
            }
            if let Some(node) = self.parse_line(&line, &doc)? {
                doc.root_mut().add(node);
            }
        };
        let name = upper(&line[4..]);
        if name != doc.root().name() {
            return Err(Error::Parse(format!(
                "Invalid MimeDir file. expected: \"END:{}\" got: \"END:{}\"",
                String::from_utf8_lossy(doc.root().name()),
                String::from_utf8_lossy(&name)
            )));
        }
        Ok(doc)
    }

    /// `parseLine()`: a component with everything up to its END, or a property.
    fn parse_line(&mut self, line: &[u8], doc: &Document) -> Result<Option<Node>, Error> {
        if line.len() >= 6 && upper(&line[..6]) == b"BEGIN:" {
            if &line[6..] == doc.root().name() {
                return Err(Error::Parse(format!(
                    "Invalid MimeDir file. Unexpected component: \"{}\"",
                    String::from_utf8_lossy(line)
                )));
            }
            let mut component = Component::new(&line[6..]);
            let line = loop {
                let line = self.read_line()?;
                if is_end(&line) {
                    break line;
                }
                if let Some(node) = self.parse_line(&line, doc)? {
                    component.add(node);
                }
            };
            if upper(&line[4..]) != component.name() {
                return Err(Error::Parse("Invalid MimeDir file. Unexpected END".into()));
            }
            return Ok(Some(Node::Component(component)));
        }
        Ok(self.read_property(line, doc)?.map(Node::Property))
    }

    /// `readProperty()`.
    fn read_property(&mut self, line: &[u8], doc: &Document) -> Result<Option<Property>, Error> {
        let (name, params, value) = match tokenize(line)? {
            Some(t) => t,
            None => return Ok(None),
        };

        let (group, name) = match name.iter().position(|&b| b == b'.') {
            Some(dot) => (Some(name[..dot].to_vec()), upper(&name[dot + 1..])),
            None => (None, name),
        };
        let value_param = params.iter().find(|(n, _)| n.as_slice() == b"VALUE");
        let class = match value_param.map(|(_, v)| v) {
            Some(ParamValue::One(v)) => {
                property::class_for_value(doc.kind(), v).ok_or_else(|| {
                    Error::InvalidData(format!(
                        "Unsupported VALUE parameter for {} property. You supplied \"{}\"",
                        String::from_utf8_lossy(&name),
                        String::from_utf8_lossy(v)
                    ))
                })?
            }
            Some(ParamValue::Many(_)) => {
                return Err(Error::Php(
                    "strtoupper(): Argument #1 ($string) must be of type string, array given"
                        .into(),
                ));
            }
            _ => property::class_for_name(doc, &name),
        };

        let mut prop = Property::empty(group, name, class);
        let mut nameless = Vec::new();
        for (pname, pvalue) in params {
            match pvalue {
                ParamValue::Null => nameless.push(pname),
                ParamValue::One(v) => prop.put_parameter(Parameter::new(&pname, vec![v])),
                ParamValue::Many(vs) => prop.put_parameter(Parameter::new(&pname, vs)),
            }
        }
        for pname in nameless {
            prop.add_parameter(None, Some(pname));
        }

        let quoted_printable = prop
            .parameter("ENCODING")
            .is_some_and(|p| upper(&p.value_string()) == b"QUOTED-PRINTABLE");
        if quoted_printable {
            let raw = self.quoted_printable_value()?;
            prop.set_quoted_printable(&raw)?;
            return Ok(Some(prop));
        }

        let mut value = value;
        if doc.document_type() == super::DocumentType::VCard21
            && let Some(charset) = prop.parameter("CHARSET")
        {
            match php::upper(&charset.value_string()).as_slice() {
                b"UTF-8" => {}
                b"WINDOWS-1252" => value = php::to_utf8(&value, true),
                b"ISO-8859-1" => value = php::to_utf8(&value, false),
                _ => {
                    return Err(Error::Parse(format!(
                        "Unsupported CHARSET: {}",
                        String::from_utf8_lossy(&charset.value_string())
                    )));
                }
            }
        }
        prop.set_raw(&value)?;
        Ok(Some(prop))
    }

    /// `extractQuotedPrintableValue()`: everything after the first colon of the raw line,
    /// plus the following lines while the value ends in a soft line break.
    fn quoted_printable_value(&mut self) -> Result<Vec<u8>, Error> {
        let Some(colon) = self
            .raw_line
            .iter()
            .position(|&b| b == b':')
            .filter(|&c| c > 0)
        else {
            return Err(Error::Php("Undefined array key 1".into()));
        };
        let mut value = php::replace(&self.raw_line[colon + 1..], b"\n ", b"\n");
        while value.last() == Some(&b'=')
            && self
                .buffer
                .as_deref()
                .is_some_and(|b| !b.is_empty() && b != b"0")
        {
            self.read_line()?;
            value.push(b'\n');
            value.extend_from_slice(&self.raw_line);
        }
        Ok(value)
    }
}

fn is_end(line: &[u8]) -> bool {
    line.len() >= 4 && upper(&line[..4]) == b"END:"
}

type Tokens = (Vec<u8>, Vec<(Vec<u8>, ParamValue)>, Vec<u8>);

/// The `preg_match_all` in `readProperty()`, run the way PCRE scans: at each position the
/// first alternative that matches wins, and scanning resumes after the match.
///
/// ```text
/// ^(?P<name> [A-Z0-9\-\._\\/]+ ) (?=[;:])
/// | (?<=:)(?P<propValue> .+)$
/// | ;(?P<paramName> [A-Z0-9\-]+) (?=[=;:])
/// | (=|,)(?P<paramValue> (?: [^";:,]*) | "(?: [^"]+)" ) (?=[;:,])
/// ```
fn tokenize(line: &[u8]) -> Result<Option<Tokens>, Error> {
    let n = line.len();
    let name_char = |b: u8| b.is_ascii_alphanumeric() || b"-._\\/".contains(&b);
    let param_char = |b: u8| b.is_ascii_alphanumeric() || b == b'-';

    let mut name: Option<Vec<u8>> = None;
    let mut params: Vec<(Vec<u8>, ParamValue)> = Vec::new();
    let mut last: Option<usize> = None;
    let mut value: Option<Vec<u8>> = None;

    let mut p = 0;
    while p < n {
        if p == 0 {
            let run = line.iter().take_while(|&&b| name_char(b)).count();
            if run > 0 && matches!(line.get(run), Some(b';' | b':')) {
                let token = &line[..run];
                if token == b"0" {
                    return Err(Error::Php("This code should not be reachable".into()));
                }
                name = Some(upper(token));
                p = run;
                continue;
            }
        }
        if p > 0 && line[p - 1] == b':' {
            value = Some(line[p..].to_vec());
            break;
        }
        if line[p] == b';' {
            let run = line[p + 1..].iter().take_while(|&&b| param_char(b)).count();
            if run > 0 && matches!(line.get(p + 1 + run), Some(b'=' | b';' | b':')) {
                let pname = upper(&line[p + 1..p + 1 + run]);
                let idx = match params.iter().position(|(k, _)| *k == pname) {
                    Some(i) => i,
                    None => {
                        params.push((pname, ParamValue::Null));
                        params.len() - 1
                    }
                };
                last = Some(idx);
                p += 1 + run;
                continue;
            }
        }
        if line[p] == b'=' || line[p] == b',' {
            let run = line[p + 1..]
                .iter()
                .take_while(|&&b| !b"\";:,".contains(&b))
                .count();
            let mut token = None;
            if matches!(line.get(p + 1 + run), Some(b';' | b':' | b',')) {
                token = Some((line[p + 1..p + 1 + run].to_vec(), p + 1 + run));
            } else if line.get(p + 1) == Some(&b'"') {
                let close = line[p + 2..]
                    .iter()
                    .position(|&b| b == b'"')
                    .map(|i| p + 2 + i);
                if let Some(close) = close.filter(|&c| c > p + 2)
                    && matches!(line.get(close + 1), Some(b';' | b':' | b','))
                {
                    token = Some((line[p + 2..close].to_vec(), close + 1));
                }
            }
            if let Some((raw, end)) = token {
                if let Some(idx) = last {
                    let v = php::unescape_param(&raw);
                    let slot = &mut params[idx].1;
                    *slot = match std::mem::replace(slot, ParamValue::Null) {
                        ParamValue::Null => ParamValue::One(v),
                        ParamValue::Many(mut vs) => {
                            vs.push(v);
                            ParamValue::Many(vs)
                        }
                        ParamValue::One(old) if old == v => ParamValue::One(old),
                        ParamValue::One(old) => ParamValue::Many(vec![old, v]),
                    };
                }
                p = end;
                continue;
            }
        }
        p += 1;
    }

    match name {
        Some(name) => Ok(Some((name, params, value.unwrap_or_default()))),
        None => Ok(None),
    }
}
