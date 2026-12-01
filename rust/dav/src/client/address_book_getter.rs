//! Find a subscription's address book and its capabilities, as PHP's `AddressBookGetter`.

use super::{DavClient, DavError, NS_CARDDAV, Value};

const GOOGLE_API: &str = "https://www.googleapis.com";

/// The address book a subscription syncs with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressBookData {
    pub uri: String,
    pub capabilities: Capabilities,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    pub addressbook_multiget: bool,
    pub addressbook_query: bool,
    pub sync_collection: bool,
    pub address_data: AddressData,
}

/// The vCard format the server stores, from `card:supported-address-data`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressData {
    pub content_type: Option<String>,
    pub version: Option<String>,
}

/// Find the address book behind `client`'s base URI, point the client at it, and read its
/// capabilities and display name.
pub async fn get_address_book_data(client: &mut DavClient) -> Result<AddressBookData, DavError> {
    let uri = address_book_base_uri(client).await?;
    client.set_base_uri(uri.clone());

    let capabilities = if uri.starts_with(GOOGLE_API) {
        // Google's API reports none of these.
        Capabilities {
            addressbook_multiget: true,
            addressbook_query: true,
            sync_collection: true,
            address_data: AddressData {
                content_type: Some("text/vcard".to_owned()),
                version: Some("3.0".to_owned()),
            },
        }
    } else {
        capabilities(client).await?
    };

    let name = client
        .get_property("{DAV:}displayname", "")
        .await?
        .and_then(|name| name.as_text().map(str::to_owned));

    Ok(AddressBookData {
        uri,
        capabilities,
        name,
    })
}

async fn address_book_base_uri(client: &mut DavClient) -> Result<String, DavError> {
    let base_uri = match current_user_principal(client).await {
        Ok(principal) => Some(client.path(&principal)),
        Err(_) => client.get_service_url().await?,
    };
    if let Some(base_uri) = &base_uri {
        client.set_base_uri(base_uri.clone());
    }

    // Google's API does not answer OPTIONS as RFC 2518 section 15 asks.
    if !base_uri.as_deref().unwrap_or_default().contains(GOOGLE_API) {
        check_options(client, false, "").await?;
    }

    let principal = current_user_principal(client).await?;
    let address_book = address_book_url(client, &principal).await?;
    let address_book_url = client.path(address_book.as_deref().unwrap_or_default());

    if !address_book_url.contains(GOOGLE_API) {
        check_options(client, true, &address_book_url).await?;
    }

    if address_book.is_none() {
        return Err(DavError::Client("No address book found".to_owned()));
    }

    Ok(address_book_url)
}

/// RFC 2518 section 15 and RFC 6352 section 6.1: the server supports DAV classes 1 and 3, and
/// `addressbook` at the address book's URL.
async fn check_options(client: &DavClient, addressbook: bool, url: &str) -> Result<(), DavError> {
    let options = client.options(url).await?;
    let has = |feature: &str| options.iter().any(|option| option == feature);

    if !has("1") || !has("3") || (addressbook && !has("addressbook")) {
        return Err(DavError::ServerNotCompliant(
            "server is not compliant with rfc2518 section 15.1, or rfc6352 section 6.1".to_owned(),
        ));
    }
    Ok(())
}

/// RFC 5397 section 3.
async fn current_user_principal(client: &DavClient) -> Result<String, DavError> {
    let principal = client
        .get_property("{DAV:}current-user-principal", "")
        .await?;
    href(principal).ok_or_else(|| {
        DavError::ServerNotCompliant(
            "Server does not support rfc 5397 section 3 (DAV:current-user-principal)".to_owned(),
        )
    })
}

/// RFC 6352 section 7.1.1.
async fn address_book_home(client: &DavClient, principal: &str) -> Result<String, DavError> {
    let home = client
        .get_property(&format!("{{{NS_CARDDAV}}}addressbook-home-set"), principal)
        .await?;
    href(home).ok_or_else(|| {
        DavError::ServerNotCompliant(
            "Server does not support rfc 6352 section 7.1.1 (CARD:addressbook-home-set)".to_owned(),
        )
    })
}

/// The first child of the principal's address book home that is an address book.
async fn address_book_url(client: &DavClient, principal: &str) -> Result<Option<String>, DavError> {
    let home = address_book_home(client, principal).await?;
    let books = client
        .prop_find_children(["{DAV:}resourcetype"], &home)
        .await?;
    let address_book = format!("{{{NS_CARDDAV}}}addressbook");

    Ok(books.into_iter().find_map(|(book, mut properties)| {
        let is_address_book = matches!(
            properties.shift_remove("{DAV:}resourcetype").flatten(),
            Some(Value::ResourceType(types)) if types.contains(&address_book)
        );
        (book != home && is_address_book).then_some(book)
    }))
}

/// A property that holds a URL as text, or as the text of its first child (`{DAV:}href`).
fn href(value: Option<Value>) -> Option<String> {
    let text = match value? {
        Value::Text(text) => text,
        Value::Elements(elements) => elements.into_iter().next()?.value?.as_text()?.to_owned(),
        Value::ResourceType(_) => return None,
    };
    (!text.is_empty()).then_some(text)
}

async fn capabilities(client: &DavClient) -> Result<Capabilities, DavError> {
    let reports = client.get_supported_report_set().await?;
    let supports = |report: &str| reports.iter().any(|supported| supported == report);
    let addressbook_multiget = supports(&format!("{{{NS_CARDDAV}}}addressbook-multiget"));
    let addressbook_query = supports(&format!("{{{NS_CARDDAV}}}addressbook-query"));
    let sync_collection = supports("{DAV:}sync-collection");

    let address_data = client
        .get_property(&format!("{{{NS_CARDDAV}}}supported-address-data"), "")
        .await?;
    let formats = address_data.as_ref().map_or(&[][..], Value::elements);
    let format = ["4.0", "3.0"].into_iter().find_map(|version| {
        formats.iter().find(|format| {
            format
                .attributes
                .get("version")
                .is_some_and(|found| found == version)
        })
    });

    let address_data = match format {
        Some(format) => AddressData {
            content_type: format.attributes.get("content-type").cloned(),
            version: format.attributes.get("version").cloned(),
        },
        // It should not happen.
        None => AddressData {
            content_type: Some("text/vcard".to_owned()),
            version: Some("4.0".to_owned()),
        },
    };

    Ok(Capabilities {
        addressbook_multiget,
        addressbook_query,
        sync_collection,
        address_data,
    })
}
