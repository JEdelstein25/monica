//! Properties, parameters and the value classes of sabre/vobject (`Property\*`).

use super::php;
use super::{Document, DocumentType, Error, Kind};

/// The sabre property class, which decides how a value is read and written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    Text,
    FlatText,
    Unknown,
    Uri,
    Binary,
    /// vCard DATE, DATE-TIME and DATE-AND-OR-TIME: the value is kept as is.
    DateAndOrTime,
    LanguageTag,
    Boolean,
    Float,
    Integer,
    TimeStamp,
    Time,
    UtcOffset,
    CalAddress,
    PhoneNumber,
    /// iCalendar DATE and DATE-TIME: comma-separated, kept as is.
    DateTime,
    Duration,
    Period,
    Recur,
}

impl Class {
    /// Whether the class extends `Property\Text` (including `Uri`).
    fn is_text(self) -> bool {
        matches!(
            self,
            Class::Text
                | Class::FlatText
                | Class::Unknown
                | Class::Uri
                | Class::TimeStamp
                | Class::Time
                | Class::UtcOffset
                | Class::CalAddress
                | Class::PhoneNumber
        )
    }
}

/// `$valueMap[strtoupper($VALUE)]`.
pub(crate) fn class_for_value(kind: Kind, value: &[u8]) -> Option<Class> {
    let class = match (kind, php::upper(value).as_slice()) {
        (_, b"BINARY") => Class::Binary,
        (_, b"BOOLEAN") => Class::Boolean,
        (_, b"FLOAT") => Class::Float,
        (_, b"INTEGER") => Class::Integer,
        (_, b"TEXT") => Class::Text,
        (_, b"TIME") => Class::Time,
        (_, b"UNKNOWN") => Class::Unknown,
        (_, b"URI") => Class::Uri,
        (_, b"UTC-OFFSET") => Class::UtcOffset,
        (Kind::VCard, b"CONTENT-ID") => Class::FlatText,
        (Kind::VCard, b"DATE" | b"DATE-TIME" | b"DATE-AND-OR-TIME") => Class::DateAndOrTime,
        (Kind::VCard, b"LANGUAGE-TAG") => Class::LanguageTag,
        (Kind::VCard, b"PHONE-NUMBER") => Class::PhoneNumber,
        (Kind::VCard, b"TIMESTAMP") => Class::TimeStamp,
        (Kind::VCard, b"URL") => Class::Uri,
        (Kind::VCalendar, b"CAL-ADDRESS") => Class::CalAddress,
        (Kind::VCalendar, b"DATE" | b"DATE-TIME") => Class::DateTime,
        (Kind::VCalendar, b"DURATION") => Class::Duration,
        (Kind::VCalendar, b"PERIOD") => Class::Period,
        (Kind::VCalendar, b"RECUR") => Class::Recur,
        _ => return None,
    };
    Some(class)
}

