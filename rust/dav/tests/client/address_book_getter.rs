use laravel::Application;
use monica_dav::client::{
    AddressBookData, AddressData, Capabilities, DavError, get_address_book_data,
};

use crate::dav_tester::{DavTester, app};

#[laravel::test(app = app)]
async fn it_get_address_book_data(_app: Application) {
    let tester = DavTester::new()
        .address_book_base_uri()
        .capabilities()
        .display_name("Test")
        .fake();
    let mut client = tester.client();

    let result = get_address_book_data(&mut client).await.unwrap();

    tester.assert();
    assert_eq!(
        result,
        AddressBookData {
            uri: "https://test/dav/addressbooks/user@test.com/contacts/".to_owned(),
            capabilities: Capabilities {
                addressbook_multiget: true,
                addressbook_query: true,
                sync_collection: true,
                address_data: AddressData {
                    content_type: Some("text/vcard".to_owned()),
                    version: Some("4.0".to_owned()),
                },
            },
            name: Some("Test".to_owned()),
        }
    );
    assert_eq!(
        client.base_uri(),
        "https://test/dav/addressbooks/user@test.com/contacts/"
    );
}

#[laravel::test(app = app)]
async fn it_fails_on_server_not_compliant(_app: Application) {
    let tester = DavTester::new()
        .user_principal_empty()
        .service_url()
        .options_fail()
        .fake();
    let mut client = tester.client();

    let error = get_address_book_data(&mut client).await.unwrap_err();

    assert!(
        matches!(error, DavError::ServerNotCompliant(_)),
        "{error:?}"
    );
}

#[laravel::test(app = app)]
async fn it_fails_if_no_userprincipal(_app: Application) {
    let tester = DavTester::new()
        .user_principal_empty()
        .service_url()
        .options_ok("https://test/dav/")
        .user_principal_empty()
        .fake();
    let mut client = tester.client();

    let error = get_address_book_data(&mut client).await.unwrap_err();

    assert!(
        matches!(error, DavError::ServerNotCompliant(_)),
        "{error:?}"
    );
}

#[laravel::test(app = app)]
async fn it_fails_if_no_addressbook(_app: Application) {
    let tester = DavTester::new()
        .user_principal_empty()
        .service_url()
        .options_ok("https://test/dav/")
        .user_principal("https://test/dav/")
        .addressbook_empty()
        .fake();
    let mut client = tester.client();

    let error = get_address_book_data(&mut client).await.unwrap_err();

    assert!(
        matches!(error, DavError::ServerNotCompliant(_)),
        "{error:?}"
    );
}

#[laravel::test(app = app)]
async fn it_fails_if_no_addressbook_url(_app: Application) {
    let tester = DavTester::new()
        .user_principal_empty()
        .service_url()
        .options_ok("https://test/dav/")
        .user_principal("https://test/dav/")
        .addressbook_home()
        .resource_type_home_only()
        .options_ok("https://test/dav/")
        .fake();
    let mut client = tester.client();

    let error = get_address_book_data(&mut client).await.unwrap_err();

    assert!(
        matches!(&error, DavError::Client(message) if message == "No address book found"),
        "{error:?}"
    );
}
