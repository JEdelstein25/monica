//! Laravel 9's `JsonResource` output: one resource as `{"data": ..}`, a list as `{"data": [..]}`,
//! and a page of a `LengthAwarePaginator` as [`Collection`].
//!
//! Resource structs derive `Serialize` with their fields in PHP's `toArray` order, use
//! `Option` for keys PHP writes as `null`, and leave out keys PHP leaves out. Respond with
//! [`crate::json::response`], so the body is byte for byte PHP's.

use laravel::pagination::Paginator;
use serde::{Deserialize, Serialize};

/// `new XResource($x)` or `XResource::collection($list)`: the value under `data`.
#[derive(Clone, Debug, Serialize)]
pub struct Resource<T> {
    pub data: T,
}

/// `XResource::collection($paginator)`: the page's items under `data`, then `links` and `meta`
/// as `PaginatedResourceResponse` writes them.
#[derive(Clone, Debug, Serialize)]
pub struct Collection<T> {
    pub data: Vec<T>,
    pub links: Links,
    pub meta: Meta,
}

/// The `links` of a [`Collection`]: absolute URLs of the first, last, previous and next page.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Links {
    pub first: String,
    pub last: String,
    pub prev: Option<String>,
    pub next: Option<String>,
}

/// The `meta` of a [`Collection`]: the paginator's `toArray` without `data` and the page URLs.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Meta {
    pub current_page: u64,
    pub from: Option<u64>,
    pub last_page: u64,
    pub links: Vec<PageLink>,
    pub path: String,
    pub per_page: u64,
    pub to: Option<u64>,
    pub total: u64,
}

/// An entry of `meta.links`, as `LengthAwarePaginator::linkCollection` writes it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PageLink {
    pub url: Option<String>,
    pub label: String,
    pub active: bool,
}

/// The laravel-rust paginator's JSON, which holds what [`Collection`] reshapes.
#[derive(Deserialize)]
struct Flat {
    current_page: u64,
    first_page_url: String,
    from: Option<u64>,
    last_page: u64,
    last_page_url: String,
    links: Vec<PageLink>,
    next_page_url: Option<String>,
    path: String,
    per_page: u64,
    prev_page_url: Option<String>,
    to: Option<u64>,
    total: u64,
}

impl<T> Collection<T> {
    /// The page `paginator` holds, with the previous and next labels in `locale`
    /// (`pagination.previous` and `pagination.next`, such as "❮ Previous").
    ///
    /// The paginator builds the URLs and the window of page links, which match Laravel 9's;
    /// this drops the `page` key it adds to each link and replaces its `&laquo; Previous` and
    /// `Next &raquo;` labels.
    pub fn new(paginator: Paginator<T>, locale: &str) -> Self {
        let mut data = Vec::with_capacity(paginator.items().len());
        let shell = paginator.map(|item| data.push(item));
        let flat: Flat = serde_json::to_value(&shell)
            .and_then(serde_json::from_value)
            .expect("a paginator serializes to its documented shape");

        let mut links = flat.links;
        if let Some(previous) = links.first_mut() {
            previous.label = monica_frontend::trans("pagination.previous", &[], locale);
        }
        if let Some(next) = links.last_mut() {
            next.label = monica_frontend::trans("pagination.next", &[], locale);
        }

        Self {
            data,
            links: Links {
                first: flat.first_page_url,
                last: flat.last_page_url,
                prev: flat.prev_page_url,
                next: flat.next_page_url,
            },
            meta: Meta {
                current_page: flat.current_page,
                from: flat.from,
                last_page: flat.last_page,
                links,
                path: flat.path,
                per_page: flat.per_page,
                to: flat.to,
                total: flat.total,
            },
        }
    }
}