/// `getClassNameForPropertyName($name)`, including vCard 4's Binary to Uri switch.
pub(crate) fn class_for_name(doc: &Document, name: &[u8]) -> Class {
    let class = match doc.kind() {
        Kind::VCard => match name {
            b"N" | b"ADR" | b"ORG" | b"TZ" | b"CATEGORIES" | b"NICKNAME" | b"CLIENTPIDMAP"
            | b"GENDER" => Class::Text,
            b"FN" | b"LABEL" | b"TEL" | b"EMAIL" | b"MAILER" | b"GEO" | b"TITLE" | b"ROLE"
            | b"NOTE" | b"SOUND" | b"UID" | b"VERSION" | b"KEY" | b"SORT-STRING" | b"PRODID"
            | b"CLASS" | b"XML" | b"KIND" | b"BIRTHPLACE" | b"DEATHPLACE" | b"EXPERTISE"
            | b"HOBBY" | b"INTEREST" | b"ORG-DIRECTORY" => Class::FlatText,
            b"PHOTO" | b"LOGO" => Class::Binary,
            b"BDAY" | b"ANNIVERSARY" | b"DEATHDATE" => Class::DateAndOrTime,
            b"REV" => Class::TimeStamp,
            b"URL" | b"FBURL" | b"CAPURI" | b"CALURI" | b"CALADRURI" | b"IMPP" | b"SOURCE"
            | b"MEMBER" | b"RELATED" => Class::Uri,
            b"LANG" => Class::LanguageTag,
            _ => Class::Unknown,
        },
        Kind::VCalendar => match name {
            b"CALSCALE" | b"METHOD" | b"PRODID" | b"VERSION" | b"CLASS" | b"COMMENT"
            | b"DESCRIPTION" | b"LOCATION" | b"STATUS" | b"SUMMARY" | b"TRANSP" | b"TZID"
            | b"TZNAME" | b"CONTACT" | b"RELATED-TO" | b"UID" | b"ACTION" => Class::FlatText,
            b"ATTACH" | b"TZURL" | b"URL" => Class::Uri,
            b"CATEGORIES" | b"RESOURCES" | b"REQUEST-STATUS" | b"ALARM-AGENT" | b"PROXIMITY"
            | b"BUSYTYPE" => Class::Text,
            b"GEO" => Class::Float,
            b"PERCENT-COMPLETE" | b"PRIORITY" | b"REPEAT" | b"SEQUENCE" => Class::Integer,
            b"COMPLETED" | b"DTEND" | b"DUE" | b"DTSTART" | b"RECURRENCE-ID" | b"EXDATE"
            | b"RDATE" | b"CREATED" | b"DTSTAMP" | b"LAST-MODIFIED" | b"ACKNOWLEDGED" => {
                Class::DateTime
            }
            b"DURATION" | b"TRIGGER" => Class::Duration,
            b"FREEBUSY" => Class::Period,
            b"TZOFFSETFROM" | b"TZOFFSETTO" => Class::UtcOffset,
            b"ATTENDEE" | b"ORGANIZER" => Class::CalAddress,
            b"RRULE" | b"EXRULE" => Class::Recur,
            b"DEFAULT-ALARM" => Class::Boolean,
            _ => Class::Unknown,
        },
    };
    if class == Class::Binary && doc.document_type() == DocumentType::VCard40 {
        return Class::Uri;
    }
    class
}

/// A property value, in the form sabre keeps it for the property's class.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Text parts (unescaped), or a value kept as given.
    Parts(Vec<Vec<u8>>),
    /// Decoded `Binary` data.
    Binary(Vec<u8>),
    Boolean(bool),
    Floats(Vec<f64>),
    Integer(i64),
    /// `RRULE` parts: upper-case names and their values.
    Recur(RecurParts),
}

/// `RRULE` parts: each upper-case name with its values.
pub type RecurParts = Vec<(Vec<u8>, Vec<Vec<u8>>)>;

/// `Sabre\VObject\Parameter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    name: Vec<u8>,
    no_name: bool,
    values: Vec<Vec<u8>>,
}

impl Parameter {
    /// `new Parameter($root, $name, $value)`.
    pub fn new(name: impl AsRef<[u8]>, values: Vec<Vec<u8>>) -> Self {
        Parameter {
            name: php::upper(name.as_ref()),
            no_name: false,
            values,
        }
    }

    pub fn name(&self) -> &[u8] {
        &self.name
    }

    pub fn values(&self) -> &[Vec<u8>] {
        &self.values
    }

    /// `(string) $parameter`: the values joined with commas.
    pub fn value_string(&self) -> Vec<u8> {
        self.values.join(&b","[..])
    }

    /// `$parameter->has($value)`, case-insensitive.
    pub fn has(&self, value: &str) -> bool {
        self.values
            .iter()
            .any(|v| v.eq_ignore_ascii_case(value.as_bytes()))
    }

    fn add_value(&mut self, value: Vec<u8>) {
        self.values.push(value);
    }

