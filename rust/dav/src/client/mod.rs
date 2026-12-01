//! The CardDAV client that address book subscriptions sync through, ported from
//! `app/Services/DavClient/Utils/Dav` and `AddressBookGetter.php`.
//!
//! HTTP goes through `laravel::http::client`, so tests answer it with `client::fake()`. DNS SRV
//! lookups go through [`SrvResolver`], which tests replace with a fake.

mod address_book_getter;
mod dav_client;
mod service_url;
mod xml;

pub use address_book_getter::{AddressBookData, AddressData, Capabilities, get_address_book_data};
pub use dav_client::DavClient;
pub use service_url::{HickorySrvResolver, SrvLookup, SrvRecord, SrvResolver};
pub use xml::{
    Element, MultiStatus, NS_CARDDAV, NS_DAV, Prop, Properties, ResourceResponse, Value,
};

use laravel::http::client;

/// Why a DAV request or lookup failed.
#[derive(Debug, thiserror::Error)]
pub enum DavError {
    /// No response arrived, or the server answered with a 4xx or 5xx status (PHP's
    /// `RequestException` and `ConnectionException`).
    #[error(transparent)]
    Http(#[from] client::Error),
    /// The server answered, but not with what the client needs (PHP's `DavClientException`).
    #[error("{0}")]
    Client(String),
    /// The server lacks a DAV feature the client relies on (PHP's
    /// `DavServerNotCompliantException`, a subclass of `DavClientException`).
    #[error("{0}")]
    ServerNotCompliant(String),
    /// The response body is not a `{DAV:}multistatus` document.
    #[error("invalid multistatus response: {0}")]
    InvalidXml(String),
}
