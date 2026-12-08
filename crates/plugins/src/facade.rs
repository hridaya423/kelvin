use kelvin_engine::ax::{AxError, CheckArgs, DEFAULT_RADIUS_MM, Place, Query, facade_lengths};
use kelvin_engine::core::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Failure;
use crate::policy::Permission;

fn failed(target: &str, error: AxError) -> Failure {
    let fault = serde_json::to_value(error.error).ok().and_then(|value| value.as_str().map(|name| name.replace('_', " "))).unwrap_or_default();
    let target = match error.target {
        Some(own) => format!("{target} {own}"),
        None => target.to_string(),
    };
    Failure::new(&fault, target, error.cause, error.hint)
}

fn plain<T: Serialize>(value: T) -> Value {
    let mut value = serde_json::to_value(value).expect("facade replies serialize");
    if let Some(map) = value.as_object_mut() {
        map.remove("next");
    }
    value
}

fn parse<T: serde::de::DeserializeOwned>(target: &str, args: Value) -> Result<T, Failure> {
    serde_json::from_value(args).map_err(|error| Failure::new("bad arguments", target, error.to_string(), "kelvin.d.ts declares the options"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SummaryOf {
    #[serde(default)]
    of: Option<String>,
}

pub(crate) fn summary(engine: &Engine, args: SummaryOf) -> Result<Value, Failure> {
    let ax = engine.ax();
    match args.of {
        Some(name) => ax.inspect(&name).map(|(facts, _)| plain(facts)).map_err(|error| failed("kelvin.summary", error)),
        None => Ok(plain(ax.summary())),
    }
}

pub(crate) fn lengths(target: &str, args: Value) -> Result<Value, Failure> {
    facade_lengths(args).map_err(|error| failed(target, error))
}

pub(crate) fn find_needs(args: &Value) -> Permission {
    if args["kind"] == "symbol" { Permission::SchematicRead } else { Permission::BoardRead }
}

pub(crate) fn find(engine: &Engine, args: Value) -> Result<Value, Failure> {
    let mut query: Query = parse("kelvin.find", args)?;
    query.limit.get_or_insert(usize::MAX);
    engine.ax().find(&query).map(plain).map_err(|error| failed("kelvin.find", error))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ItemOf {
    id: String,
}

pub(crate) fn item(engine: &Engine, args: ItemOf) -> Result<Value, Failure> {
    let ax = engine.ax();
    let uuid = ax.id_named(&args.id).map_err(|error| failed("kelvin.item", error))?;
    if let Some((kind, row)) = ax.row_of(uuid).map_err(|error| failed("kelvin.item", error))? {
        let mut value = plain(row);
        value["kind"] = Value::from(kind.singular());
        value["id"] = Value::from(uuid.to_string());
        return Ok(value);
    }
    let id = uuid.to_string();
    let mut value = serde_json::json!({ "id": id, "properties_nm": crate::reads::properties(engine, &id)? });
    if let Some(kind) = engine.query("item", &serde_json::json!({ "id": id })).ok().and_then(|found| found["kind"].as_str().map(str::to_owned)) {
        value["kind"] = Value::from(kind);
    }
    Ok(value)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NearOf {
    place: Place,
    #[serde(default)]
    radius: Option<f64>,
    #[serde(default)]
    limit: Option<usize>,
}

pub(crate) fn near(engine: &Engine, args: NearOf) -> Result<Value, Failure> {
    engine.ax().near(&args.place, args.radius.unwrap_or(DEFAULT_RADIUS_MM), args.limit.unwrap_or(usize::MAX)).map(plain).map_err(|error| failed("kelvin.near", error))
}

pub(crate) fn drc_local(engine: &Engine, mut args: CheckArgs) -> Result<Value, Failure> {
    args.per_rule.get_or_insert(usize::MAX);
    engine.ax().check(&args).map(|job| plain(job.run_aside())).map_err(|error| failed("kelvin.drc.local", error))
}
