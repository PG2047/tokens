use anyhow::{ensure, Context, Result};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

use crate::device::{SubmitDevice, PRIVATE_DEVICE_NAME};

const PRIVATE_CLIENT_ID: &str = "synthetic";
const PRIVATE_PAYLOAD_VERSION: &str = "privacy-minimal-v1";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TokenBreakdown {
    input: i64,
    output: i64,
    cache_read: i64,
    cache_write: i64,
    reasoning: i64,
}

impl TokenBreakdown {
    fn collapsed(total: i64) -> Self {
        Self {
            input: total,
            output: 0,
            cache_read: 0,
            cache_write: 0,
            reasoning: 0,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelContribution {
    client: &'static str,
    model_id: String,
    tokens: TokenBreakdown,
    cost: f64,
    messages: i32,
}

#[derive(Serialize)]
struct Totals {
    tokens: i64,
    cost: f64,
    messages: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DailyContribution {
    date: String,
    totals: Totals,
    intensity: u8,
    token_breakdown: TokenBreakdown,
    clients: Vec<ModelContribution>,
}

#[derive(Serialize)]
struct DateRange {
    start: String,
    end: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportMeta {
    generated_at: &'static str,
    version: &'static str,
    date_range: DateRange,
}

#[derive(Serialize)]
struct Device {
    id: String,
    name: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    total_tokens: i64,
    total_cost: f64,
    total_days: i32,
    active_days: i32,
    average_per_day: f64,
    max_cost_in_single_day: f64,
    clients: Vec<&'static str>,
    models: Vec<String>,
}

#[derive(Serialize)]
struct Payload {
    meta: ExportMeta,
    device: Device,
    summary: Summary,
    years: Vec<Value>,
    contributions: Vec<DailyContribution>,
}

fn positive_token_total(tokens: &tokscale_core::TokenBreakdown) -> i64 {
    tokens
        .input
        .max(0)
        .saturating_add(tokens.output.max(0))
        .saturating_add(tokens.cache_read.max(0))
        .saturating_add(tokens.cache_write.max(0))
        .saturating_add(tokens.reasoning.max(0))
}

/// Build the only payload shape this fork is allowed to send.
///
/// The public service requires dated, per-model contribution rows and a stable
/// device bucket. Everything else is replaced with a constant, zero, or an
/// empty collection before serialization.
pub fn build_payload(
    graph: &tokscale_core::GraphResult,
    submit_device: &SubmitDevice,
) -> Result<Value> {
    let mut models = BTreeSet::new();
    let mut contributions = Vec::new();

    for day in &graph.contributions {
        let mut clients = Vec::new();
        for source in &day.clients {
            let total = positive_token_total(&source.tokens);
            if total == 0 {
                ensure!(
                    source.cost.abs() <= f64::EPSILON,
                    "privacy submit cannot represent tokenless cost for model {}",
                    source.model_id
                );
                continue;
            }
            ensure!(
                !source.model_id.trim().is_empty(),
                "privacy submit refuses an empty model id"
            );
            ensure!(
                source.cost.is_finite() && source.cost >= 0.0,
                "privacy submit refuses invalid cost for model {}",
                source.model_id
            );

            models.insert(source.model_id.clone());
            clients.push(ModelContribution {
                client: PRIVATE_CLIENT_ID,
                model_id: source.model_id.clone(),
                tokens: TokenBreakdown::collapsed(total),
                cost: source.cost,
                messages: 0,
            });
        }

        if clients.is_empty() {
            continue;
        }

        let tokens = clients
            .iter()
            .fold(0_i64, |sum, source| sum.saturating_add(source.tokens.input));
        let cost = clients.iter().map(|source| source.cost).sum::<f64>() + 0.0;
        ensure!(
            cost.is_finite() && cost >= 0.0,
            "privacy submit refuses invalid daily cost for {}",
            day.date
        );

        contributions.push(DailyContribution {
            date: day.date.clone(),
            totals: Totals {
                tokens,
                cost,
                messages: 0,
            },
            intensity: 0,
            token_breakdown: TokenBreakdown::collapsed(tokens),
            clients,
        });
    }

    let total_tokens = contributions
        .iter()
        .fold(0_i64, |sum, day| sum.saturating_add(day.totals.tokens));
    let total_cost = contributions.iter().map(|day| day.totals.cost).sum::<f64>() + 0.0;
    let active_days = contributions
        .iter()
        .filter(|day| day.totals.tokens > 0)
        .count() as i32;
    let max_cost_in_single_day = contributions
        .iter()
        .map(|day| day.totals.cost)
        .fold(0.0_f64, f64::max);

    let payload = Payload {
        meta: ExportMeta {
            generated_at: "",
            version: PRIVATE_PAYLOAD_VERSION,
            date_range: DateRange {
                start: graph.meta.date_range_start.clone(),
                end: graph.meta.date_range_end.clone(),
            },
        },
        device: Device {
            id: submit_device.id.clone(),
            name: PRIVATE_DEVICE_NAME,
        },
        summary: Summary {
            total_tokens,
            total_cost,
            total_days: contributions.len() as i32,
            active_days,
            average_per_day: if active_days > 0 {
                total_cost / f64::from(active_days)
            } else {
                0.0
            },
            max_cost_in_single_day,
            clients: vec![PRIVATE_CLIENT_ID],
            models: models.into_iter().collect(),
        },
        // The API requires the key, but accepts an empty array.
        years: Vec::new(),
        contributions,
    };

    let value = serde_json::to_value(payload).context("failed to serialize privacy payload")?;
    audit_payload(&value)?;
    Ok(value)
}

fn exact_keys(object: &Map<String, Value>, expected: &[&str], path: &str) -> Result<()> {
    let actual: BTreeSet<&str> = object.keys().map(String::as_str).collect();
    let expected: BTreeSet<&str> = expected.iter().copied().collect();
    ensure!(
        actual == expected,
        "privacy payload key mismatch at {path}: expected {expected:?}, got {actual:?}"
    );
    Ok(())
}

fn object_at<'a>(value: &'a Value, path: &str) -> Result<&'a Map<String, Value>> {
    value
        .as_object()
        .with_context(|| format!("privacy payload expected object at {path}"))
}

fn array_at<'a>(value: &'a Value, path: &str) -> Result<&'a Vec<Value>> {
    value
        .as_array()
        .with_context(|| format!("privacy payload expected array at {path}"))
}

fn audit_breakdown(value: &Value, path: &str) -> Result<i64> {
    let object = object_at(value, path)?;
    exact_keys(
        object,
        &["input", "output", "cacheRead", "cacheWrite", "reasoning"],
        path,
    )?;
    for key in ["output", "cacheRead", "cacheWrite", "reasoning"] {
        ensure!(
            object.get(key).and_then(Value::as_i64) == Some(0),
            "privacy payload requires {path}.{key}=0"
        );
    }
    object
        .get("input")
        .and_then(Value::as_i64)
        .filter(|value| *value >= 0)
        .with_context(|| format!("privacy payload expected non-negative {path}.input"))
}

/// Fail closed if a future edit adds metadata outside the reviewed schema.
fn audit_payload(payload: &Value) -> Result<()> {
    let root = object_at(payload, "$")?;
    exact_keys(
        root,
        &["meta", "device", "summary", "years", "contributions"],
        "$",
    )?;

    let meta = object_at(&root["meta"], "$.meta")?;
    exact_keys(meta, &["generatedAt", "version", "dateRange"], "$.meta")?;
    ensure!(
        meta["generatedAt"] == Value::String(String::new()),
        "privacy payload generatedAt must be blank"
    );
    ensure!(
        meta["version"] == Value::String(PRIVATE_PAYLOAD_VERSION.to_string()),
        "privacy payload version marker changed"
    );
    exact_keys(
        object_at(&meta["dateRange"], "$.meta.dateRange")?,
        &["start", "end"],
        "$.meta.dateRange",
    )?;

    let device = object_at(&root["device"], "$.device")?;
    exact_keys(device, &["id", "name"], "$.device")?;
    ensure!(
        device["name"] == Value::String(PRIVATE_DEVICE_NAME.to_string()),
        "privacy payload device name must be generic"
    );
    ensure!(
        device["id"].as_str().is_some_and(|id| {
            id.strip_prefix("dev_").is_some_and(|suffix| {
                suffix.len() == 32
                    && suffix
                        .chars()
                        .all(|character| character.is_ascii_hexdigit())
            })
        }),
        "privacy payload device id is invalid"
    );

    let summary = object_at(&root["summary"], "$.summary")?;
    exact_keys(
        summary,
        &[
            "totalTokens",
            "totalCost",
            "totalDays",
            "activeDays",
            "averagePerDay",
            "maxCostInSingleDay",
            "clients",
            "models",
        ],
        "$.summary",
    )?;
    ensure!(
        summary["clients"] == serde_json::json!([PRIVATE_CLIENT_ID]),
        "privacy payload summary client must be synthetic"
    );
    ensure!(
        array_at(&root["years"], "$.years")?.is_empty(),
        "privacy payload years must stay empty"
    );

    let days = array_at(&root["contributions"], "$.contributions")?;
    let mut calculated_tokens = 0_i64;
    let mut calculated_cost = 0.0_f64;
    for (day_index, day) in days.iter().enumerate() {
        let day_path = format!("$.contributions[{day_index}]");
        let day = object_at(day, &day_path)?;
        exact_keys(
            day,
            &["date", "totals", "intensity", "tokenBreakdown", "clients"],
            &day_path,
        )?;
        ensure!(
            day["intensity"].as_u64() == Some(0),
            "privacy payload intensity must be zero at {day_path}"
        );

        let totals_path = format!("{day_path}.totals");
        let totals = object_at(&day["totals"], &totals_path)?;
        exact_keys(totals, &["tokens", "cost", "messages"], &totals_path)?;
        ensure!(
            totals["messages"].as_i64() == Some(0),
            "privacy payload messages must be zero at {totals_path}"
        );
        let day_tokens = totals["tokens"]
            .as_i64()
            .filter(|value| *value >= 0)
            .with_context(|| format!("privacy payload invalid tokens at {totals_path}"))?;
        let day_cost = totals["cost"]
            .as_f64()
            .filter(|value| value.is_finite() && *value >= 0.0)
            .with_context(|| format!("privacy payload invalid cost at {totals_path}"))?;
        ensure!(
            audit_breakdown(
                &day["tokenBreakdown"],
                &format!("{day_path}.tokenBreakdown")
            )? == day_tokens,
            "privacy payload day token breakdown mismatch at {day_path}"
        );

        let clients_path = format!("{day_path}.clients");
        let clients = array_at(&day["clients"], &clients_path)?;
        let mut client_tokens = 0_i64;
        let mut client_cost = 0.0_f64;
        for (client_index, client) in clients.iter().enumerate() {
            let client_path = format!("{clients_path}[{client_index}]");
            let client = object_at(client, &client_path)?;
            exact_keys(
                client,
                &["client", "modelId", "tokens", "cost", "messages"],
                &client_path,
            )?;
            ensure!(
                client["client"] == Value::String(PRIVATE_CLIENT_ID.to_string()),
                "privacy payload client must be synthetic at {client_path}"
            );
            ensure!(
                client["modelId"]
                    .as_str()
                    .is_some_and(|model| !model.trim().is_empty()),
                "privacy payload model id is empty at {client_path}"
            );
            ensure!(
                client["messages"].as_i64() == Some(0),
                "privacy payload messages must be zero at {client_path}"
            );
            client_tokens = client_tokens.saturating_add(audit_breakdown(
                &client["tokens"],
                &format!("{client_path}.tokens"),
            )?);
            let cost = client["cost"]
                .as_f64()
                .filter(|value| value.is_finite() && *value >= 0.0)
                .with_context(|| format!("privacy payload invalid cost at {client_path}"))?;
            client_cost += cost;
        }
        ensure!(
            client_tokens == day_tokens,
            "privacy payload client token mismatch at {day_path}"
        );
        ensure!(
            (client_cost - day_cost).abs() <= 1e-9,
            "privacy payload client cost mismatch at {day_path}"
        );
        calculated_tokens = calculated_tokens.saturating_add(day_tokens);
        calculated_cost += day_cost;
    }

    ensure!(
        summary["totalTokens"].as_i64() == Some(calculated_tokens),
        "privacy payload summary token mismatch"
    );
    ensure!(
        summary["totalCost"]
            .as_f64()
            .is_some_and(|total| (total - calculated_cost).abs() <= 1e-9),
        "privacy payload summary cost mismatch"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokscale_core::{
        ClientContribution, DailyContribution as GraphDay, DailyTotals, DataSummary, GraphMeta,
        GraphResult, TimeMetrics, TokenBreakdown as GraphTokenBreakdown, YearSummary,
    };

    fn graph(model_id: &str) -> GraphResult {
        GraphResult {
            meta: GraphMeta {
                generated_at: "2026-07-23T01:02:03Z".to_string(),
                version: "3.1.0".to_string(),
                date_range_start: "2026-07-22".to_string(),
                date_range_end: "2026-07-22".to_string(),
                processing_time_ms: 123,
            },
            summary: DataSummary {
                total_tokens: 100,
                total_cost: 1.25,
                total_days: 1,
                active_days: 1,
                average_per_day: 1.25,
                max_cost_in_single_day: 1.25,
                clients: vec!["codex".to_string()],
                models: vec![model_id.to_string()],
            },
            years: vec![YearSummary {
                year: "2026".to_string(),
                total_tokens: 100,
                total_cost: 1.25,
                range_start: "2026-01-01".to_string(),
                range_end: "2026-12-31".to_string(),
            }],
            contributions: vec![GraphDay {
                date: "2026-07-22".to_string(),
                totals: DailyTotals {
                    tokens: 100,
                    cost: 1.25,
                    messages: 7,
                },
                intensity: 4,
                token_breakdown: GraphTokenBreakdown {
                    input: 30,
                    output: 20,
                    cache_read: 40,
                    cache_write: 5,
                    reasoning: 5,
                },
                clients: vec![ClientContribution {
                    client: "codex".to_string(),
                    model_id: model_id.to_string(),
                    provider_id: "openai".to_string(),
                    tokens: GraphTokenBreakdown {
                        input: 30,
                        output: 20,
                        cache_read: 40,
                        cache_write: 5,
                        reasoning: 5,
                    },
                    cost: 1.25,
                    messages: 7,
                }],
                active_time_ms: Some(99_000),
            }],
            time_metrics: Some(TimeMetrics {
                total_active_time_ms: 99_000,
                total_wall_time_ms: 120_000,
                longest_continuous_ms: 88_000,
                max_concurrent_sessions: 2,
                session_count: 3,
            }),
            subagents: None,
            today_work_time: None,
        }
    }

    #[test]
    fn emits_only_reviewed_public_leaderboard_fields() {
        let payload = build_payload(
            &graph("gpt-5.6-sol"),
            &SubmitDevice {
                id: "dev_00000000000000000000000000000000".to_string(),
                name: Some("Leaky-Hostname".to_string()),
            },
        )
        .unwrap();

        assert_eq!(
            payload["device"],
            serde_json::json!({
                "id": "dev_00000000000000000000000000000000",
                "name": "Private device"
            })
        );
        assert_eq!(payload["meta"]["generatedAt"], "");
        assert_eq!(payload["meta"]["version"], PRIVATE_PAYLOAD_VERSION);
        assert_eq!(payload["years"], serde_json::json!([]));
        assert_eq!(
            payload["summary"]["clients"],
            serde_json::json!(["synthetic"])
        );
        assert_eq!(
            payload["summary"]["models"],
            serde_json::json!(["gpt-5.6-sol"])
        );

        let source = &payload["contributions"][0]["clients"][0];
        assert_eq!(source["client"], "synthetic");
        assert_eq!(source["modelId"], "gpt-5.6-sol");
        assert_eq!(
            source["tokens"],
            serde_json::json!({
                "input": 100,
                "output": 0,
                "cacheRead": 0,
                "cacheWrite": 0,
                "reasoning": 0
            })
        );
        assert_eq!(source["cost"], 1.25);
        assert_eq!(source["messages"], 0);

        let serialized = serde_json::to_string(&payload).unwrap();
        for forbidden in [
            "providerId",
            "provenance",
            "activeTimeMs",
            "timeMetrics",
            "mcpServers",
            "clientManifest",
            "timestampMs",
            "generated_at",
            "Leaky-Hostname",
            "codex",
            "openai",
        ] {
            assert!(
                !serialized.contains(forbidden),
                "forbidden value or key leaked: {forbidden}"
            );
        }
    }

    #[test]
    fn distinct_devices_keep_distinct_opaque_buckets_without_names() {
        let source = graph("gpt-5.6-sol");
        let first = build_payload(
            &source,
            &SubmitDevice {
                id: "dev_11111111111111111111111111111111".to_string(),
                name: None,
            },
        )
        .unwrap();
        let second = build_payload(
            &source,
            &SubmitDevice {
                id: "dev_22222222222222222222222222222222".to_string(),
                name: None,
            },
        )
        .unwrap();

        assert_ne!(first["device"]["id"], second["device"]["id"]);
        assert_eq!(first["device"]["name"], "Private device");
        assert_eq!(second["device"]["name"], "Private device");
    }

    #[test]
    fn refuses_an_empty_model_id() {
        let error = build_payload(
            &graph(""),
            &SubmitDevice {
                id: "dev_00000000000000000000000000000000".to_string(),
                name: None,
            },
        )
        .unwrap_err();

        assert!(error.to_string().contains("empty model id"));
    }

    #[test]
    fn refuses_to_silently_drop_tokenless_cost() {
        let mut source = graph("premium-tool-call");
        source.contributions[0].clients[0].tokens = GraphTokenBreakdown::default();
        source.contributions[0].clients[0].cost = 2.05;

        let error = build_payload(
            &source,
            &SubmitDevice {
                id: "dev_00000000000000000000000000000000".to_string(),
                name: None,
            },
        )
        .unwrap_err();

        assert!(error.to_string().contains("tokenless cost"));
    }

    #[test]
    fn audit_fails_closed_on_an_unreviewed_key() {
        let mut payload = build_payload(
            &graph("gpt-5.6-sol"),
            &SubmitDevice {
                id: "dev_00000000000000000000000000000000".to_string(),
                name: None,
            },
        )
        .unwrap();
        payload
            .as_object_mut()
            .unwrap()
            .insert("mcpServers".to_string(), serde_json::json!(["secret"]));

        assert!(audit_payload(&payload)
            .unwrap_err()
            .to_string()
            .contains("key mismatch"));
    }
}
