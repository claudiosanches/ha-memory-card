//! Names the product behind a UPC or EAN through UPCitemdb.

use std::sync::Mutex;
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{HeaderMap, RETRY_AFTER};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::api::input::{NAME_MAX, TITLE_MAX, cut};

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Product {
    /// As the database lists it, often with the platform, such as
    /// "Super Mario Odyssey - Nintendo Switch".
    pub title: String,
    pub brand: Option<String>,
}

#[derive(Debug)]
pub struct Lookup {
    /// `None` when the database does not know the code.
    pub product: Option<Product>,
    /// Lookups the database still allows, when it says.
    pub lookups_left: Option<u32>,
}

#[derive(Debug, thiserror::Error)]
pub enum LookupError {
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    /// Over its limit, with when it takes lookups again if it said.
    #[error("the barcode database's lookup limit is reached")]
    Limited(Option<OffsetDateTime>),
    #[error("the barcode database answered {0}")]
    Status(StatusCode),
    #[error("the barcode database's answer is larger than expected")]
    TooLarge,
    #[error("the barcode database's answer is not what was asked for: {0}")]
    Json(#[from] serde_json::Error),
}

/// An answer lists a handful of products.
const ANSWER_MAX: usize = 1024 * 1024;

/// The free plan's limit is daily, so no wait is believed past a day.
const WAIT_MAX: time::Duration = time::Duration::DAY;

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    title: String,
    brand: Option<String>,
}

pub async fn lookup(http: &reqwest::Client, url: &str, code: &str) -> Result<Lookup, LookupError> {
    // `code` is digits only, so it needs no escaping.
    let response = http
        .get(format!("{url}?upc={code}"))
        .timeout(Duration::from_secs(10))
        .send()
        .await?;
    let lookups_left =
        header(response.headers(), "x-ratelimit-remaining").and_then(|value| value.parse().ok());
    match response.status() {
        StatusCode::TOO_MANY_REQUESTS => {
            let resumes = resumes_at(response.headers(), OffsetDateTime::now_utc());
            return Err(LookupError::Limited(resumes));
        }
        // UPCitemdb answers both for codes it has never seen.
        StatusCode::NOT_FOUND | StatusCode::BAD_REQUEST => {
            return Ok(Lookup {
                product: None,
                lookups_left,
            });
        }
        status if !status.is_success() => return Err(LookupError::Status(status)),
        _ => {}
    }
    let bytes = crate::http::body(response, ANSWER_MAX)
        .await?
        .ok_or(LookupError::TooLarge)?;
    let answer: Answer = serde_json::from_slice(&bytes)?;
    let product = answer
        .items
        .into_iter()
        .find(|item| !item.title.trim().is_empty())
        .map(|item| Product {
            title: cut::<TITLE_MAX>(item.title.trim().to_owned()),
            brand: item
                .brand
                .map(|b| cut::<NAME_MAX>(b.trim().to_owned()))
                .filter(|b| !b.is_empty()),
        });
    Ok(Lookup {
        product,
        lookups_left,
    })
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    Some(headers.get(name)?.to_str().ok()?.trim())
}

/// From `Retry-After` in seconds, which UPCitemdb sends with a fraction, or
/// else `X-RateLimit-Reset` in Unix time.
fn resumes_at(headers: &HeaderMap, now: OffsetDateTime) -> Option<OffsetDateTime> {
    let wait = header(headers, RETRY_AFTER.as_str())
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
        .map(|seconds| time::Duration::seconds_f64(seconds.min(WAIT_MAX.as_seconds_f64())));
    let at = match wait {
        Some(wait) => now + wait,
        None => header(headers, "x-ratelimit-reset")
            .and_then(|value| value.parse::<i64>().ok())
            .and_then(|stamp| OffsetDateTime::from_unix_timestamp(stamp).ok())?,
    };
    (at > now).then(|| at.min(now + WAIT_MAX))
}

/// Until when lookups are skipped after the database refused for its limit.
#[derive(Debug, Default)]
pub struct Pause(Mutex<Option<OffsetDateTime>>);

impl Pause {
    pub fn until(&self) -> Option<OffsetDateTime> {
        let now = OffsetDateTime::now_utc();
        self.0
            .lock()
            .expect("barcode pause lock")
            .filter(|until| *until > now)
    }

    pub fn set(&self, until: OffsetDateTime) {
        *self.0.lock().expect("barcode pause lock") = Some(until);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(name, value)| (name.parse().unwrap(), value.parse().unwrap()))
            .collect()
    }

    const NOW: OffsetDateTime = datetime!(2026-12-05 12:00 UTC);

    #[test]
    fn resumes_after_the_wait_it_names() {
        let at = resumes_at(&headers(&[("retry-after", "90.5")]), NOW);
        assert_eq!(at, Some(datetime!(2026-12-05 12:01:30.5 UTC)));
    }

    #[test]
    fn falls_back_to_the_reset_time() {
        let reset = datetime!(2026-12-05 16:30 UTC).unix_timestamp().to_string();
        for retry in ["", "soon", "-5", "NaN", "inf"] {
            let at = resumes_at(
                &headers(&[("retry-after", retry), ("x-ratelimit-reset", &reset)]),
                NOW,
            );
            assert_eq!(at, Some(datetime!(2026-12-05 16:30 UTC)), "{retry:?}");
        }
    }

    #[test]
    fn waits_no_longer_than_a_day() {
        let at = resumes_at(&headers(&[("retry-after", "1e300")]), NOW);
        assert_eq!(at, Some(NOW + WAIT_MAX));
        let far = (NOW + time::Duration::days(30))
            .unix_timestamp()
            .to_string();
        let at = resumes_at(&headers(&[("x-ratelimit-reset", &far)]), NOW);
        assert_eq!(at, Some(NOW + WAIT_MAX));
    }

    #[test]
    fn a_reset_in_the_past_or_missing_says_nothing() {
        let past = (NOW - time::Duration::HOUR).unix_timestamp().to_string();
        assert_eq!(
            resumes_at(&headers(&[("x-ratelimit-reset", &past)]), NOW),
            None
        );
        assert_eq!(resumes_at(&HeaderMap::new(), NOW), None);
    }
}