    fn write(&self, doc_type: DocumentType, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.name);
        out.push(b'=');
        if self.values.is_empty() {
            return;
        }
        if doc_type == DocumentType::VCard21 && self.no_name {
            out.truncate(out.len() - self.name.len() - 1);
            out.extend_from_slice(&self.values.join(&b";"[..]));
            return;
        }
        for (i, item) in self.values.iter().enumerate() {
            if i > 0 {
                out.push(b',');
            }
            if !item.iter().any(|b| b"\n\":;^,+".contains(b)) {
                out.extend_from_slice(item);
                continue;
            }
            out.push(b'"');
            for &b in item {
                match b {
                    b'^' => out.extend_from_slice(b"^^"),
                    b'\n' => out.extend_from_slice(b"^n"),
                    b'"' => out.extend_from_slice(b"^'"),
                    _ => out.push(b),
                }
            }
            out.push(b'"');
        }
    }
}

/// `Parameter::guessParameterNameByValue`.
fn guess_parameter_name(value: &[u8]) -> &'static [u8] {
    match php::upper(value).as_slice() {
        b"7-BIT" | b"QUOTED-PRINTABLE" | b"BASE64" => b"ENCODING",
        b"WORK" | b"HOME" | b"PREF" | b"DOM" | b"INTL" | b"POSTAL" | b"PARCEL" | b"VOICE"
        | b"FAX" | b"MSG" | b"CELL" | b"PAGER" | b"BBS" | b"MODEM" | b"CAR" | b"ISDN"
        | b"VIDEO" | b"AOL" | b"APPLELINK" | b"ATTMAIL" | b"CIS" | b"EWORLD" | b"INTERNET"
        | b"IBMMAIL" | b"MCIMAIL" | b"POWERSHARE" | b"PRODIGY" | b"TLX" | b"X400" | b"GIF"
        | b"CGM" | b"WMF" | b"BMP" | b"DIB" | b"PICT" | b"TIFF" | b"PDF" | b"PS" | b"JPEG"
        | b"MPEG" | b"MPEG2" | b"AVI" | b"QTIME" | b"WAVE" | b"PCM" | b"AIFF" | b"X509"
        | b"PGP" => b"TYPE",
        b"INLINE" | b"URL" | b"CONTENT-ID" | b"CID" => b"VALUE",
        _ => b"",
    }
}

/// `Sabre\VObject\Property`.
#[derive(Debug, Clone, PartialEq)]
pub struct Property {
    group: Option<Vec<u8>>,
    name: Vec<u8>,
    parameters: Vec<Parameter>,
    pub(crate) class: Class,
    delimiter: Option<u8>,
    value: Value,
}

impl Property {
    /// A property of `class` with no value yet (sabre's constructor before `setValue`).
    pub(crate) fn empty(group: Option<Vec<u8>>, name: Vec<u8>, class: Class) -> Self {
        let structured = matches!(
            name.as_slice(),
            b"N" | b"ADR" | b"ORG" | b"GENDER" | b"CLIENTPIDMAP" | b"REQUEST-STATUS"
        );
        let delimiter = match class {
            Class::Text | Class::FlatText | Class::Unknown => {
                Some(if structured { b';' } else { b',' })
            }
            Class::TimeStamp | Class::Time | Class::UtcOffset | Class::CalAddress | Class::Uri => {
                structured.then_some(b';')
            }
            Class::PhoneNumber => Some(b','),
            Class::DateTime | Class::Duration | Class::Period => Some(b','),
            Class::Float => Some(b';'),
            _ => None,
        };
        Property {
            group,
            name,
            parameters: Vec::new(),
            class,
            delimiter,
            value: Value::Parts(Vec::new()),
        }
    }

    /// `createProperty($name, $value)`: `setValue` with a string (one part) or an array.
    pub(crate) fn with_value(
        group: Option<Vec<u8>>,
        name: Vec<u8>,
        class: Class,
        parts: Vec<Vec<u8>>,
    ) -> Self {
        let mut p = Property::empty(group, name, class);
        p.set_parts(parts);
        p
    }

    /// `$property->setValue($value)` with a string (one part) or an array of strings.
    pub fn set_parts(&mut self, parts: Vec<Vec<u8>>) {
        self.value = match self.class {
            Class::Binary => Value::Binary(parts.into_iter().next().unwrap_or_default()),
            Class::Boolean => Value::Boolean(match parts.as_slice() {
                [one] => !(one.is_empty() || one == b"0"),
                many => !many.is_empty(),
            }),
            Class::Recur => match parts.as_slice() {
                [one] => Value::Recur(recur_from_string(one).unwrap_or_default()),
                many => Value::Recur(
                    many.iter()
                        .enumerate()
                        .map(|(i, v)| (i.to_string().into_bytes(), vec![php::upper(v)]))
                        .collect(),
                ),
            },
            _ => Value::Parts(parts),
        };
    }

