//! Ports of `tests/Unit/Services/DavClient/Utils/Dav/DavClientTest.php` and
//! `tests/Unit/Services/DavClient/Utils/AddressBookGetterTest.php`.
#![allow(clippy::unwrap_used)]

#[path = "support/dav_tester.rs"]
mod dav_tester;

mod client {
    mod address_book_getter;
    mod dav_client;
}
