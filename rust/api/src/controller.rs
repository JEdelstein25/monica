//! `App\Http\Controllers\Api\ApiController`: the request's sort, limit and `with` parameters,
//! and `GET /api`.

use laravel::http::Response;
use laravel::url;
use serde::Serialize;

use crate::respond::Responder;

/// The sort criteria the API accepts, as `ApiController::setSortCriteria` lists them.
const ACCEPTED_CRITERIA: &[&str] = &[
    "created_at",
    "updated_at",
    "-created_at",
    "-updated_at",
    "completed_at",
    "-completed_at",
    "called_at",
    "-called_at",
    "favorited_at",
    "-favorited_at",
];

/// What `ApiController` holds for a request: the page size, the sort column and direction, and
/// the `with` parameter. The constructor middleware (#140) fills it in from the query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiController {
    pub responder: Responder,
    limit_per_page: u64,
    sort: String,
    sort_direction: &'static str,
    with_parameter: Option<String>,
}

impl Default for ApiController {
    fn default() -> Self {
        Self {
            responder: Responder::default(),
            limit_per_page: 0,
            sort: "created_at".to_owned(),
            sort_direction: "asc",
            with_parameter: None,
        }
    }
}

impl ApiController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_parameter(&self) -> Option<&str> {
        self.with_parameter.as_deref()
    }

    pub fn set_with_parameter(&mut self, with: impl Into<String>) -> &mut Self {
        self.with_parameter = Some(with.into());
        self
    }

    pub const fn limit_per_page(&self) -> u64 {
        self.limit_per_page
    }

    pub const fn set_limit_per_page(&mut self, limit: u64) -> &mut Self {
        self.limit_per_page = limit;
        self
    }

    /// `asc` or `desc`.
    pub const fn sort_direction(&self) -> &'static str {
        self.sort_direction
    }

    /// The column to sort by, or `""` after an unknown criteria, which the middleware rejects
    /// with error 39.
    pub fn sort_criteria(&self) -> &str {
        &self.sort
    }

    /// Sorts by an accepted criteria, where a leading `-` sorts descending. Any other criteria
    /// empties the sort column and keeps the direction, as in PHP.
    pub fn set_sort_criteria(&mut self, criteria: &str) -> &mut Self {
        if ACCEPTED_CRITERIA.contains(&criteria) {
            self.sort_direction = if criteria.starts_with('-') {
                "desc"
            } else {
                "asc"
            };
            criteria.trim_start_matches('-').clone_into(&mut self.sort);
        } else {
            self.sort.clear();
        }
        self
    }
}

/// A route whose handler is not ported yet: `501 {"message":"Not implemented yet."}`.
pub async fn not_ported() -> Response {
    #[derive(Serialize)]
    struct Body {
        message: &'static str,
    }

    crate::json::response(
        501,
        &Body {
            message: "Not implemented yet.",
        },
    )
}

/// `GET /api` (`ApiController@success`): the welcome message and the main resource URLs.
pub async fn success() -> Response {
    #[derive(Serialize)]
    struct Body {
        success: Success,
        links: Links,
    }
    #[derive(Serialize)]
    struct Success {
        message: &'static str,
    }
    #[derive(Serialize)]
    struct Links {
        activities_url: String,
        addresses_url: String,
        calls_url: String,
        contacts_url: String,
        conversations_url: String,
        countries_url: String,
        currencies_url: String,
        documents_url: String,
        journal_url: String,
        notes_url: String,
        relationships_url: String,
        reminders_url: String,
        statistics_url: String,
    }

    // The routes these name come with the resource tasks, so the URLs are built from paths.
    Responder::new().respond(&Body {
        success: Success {
            message: "Welcome to Monica",
        },
        links: Links {
            activities_url: url::to("/api/activities"),
            addresses_url: url::to("/api/addresses"),
            calls_url: url::to("/api/calls"),
            contacts_url: url::to("/api/contacts"),
            conversations_url: url::to("/api/conversations"),
            countries_url: url::to("/api/countries"),
            currencies_url: url::to("/api/currencies"),
            documents_url: url::to("/api/documents"),
            journal_url: url::to("/api/journal"),
            notes_url: url::to("/api/notes"),
            relationships_url: url::to("/api/contacts/:contactId/relationships"),
            reminders_url: url::to("/api/reminders"),
            statistics_url: url::to("/api/statistics"),
        },
    })
}