    pub fn name(&self) -> &[u8] {
        &self.name
    }

    pub fn group(&self) -> Option<&[u8]> {
        self.group.as_deref()
    }

    pub fn value(&self) -> &Value {
        &self.value
    }

    /// `$property->getParts()` for text-like values; other values as their string.
    pub fn parts(&self) -> Vec<Vec<u8>> {
        match &self.value {
            Value::Parts(parts) => parts.clone(),
            _ => vec![self.value_string()],
        }
    }

    pub fn parameters(&self) -> &[Parameter] {
        &self.parameters
    }

    /// `$property['NAME']`.
    pub fn parameter(&self, name: &str) -> Option<&Parameter> {
        self.parameters
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name.as_bytes()))
    }

    /// `$property->add($name, $value)`; `None` guesses the name as vCard 2.1 does.
    pub fn add_parameter(&mut self, name: Option<&[u8]>, value: Option<Vec<u8>>) {
        let (name, no_name) = match name {
            Some(n) => (n.to_vec(), false),
            None => (
                guess_parameter_name(value.as_deref().unwrap_or_default()).to_vec(),
                true,
            ),
        };
        let key = php::upper(&name);
        if let Some(existing) = self.parameters.iter_mut().find(|p| p.name == key) {
            if let Some(value) = value {
                existing.add_value(value);
            }
            return;
        }
        let mut param = if key.is_empty() {
            // A value sabre cannot name becomes the name of a parameter without a value.
            Parameter::new(value.unwrap_or_default(), Vec::new())
        } else {
            Parameter::new(&key, value.into_iter().collect())
        };
        param.no_name = no_name;
        self.put_parameter(param);
    }

    /// `$property['NAME'] = $values`: replaces the parameter in place or appends it.
    pub fn set_parameter(&mut self, name: &str, values: Vec<Vec<u8>>) {
        self.put_parameter(Parameter::new(name, values));
    }

    pub(crate) fn put_parameter(&mut self, param: Parameter) {
        match self.parameters.iter_mut().find(|p| p.name == param.name) {
            Some(slot) => *slot = param,
            None => self.parameters.push(param),
        }
    }

    /// `unset($property['NAME'])`.
    pub fn remove_parameter(&mut self, name: &str) {
        let name = php::upper(name.as_bytes());
        self.parameters.retain(|p| p.name != name);
    }

    /// `setRawMimeDirValue($raw)`.
    pub(crate) fn set_raw(&mut self, raw: &[u8]) -> Result<(), Error> {
        self.value = match self.class {
            Class::Uri => {
                let value = if self.name == b"URL" {
                    let mut out = Vec::with_capacity(raw.len());
                    let mut i = 0;
                    while i < raw.len() {
                        match (raw[i], raw.get(i + 1)) {
                            (b'\\', Some(b'\\')) => {
                                out.extend_from_slice(b"\\\\");
                                i += 2;
                            }
                            (b'\\', Some(b':')) => {
                                out.push(b':');
                                i += 2;
                            }
                            (b, _) => {
                                out.push(b);
                                i += 1;
                            }
                        }
                    }
                    out
                } else {
                    php::replace(raw, b"\\,", b",")
                };
                Value::Parts(vec![value])
            }
            c if c.is_text() => Value::Parts(php::unescape_value(raw, self.delimiter)),
            Class::Binary => Value::Binary(php::base64_decode(raw)),
            Class::DateAndOrTime | Class::LanguageTag => Value::Parts(vec![raw.to_vec()]),
            Class::DateTime | Class::Duration | Class::Period => {
                Value::Parts(raw.split(|&b| b == b',').map(<[u8]>::to_vec).collect())
            }
            Class::Boolean => Value::Boolean(php::upper(raw) == b"TRUE"),
            Class::Float => Value::Floats(raw.split(|&b| b == b';').map(php::float_cast).collect()),
            Class::Integer => Value::Integer(php::int_cast(raw)),
            Class::Recur => Value::Recur(recur_from_string(raw)?),
            _ => Value::Parts(vec![raw.to_vec()]),
        };
        Ok(())
    }

    /// `setQuotedPrintableValue($raw)`, which only the Text classes have.
    pub(crate) fn set_quoted_printable(&mut self, raw: &[u8]) -> Result<(), Error> {
        if !self.class.is_text() {
            return Err(Error::Php(
                "Call to undefined method setQuotedPrintableValue()".into(),
            ));
        }
        let decoded = php::quoted_printable_decode(raw);
        self.value = if self.class == Class::FlatText {
            Value::Parts(vec![decoded])
        } else {
            // preg_split('# (?<!\\\\) ; #x', $val): split on semicolons not after a backslash.
            let mut parts = vec![Vec::new()];
            for (i, &b) in decoded.iter().enumerate() {
                if b == b';' && (i == 0 || decoded[i - 1] != b'\\') {
                    parts.push(Vec::new());
                } else if let Some(last) = parts.last_mut() {
                    last.push(b);
                }
            }
            Value::Parts(parts)
        };
        Ok(())
    }

    /// `getParts()` padded as `Text` pads `N` and `ADR`.
    fn padded_parts(&self) -> Vec<Vec<u8>> {
        let mut parts = self.parts();
        let min = match self.name.as_slice() {
            b"N" => 5,
            b"ADR" => 7,
            _ => 0,
        };
        if parts.len() < min {
            parts.resize(min, Vec::new());
        }
        parts
    }

    /// `getRawMimeDirValue()`.
    pub fn raw_value(&self) -> Vec<u8> {
        let first = || match &self.value {
            Value::Parts(parts) => parts.first().cloned().unwrap_or_default(),
            _ => self.value_string(),
        };
        let join = |sep: &[u8]| match &self.value {
            Value::Parts(parts) => parts.join(sep),
            _ => self.value_string(),
        };
        match (self.class, &self.value) {
            (Class::Uri, _) => php::replace(&first(), b",", b"\\,"),
            (c, Value::Parts(_)) if c.is_text() => {
                let mut out = Vec::new();
                for (i, part) in self.padded_parts().iter().enumerate() {
                    if i > 0 {
                        out.extend(self.delimiter);
                    }
                    php::escape_text(part, &mut out);
                }
                out
            }
            (Class::Binary, Value::Binary(data)) => php::base64_encode(data),
            (Class::Binary, _) => php::base64_encode(&first()),
            (Class::DateAndOrTime | Class::LanguageTag, _) => join(b""),
            (Class::DateTime | Class::Duration | Class::Period, _) => join(b","),
            (Class::Boolean, Value::Boolean(b)) => {
                if *b {
                    b"TRUE".to_vec()
                } else {
                    b"FALSE".to_vec()
                }
            }
            (Class::Float, Value::Floats(fs)) => fs
                .iter()
                .map(|f| php::float_to_string(*f).into_bytes())
                .collect::<Vec<_>>()
                .join(&b";"[..]),
            (Class::Float, _) => join(b";"),
            (Class::Integer, Value::Integer(i)) => i.to_string().into_bytes(),
            (Class::Recur, Value::Recur(r)) => recur_to_string(r),
            _ => first(),
        }
    }

    /// `(string) $property`, which is `getValue()`.
    pub fn value_string(&self) -> Vec<u8> {
        match &self.value {
            Value::Parts(parts) => match parts.as_slice() {
                [] => Vec::new(),
                [one] => one.clone(),
                _ => self.raw_value(),
            },
            Value::Binary(data) => data.clone(),
            Value::Boolean(b) => {
                if *b {
                    b"1".to_vec()
                } else {
                    Vec::new()
                }
            }
            Value::Floats(fs) => match fs.as_slice() {
                [] => Vec::new(),
                [one] => php::float_to_string(*one).into_bytes(),
                _ => self.raw_value(),
            },
            Value::Integer(i) => i.to_string().into_bytes(),
            Value::Recur(r) => recur_to_string(r),
        }
    }

    /// `$property->serialize()`; `doc` is the document the property belongs to.
    pub fn serialize(&self, doc: &Document) -> Vec<u8> {
        let mut out = Vec::new();
        self.write(doc.document_type(), &mut out);
        out
    }

    fn head(&self) -> Vec<u8> {
        let mut s = Vec::new();
        // PHP truthiness: an empty group and the group "0" are left out.
        if let Some(group) = self
            .group
            .as_deref()
            .filter(|g| !g.is_empty() && *g != b"0")
        {
            s.extend_from_slice(group);
            s.push(b'.');
        }
        s.extend_from_slice(&self.name);
        s
    }

    pub(crate) fn write(&self, doc_type: DocumentType, out: &mut Vec<u8>) {
        if doc_type == DocumentType::VCard21 && self.class.is_text() {
            self.write_vcard21(out);
            return;
        }
        let mut s = self.head();
        for param in &self.parameters {
            s.push(b';');
            param.write(doc_type, &mut s);
        }
        // Uri::parameters() adds VALUE=URI to URL and PHOTO.
        if self.class == Class::Uri
            && matches!(self.name.as_slice(), b"URL" | b"PHOTO")
            && self.parameter("VALUE").is_none()
        {
            s.extend_from_slice(b";VALUE=URI");
        }
        s.push(b':');
        s.extend_from_slice(&self.raw_value());
        out.extend_from_slice(&php::fold(&s));
    }

    /// `Text::serialize()` for vCard 2.1: no escaping, and quoted-printable for newlines.
    fn write_vcard21(&self, out: &mut Vec<u8>) {
        let parts = self.padded_parts();
        let val = if parts.len() > 1 {
            parts
                .iter()
                .map(|p| php::replace(p, b";", b"\\;"))
                .collect::<Vec<_>>()
                .join(&b";"[..])
        } else {
            parts.into_iter().next().unwrap_or_default()
        };
        let mut s = self.head();
        for param in &self.parameters {
            if param.value_string() == b"QUOTED-PRINTABLE" {
                continue;
            }
            s.push(b';');
            param.write(DocumentType::VCard21, &mut s);
        }
        if !val.contains(&b'\n') {
            s.push(b':');
            s.extend_from_slice(&val);
            out.extend_from_slice(&php::fold(&s));
            return;
        }
        s.extend_from_slice(b";ENCODING=QUOTED-PRINTABLE:");
        let mut last = Some(s);
        for &b in &val {
            let line = last.get_or_insert_with(Vec::new);
            if (32..=126).contains(&b) {
                line.push(b);
            } else {
                line.extend_from_slice(format!("={b:02X}").as_bytes());
            }
            if line.len() >= 75 {
                out.extend_from_slice(line);
                out.extend_from_slice(b"=\r\n ");
                last = None;
            }
        }
        if let Some(line) = last {
            out.extend_from_slice(&line);
            out.extend_from_slice(b"\r\n");
        }
    }
}

/// `Recur::stringToArray`.
fn recur_from_string(value: &[u8]) -> Result<RecurParts, Error> {
    let value = php::upper(value);
    let mut out: RecurParts = Vec::new();
    for part in value.split(|&b| b == b';') {
        if part.is_empty() || part == b"0" {
            continue;
        }
        let mut pieces = part.split(|&b| b == b'=');
        let name = pieces.next().unwrap_or_default().to_vec();
        let Some(v) = pieces.next() else {
            return Err(Error::Php("Undefined array key 1".into()));
        };
        let values = v.split(|&b| b == b',').map(<[u8]>::to_vec).collect();
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = values,
            None => out.push((name, values)),
        }
    }
    Ok(out)
}

/// `Recur::getValue`.
fn recur_to_string(value: &[(Vec<u8>, Vec<Vec<u8>>)]) -> Vec<u8> {
    let parts: Vec<Vec<u8>> = value
        .iter()
        .map(|(k, v)| [k.as_slice(), b"=", &v.join(&b","[..])].concat())
        .collect();
    php::upper(&parts.join(&b";"[..]))
}
