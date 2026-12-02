//! PHP's `serialize()` format for strings, ints, bools, null and arrays.

use std::fmt::{self, Write};

/// A PHP value that [`super::encrypt`] stores and [`super::decrypt`] returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// `null`, serialized as `N;`.
    Null,
    /// A bool, serialized as `b:1;`.
    Bool(bool),
    /// An int, serialized as `i:42;`.
    Int(i64),
    /// A string, serialized as `s:5:"hello";` with its length in bytes.
    String(String),
    /// An array, ordered as PHP keeps it, serialized as `a:1:{i:0;s:1:"a";}`.
    Array(Vec<(Key, Value)>),
}

/// An array key: PHP arrays have int and string keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    /// An int key, such as the positions of a list.
    Int(i64),
    /// A string key.
    String(String),
}

impl Value {
    /// The string, when this is a string.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    /// The string, when this is a string.
    #[must_use]
    pub fn into_string(self) -> Option<String> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    /// The value in PHP's `serialize()` format.
    #[must_use]
    pub fn serialize(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    fn write(&self, out: &mut String) {
        // Writing to a String can't fail.
        let _ = match self {
            Self::Null => write!(out, "N;"),
            Self::Bool(value) => write!(out, "b:{};", u8::from(*value)),
            Self::Int(value) => write!(out, "i:{value};"),
            Self::String(value) => write!(out, "s:{}:\"{value}\";", value.len()),
            Self::Array(entries) => {
                let _ = write!(out, "a:{}:{{", entries.len());
                for (key, value) in entries {
                    match key {
                        Key::Int(key) => Self::Int(*key).write(out),
                        Key::String(key) => Self::String(key.clone()).write(out),
                    }
                    value.write(out);
                }
                write!(out, "}}")
            }
        };
    }

    /// Reads a value in PHP's `serialize()` format.
    ///
    /// # Errors
    ///
    /// Fails when the input isn't exactly one serialized string, int, bool, null or array. Floats
    /// and objects aren't supported.
    pub fn unserialize(input: &str) -> Result<Self, UnserializeError> {
        let mut parser = Parser {
            input: input.as_bytes(),
            at: 0,
        };
        let value = parser.value()?;
        if parser.at != input.len() {
            return Err(parser.error());
        }
        Ok(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

/// The plaintext isn't a value in PHP's `serialize()` format that [`Value`] holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnserializeError {
    /// The byte offset where reading failed.
    pub offset: usize,
}

impl fmt::Display for UnserializeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the decrypted value isn't a serialized PHP string, int, bool, null or array (at byte {})",
            self.offset
        )
    }
}

impl std::error::Error for UnserializeError {}

struct Parser<'a> {
    input: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn error(&self) -> UnserializeError {
        UnserializeError { offset: self.at }
    }

    fn expect(&mut self, bytes: &[u8]) -> Result<(), UnserializeError> {
        if self.input[self.at..].starts_with(bytes) {
            self.at += bytes.len();
            Ok(())
        } else {
            Err(self.error())
        }
    }

    /// An optionally negative decimal int, up to `end`, which it consumes.
    fn int_until(&mut self, end: u8) -> Result<i64, UnserializeError> {
        let rest = &self.input[self.at..];
        let length = rest
            .iter()
            .position(|&byte| byte == end)
            .ok_or_else(|| self.error())?;
        let digits = std::str::from_utf8(&rest[..length]).map_err(|_| self.error())?;
        let valid = digits.strip_prefix('-').unwrap_or(digits);
        if valid.is_empty() || !valid.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(self.error());
        }
        let value = digits.parse().map_err(|_| self.error())?;
        self.at += length + 1;
        Ok(value)
    }

    fn value(&mut self) -> Result<Value, UnserializeError> {
        let Some(&kind) = self.input.get(self.at) else {
            return Err(self.error());
        };
        if kind == b'N' {
            self.expect(b"N;")?;
            return Ok(Value::Null);
        }
        self.at += 1;
        self.expect(b":")?;
        match kind {
            b'b' => match self.int_until(b';')? {
                0 => Ok(Value::Bool(false)),
                1 => Ok(Value::Bool(true)),
                _ => Err(self.error()),
            },
            b'i' => Ok(Value::Int(self.int_until(b';')?)),
            b's' => {
                let length = usize::try_from(self.int_until(b':')?).map_err(|_| self.error())?;
                self.expect(b"\"")?;
                let end = self
                    .at
                    .checked_add(length)
                    .filter(|&end| end <= self.input.len());
                let end = end.ok_or_else(|| self.error())?;
                let value =
                    std::str::from_utf8(&self.input[self.at..end]).map_err(|_| self.error())?;
                self.at = end;
                self.expect(b"\";")?;
                Ok(Value::String(value.to_owned()))
            }
            b'a' => {
                let count = usize::try_from(self.int_until(b':')?).map_err(|_| self.error())?;
                self.expect(b"{")?;
                let mut entries = Vec::new();
                for _ in 0..count {
                    let key = match self.value()? {
                        Value::Int(key) => Key::Int(key),
                        Value::String(key) => Key::String(key),
                        _ => return Err(self.error()),
                    };
                    entries.push((key, self.value()?));
                }
                self.expect(b"}")?;
                Ok(Value::Array(entries))
            }
            _ => Err(UnserializeError {
                offset: self.at - 2,
            }),
        }
    }
}
