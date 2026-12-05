use axum::extract::State;
use axum::{Extension, Json};
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utoipa::ToSchema;

use crate::AppState;
use crate::access::{Access, Role};
use crate::barcodes::{self, LookupError, Product};
use crate::db::games::{self, BarcodeCopy};
use crate::domain;
use crate::error::{ApiError, ApiPath, ApiResult, ErrorBody};

#[derive(Debug, Serialize, ToSchema)]
pub struct BarcodeLookup {
    /// The code as digits.
    pub barcode: String,
    /// Copies in the collection with this barcode.
    pub copies: Vec<BarcodeCopy>,
    pub product: Option<Product>,
    pub lookup: LookupOutcome,
    /// Lookups the database still allows, when it said.
    pub lookups_left: Option<u32>,
    /// With `limited`, when the database takes lookups again, when it said.
    pub resumes_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LookupOutcome {
    /// A copy has the code, so the database was not asked.
    InCollection,
    Found,
    NotFound,
    /// No copy has the code. Only managers, who add copies, look codes up,
    /// which keeps viewers from spending the database's daily limit.
    NotInCollection,
    /// `external_services` is off.
    Offline,
    /// The database is over its lookup limit.
    Limited,
    /// The database could not be reached or gave an answer it should not.
    Failed,
}

#[utoipa::path(
    get, path = "/barcodes/{code}", tag = "barcodes", operation_id = "lookUpBarcode",
    params(("code" = String, Path, description = "UPC or EAN")),
    responses(
        (status = OK, body = BarcodeLookup),
        (status = UNPROCESSABLE_ENTITY, description = "`invalid_barcode`", body = ErrorBody),
    )
)]
pub async fn look_up(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
    ApiPath(code): ApiPath<String>,
) -> ApiResult<Json<BarcodeLookup>> {
    let barcode = domain::barcode(&code).ok_or(ApiError::invalid("invalid_barcode", "barcode"))?;
    let copies = games::with_barcode(&state.db, &barcode).await?;
    let mut answer = BarcodeLookup {
        barcode,
        copies,
        product: None,
        lookup: LookupOutcome::InCollection,
        lookups_left: None,
        resumes_at: None,
    };
    if !answer.copies.is_empty() {
        return Ok(Json(answer));
    }
    answer.lookup = if access.role != Role::Manager {
        LookupOutcome::NotInCollection
    } else if !state.config.external_services {
        LookupOutcome::Offline
    } else if let Some(until) = state.barcode_pause.until() {
        answer.resumes_at = Some(rfc3339(until));
        LookupOutcome::Limited
    } else {
        match barcodes::lookup(&state.http, &state.config.barcode_url, &answer.barcode).await {
            Ok(found) => {
                answer.product = found.product;
                answer.lookups_left = found.lookups_left;
                if answer.product.is_some() {
                    LookupOutcome::Found
                } else {
                    LookupOutcome::NotFound
                }
            }
            Err(LookupError::Limited(until)) => {
                tracing::info!(resumes_at = ?until, "barcode database lookup limit reached");
                if let Some(until) = until {
                    state.barcode_pause.set(until);
                }
                answer.resumes_at = until.map(rfc3339);
                LookupOutcome::Limited
            }
            Err(err) => {
                tracing::warn!(error = %err, "barcode lookup failed");
                LookupOutcome::Failed
            }
        }
    };
    Ok(Json(answer))
}

fn rfc3339(at: OffsetDateTime) -> String {
    at.format(&Rfc3339).expect("a UTC time formats")
}
