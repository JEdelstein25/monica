//! `config/api.php`: the page size limit and the timestamp formats. The error codes are in
//! [`crate::respond::error_message`].

use laravel::config::Section;

/// The API's settings, read from the same variables as PHP's `config/api.php`.
#[derive(Clone, Debug, Section)]
pub struct Api {
    /// The most items a page may hold (`api.max_limit_per_page`).
    #[env("MAX_API_LIMIT_PER_PAGE", default = 100)]
    pub max_limit_per_page: u64,

    /// The PHP date format of timestamps (`api.timestamp_format`), used by
    /// [`timestamp`](crate::date::timestamp).
    #[env("API_TIMESTAMP_FORMAT", default = "Y-m-d\\TH:i:s\\Z")]
    pub timestamp_format: String,

    /// The PHP date format of dates (`api.date_timestamp_format`), used by
    /// [`date`](crate::date::date).
    #[env("API_DATE_TIMESTAMP_FORMAT", default = "Y-m-d")]
    pub date_timestamp_format: String,
}

/// The documentation link (`api.help`).
pub const HELP: &str = "https://www.monicahq.com/api";
