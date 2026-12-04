use kelvin_engine::ax::{AxError, DEFAULT_RADIUS_MM, Place, Query};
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Local {
    #[serde(default, rename = "box")]
    area: Option<[f64; 4]>,
    #[serde(default)]
    near: Option<Place>,
    #[serde(default)]
    radius: Option<f64>,
    #[serde(default)]
    parts: Vec<String>,
    #[serde(default)]
    per_rule: Option<usize>,
}

pub(crate) fn drc_local(engine: &Engine, args: Local) -> Result<Value, Failure> {
    let ax = engine.ax();
    let scope = ax.scope(args.area, args.near.as_ref(), args.radius, &args.parts).map_err(|error| failed("kelvin.drc.local", error))?;
    ax.drc(&scope, args.per_rule.unwrap_or(usize::MAX)).map(plain).map_err(|error| failed("kelvin.drc.local", error))
}
