use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenBreakdown {
    input: i64,
    output: i64,
    cache_read: i64,
    cache_write: i64,
    reasoning: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceContribution {
    client: String,
    model_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_id: Option<String>,
    tokens: TokenBreakdown,
    cost: f64,
    messages: i32,
}

#[derive(Serialize)]
pub struct DailyTotals {
    tokens: i64,
    cost: f64,
    messages: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyContribution {
    date: String,
    totals: DailyTotals,
    intensity: u8,
    token_breakdown: TokenBreakdown,
    clients: Vec<SourceContribution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    active_time_ms: Option<i64>,
}

#[derive(Serialize)]
pub struct DateRange {
    start: String,
    end: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearSummary {
    year: String,
    total_tokens: i64,
    total_cost: f64,
    range: DateRange,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    total_tokens: i64,
    pub total_cost: f64,
    total_days: i32,
    active_days: i32,
    average_per_day: f64,
    max_cost_in_single_day: f64,
    pub clients: Vec<String>,
    pub models: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMeta {
    generated_at: String,
    version: String,
    date_range: DateRange,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeMetrics {
    total_active_time_ms: i64,
    longest_continuous_ms: i64,
    max_concurrent_sessions: u32,
    session_count: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphExport {
    meta: ExportMeta,
    pub summary: Summary,
    years: Vec<YearSummary>,
    pub contributions: Vec<DailyContribution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time_metrics: Option<TimeMetrics>,
}

pub fn build(graph: &tokscale_core::GraphResult) -> GraphExport {
    GraphExport {
        meta: ExportMeta {
            generated_at: graph.meta.generated_at.clone(),
            version: graph.meta.version.clone(),
            date_range: DateRange {
                start: graph.meta.date_range_start.clone(),
                end: graph.meta.date_range_end.clone(),
            },
        },
        summary: Summary {
            total_tokens: graph.summary.total_tokens,
            total_cost: graph.summary.total_cost,
            total_days: graph.summary.total_days,
            active_days: graph.summary.active_days,
            average_per_day: graph.summary.average_per_day,
            max_cost_in_single_day: graph.summary.max_cost_in_single_day,
            clients: graph.summary.clients.clone(),
            models: graph.summary.models.clone(),
        },
        years: graph
            .years
            .iter()
            .map(|year| YearSummary {
                year: year.year.clone(),
                total_tokens: year.total_tokens,
                total_cost: year.total_cost,
                range: DateRange {
                    start: year.range_start.clone(),
                    end: year.range_end.clone(),
                },
            })
            .collect(),
        contributions: graph
            .contributions
            .iter()
            .map(|day| DailyContribution {
                date: day.date.clone(),
                totals: DailyTotals {
                    tokens: day.totals.tokens,
                    cost: day.totals.cost,
                    messages: day.totals.messages,
                },
                intensity: day.intensity,
                token_breakdown: TokenBreakdown {
                    input: day.token_breakdown.input,
                    output: day.token_breakdown.output,
                    cache_read: day.token_breakdown.cache_read,
                    cache_write: day.token_breakdown.cache_write,
                    reasoning: day.token_breakdown.reasoning,
                },
                clients: day
                    .clients
                    .iter()
                    .map(|source| SourceContribution {
                        client: source.client.clone(),
                        model_id: source.model_id.clone(),
                        provider_id: if source.provider_id.is_empty() {
                            None
                        } else {
                            Some(source.provider_id.clone())
                        },
                        tokens: TokenBreakdown {
                            input: source.tokens.input,
                            output: source.tokens.output,
                            cache_read: source.tokens.cache_read,
                            cache_write: source.tokens.cache_write,
                            reasoning: source.tokens.reasoning,
                        },
                        cost: source.cost,
                        messages: source.messages,
                    })
                    .collect(),
                active_time_ms: day.active_time_ms,
            })
            .collect(),
        time_metrics: graph.time_metrics.as_ref().map(|metrics| TimeMetrics {
            total_active_time_ms: metrics.total_active_time_ms,
            longest_continuous_ms: metrics.longest_continuous_ms,
            max_concurrent_sessions: metrics.max_concurrent_sessions,
            session_count: metrics.session_count,
        }),
    }
}
