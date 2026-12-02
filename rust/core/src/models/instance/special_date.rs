use laravel::db::{self, col, values};
use laravel::model::{BelongsTo, Changes, Column, Draft, Hooks, create, model};
use laravel::time::civil::{self, Date, Time};
use laravel::time::tz::TimeZone;
use laravel::time::{ToSpan, Unit, ZonedDateTime};

use crate::db::HasUuid;
use crate::helpers::date;
use crate::models::{Account, Contact};
use crate::scoping::AccountScoped;

/// A row of `special_dates`: a date that may lack its year (a birthday without the year) or be
/// estimated from an age. Contacts point to it for their birthdate, deceased date and the date
/// they were first met. PHP's `App\Models\Instance\SpecialDate`.
///
/// Like PHP's `$touches = ['contact']`, every write of a special date also sets its contact's
/// `updated_at`.
#[model(table = "special_dates", hooks)]
pub struct SpecialDate {
    pub id: i64,
    pub account_id: i64,
    pub contact_id: i64,
    pub uuid: Option<String>,
    /// Cast to `boolean` in PHP: the date was estimated from an age, so it's January 1.
    #[default]
    pub is_age_based: bool,
    /// Cast to `boolean` in PHP: the year of `date` is a placeholder.
    #[default]
    pub is_year_unknown: bool,
    pub date: Date,
    pub created_at: Option<laravel::time::Timestamp>,
    pub updated_at: Option<laravel::time::Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
    #[belongs_to]
    pub contact: BelongsTo<Contact>,
}

impl AccountScoped for SpecialDate {
    const ACCOUNT_ID: Column<Self, i64> = SpecialDate::account_id;
}

impl HasUuid for SpecialDate {
    const UUID: Column<Self, Option<String>> = SpecialDate::uuid;
}

impl Hooks for SpecialDate {
    async fn creating(special_date: &mut Draft<Self>) -> laravel::Result<()> {
        match special_date.get(SpecialDate::contact_id) {
            Some(contact_id) => touch_contact(*contact_id).await,
            None => Ok(()),
        }
    }

    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        touch_contact(self.contact_id).await
    }

    async fn deleting(&self) -> laravel::Result<()> {
        touch_contact(self.contact_id).await
    }
}

/// Set the contact's `updated_at` to now, as Eloquent's `touchOwners()` does.
async fn touch_contact(contact_id: i64) -> laravel::Result<()> {
    db::table("contacts")
        .filter(col("id").eq(contact_id))
        .update(values! { updated_at: crate::models::now() })
        .await?;
    Ok(())
}

impl SpecialDate {
    /// Create the special date of a contact for an actual date: PHP's
    /// `(new SpecialDate)->setToContact($contact)->createFromDate($year, $month, $day)`.
    ///
    /// A `year` of `0` means the year is unknown: the date gets the current year (in UTC) and
    /// [`is_year_unknown`](Self::is_year_unknown). A day or month past the end runs into the
    /// next one, as with Carbon (`2017-02-30` is March 2).
    ///
    /// # Errors
    ///
    /// Fails when the date is out of range, or the insert fails.
    pub async fn create_from_date(
        account_id: i64,
        contact_id: i64,
        year: i16,
        month: i8,
        day: i8,
    ) -> laravel::Result<Self> {
        let is_year_unknown = year == 0;
        let year = if is_year_unknown {
            laravel::now().year()
        } else {
            year
        };
        let date = overflowing_date(year, month, day)?;
        create!(SpecialDate {
            account_id,
            contact_id,
            is_year_unknown,
            date,
        })
        .await
    }

    /// Create the special date of a contact for an `age` in years: January 1 of the year `age`
    /// years ago in the user's `timezone` (UTC for `None` or an unknown name). PHP's
    /// `(new SpecialDate)->setToContact($contact)->createFromAge($age)`.
    ///
    /// # Errors
    ///
    /// Fails when the year is out of range, or the insert fails.
    pub async fn create_from_age(
        account_id: i64,
        contact_id: i64,
        age: i16,
        timezone: Option<&str>,
    ) -> laravel::Result<Self> {
        let zone = timezone
            .and_then(|name| TimeZone::get(name).ok())
            .unwrap_or(TimeZone::UTC);
        let year = laravel::now().with_time_zone(zone).year() - age;
        let date = Date::new(year, 1, 1)?;
        create!(SpecialDate {
            account_id,
            contact_id,
            is_age_based: true,
            date,
        })
        .await
    }

    /// The date: "May 21, 2001", or "May 21" when the year is unknown, in `locale`. PHP's
    /// `toShortString()`.
    pub fn to_short_string(&self, locale: &str) -> String {
        let date = self.zoned();
        if self.is_year_unknown {
            date::short_date_without_year(&date, locale)
        } else {
            date::short_date(&date, locale)
        }
    }

    /// The whole years between the date and now, or `None` when the year is unknown: PHP's
    /// `getAge()`.
    pub fn age(&self) -> Option<i64> {
        if self.is_year_unknown {
            return None;
        }
        let span = self
            .zoned()
            .until((Unit::Year, &laravel::now()))
            .unwrap_or_default();
        Some(i64::from(span.get_years()).abs())
    }

    /// Midnight of the date in UTC, as PHP's date cast reads it.
    fn zoned(&self) -> ZonedDateTime {
        self.date
            .to_datetime(Time::midnight())
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap_or_else(|_| laravel::now())
    }
}

/// The date `day` days into month `month` of `year`, counting past the ends of months and years
/// as PHP's `DateTime::setDate()` does.
fn overflowing_date(year: i16, month: i8, day: i8) -> laravel::Result<Date> {
    Ok(civil::date(year, 1, 1)
        .checked_add(i64::from(month - 1).months())?
        .checked_add(i64::from(day - 1).days())?)
}

#[cfg(test)]
mod tests {
    use super::overflowing_date;
    use laravel::time::civil::date;

    #[test]
    fn dates_past_the_end_of_a_month_run_into_the_next() -> laravel::Result<()> {
        assert_eq!(overflowing_date(2019, 10, 10)?, date(2019, 10, 10));
        assert_eq!(overflowing_date(2017, 2, 30)?, date(2017, 3, 2));
        assert_eq!(overflowing_date(2016, 2, 29)?, date(2016, 2, 29));
        assert_eq!(overflowing_date(2017, 13, 1)?, date(2018, 1, 1));
        assert_eq!(overflowing_date(2017, 3, 0)?, date(2017, 2, 28));
        Ok(())
    }
}
