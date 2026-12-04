use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::fetch::{Freshness, Request};
use super::{Fetcher, PartError, PartNumber, file_safe_name};
use crate::project::backup::sha256_hex;

pub const SEARCH_URL: &str = "https://jlcpcb.com/api/overseas-pcb-order/v1/shoppingCart/smtGood/selectSmtComponentList";
pub const SEARCH_LIMIT: usize = 50;
const NO_DRAWING_BRAND: &str = "JLCPCB Assembly";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceBreak {
    pub from: u64,
    pub usd: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartData {
    pub number: String,
    pub mpn: String,
    pub manufacturer: String,
    pub package: String,
    pub category: String,
    pub description: String,
    pub datasheet: String,
    pub stock: u64,
    pub basic: bool,
    pub prices: Vec<PriceBreak>,
    pub url: String,
}

impl PartData {
    pub fn unit_price(&self) -> Option<f64> {
        self.prices.first().map(|price| price.usd)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchResult {
    pub total: u64,
    pub parts: Vec<PartData>,
    pub stale: bool,
}

pub fn search(fetcher: &Fetcher, query: &str, limit: usize) -> Result<SearchResult, PartError> {
    let query = query.trim();
    if query.is_empty() {
        return Err(PartError::BadNumber(String::new()));
    }
    let limit = limit.clamp(1, SEARCH_LIMIT);
    let body = json!({ "keyword": query, "pageSize": SEARCH_LIMIT, "currentPage": 1 }).to_string();
    let slug: String = file_safe_name(&query.to_lowercase()).chars().take(40).collect();
    let digest: String = sha256_hex(body.as_bytes()).chars().take(12).collect();
    let key = format!("search/{slug}-{digest}.json");
    let what = format!("the search for {query:?}");
    let (mut result, fetched) = fetcher.fetch(&key, &what, Freshness::Day, Request::PostJson(SEARCH_URL, &body), |bytes| parse_search(bytes, &what))?;
    result.stale = fetched.stale_since.is_some();
    result.parts.truncate(limit);
    Ok(result)
}

pub fn part_data(fetcher: &Fetcher, number: &PartNumber) -> Result<Option<(PartData, bool)>, PartError> {
    let body = json!({ "keyword": number.as_str(), "pageSize": 10, "currentPage": 1 }).to_string();
    let key = format!("data/{number}.json");
    let what = format!("stock and price of {number}");
    let (result, fetched) = fetcher.fetch(&key, &what, Freshness::Day, Request::PostJson(SEARCH_URL, &body), |bytes| parse_search(bytes, &what))?;
    Ok(result.parts.into_iter().find(|part| part.number == number.as_str()).map(|part| (part, fetched.stale_since.is_some())))
}

pub fn parse_search(bytes: &[u8], what: &str) -> Result<SearchResult, PartError> {
    let bad = |message: &str| PartError::BadResponse { what: what.to_string(), message: message.to_string() };
    let root: Value = serde_json::from_slice(bytes).map_err(|error| bad(&error.to_string()))?;
    if root["code"].as_i64() != Some(200) {
        return Err(bad(root["message"].as_str().unwrap_or("the reply carries no code 200")));
    }
    let page = &root["data"]["componentPageInfo"];
    let list = page["list"].as_array().ok_or_else(|| bad("the reply has no part list"))?;
    Ok(SearchResult { total: page["total"].as_u64().unwrap_or(list.len() as u64), parts: list.iter().filter_map(part_of).collect(), stale: false })
}

fn part_of(entry: &Value) -> Option<PartData> {
    let text = |key: &str| entry[key].as_str().unwrap_or_default().trim().to_string();
    let number = PartNumber::parse(&text("componentCode")).ok()?.as_str().to_string();
    if text("componentBrandEn") == NO_DRAWING_BRAND {
        return None;
    }
    let mut prices: Vec<PriceBreak> = entry["componentPrices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|price| Some(PriceBreak { from: price["startNumber"].as_u64()?, usd: price["productPrice"].as_f64()? }))
        .collect();
    prices.sort_by_key(|price| price.from);
    let datasheet = [text("dataManualUrl"), text("dataManualOfficialLink")].into_iter().find(|url| url.starts_with("http")).unwrap_or_default();
    Some(PartData {
        number,
        mpn: text("componentModelEn"),
        manufacturer: text("componentBrandEn"),
        package: text("componentSpecificationEn"),
        category: text("componentTypeEn"),
        description: text("describe"),
        datasheet,
        stock: entry["stockCount"].as_u64().unwrap_or(0),
        basic: entry["componentLibraryType"].as_str() == Some("base"),
        prices,
        url: text("lcscGoodsUrl"),
    })
}
