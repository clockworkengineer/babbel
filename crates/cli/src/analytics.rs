//! Data profiling (`babbel stats`) and cross-format relational join (`babbel join`) engines.

use std::collections::HashMap;

use babbel::core::Value;
use clap::ValueEnum;

use crate::io::CliError;

// ============================================================================
// 1. Columnar Statistical Profiler (`babbel stats`)
// ============================================================================

pub fn compute_stats(val: &Value, filter_cols: Option<&[String]>) -> Result<Value, CliError> {
    let rows: Vec<&Value> = match val {
        Value::Array(items) => items.iter().collect(),
        Value::Object(_) => vec![val],
        _ => {
            return Err(CliError::Usage(
                "'stats' requires an array of objects or an object".into(),
            ));
        }
    };

    if rows.is_empty() {
        return Ok(Value::Array(Vec::new()));
    }

    let columns: Vec<String> = if let Some(cols) = filter_cols {
        cols.to_vec()
    } else {
        let mut h = Vec::new();
        for row in &rows {
            if let Value::Object(entries) = row {
                for (k, _) in entries {
                    if !h.contains(k) {
                        h.push(k.clone());
                    }
                }
            }
        }
        h
    };

    let mut stat_rows = Vec::with_capacity(columns.len());
    for col in &columns {
        let mut count: usize = 0;
        let mut nulls: usize = 0;
        let mut nums: Vec<f64> = Vec::new();
        let mut freq: HashMap<String, usize> = HashMap::new();
        let mut type_counts: HashMap<&'static str, usize> = HashMap::new();

        for row in &rows {
            let v = row.get(col).unwrap_or(&Value::Null);
            count += 1;
            match v {
                Value::Null => nulls += 1,
                Value::Bool(b) => {
                    *type_counts.entry("bool").or_insert(0) += 1;
                    *freq
                        .entry(if *b { "true" } else { "false" }.to_string())
                        .or_insert(0) += 1;
                }
                Value::Integer(i) => {
                    *type_counts.entry("int").or_insert(0) += 1;
                    nums.push(*i as f64);
                    *freq.entry(i.to_string()).or_insert(0) += 1;
                }
                Value::Float(f) => {
                    *type_counts.entry("float").or_insert(0) += 1;
                    if f.is_finite() {
                        nums.push(*f);
                    }
                    *freq.entry(f.to_string()).or_insert(0) += 1;
                }
                Value::String(s) => {
                    *type_counts.entry("string").or_insert(0) += 1;
                    *freq.entry(s.clone()).or_insert(0) += 1;
                }
                Value::Bytes(_) => {
                    *type_counts.entry("bytes").or_insert(0) += 1;
                }
                Value::Array(_) => {
                    *type_counts.entry("array").or_insert(0) += 1;
                }
                Value::Object(_) => {
                    *type_counts.entry("object").or_insert(0) += 1;
                }
            }
        }

        let dominant_type = if type_counts.is_empty() {
            "null"
        } else if type_counts.len() == 1 {
            *type_counts.keys().next().unwrap()
        } else if type_counts.len() == 2
            && type_counts.contains_key("int")
            && type_counts.contains_key("float")
        {
            "number"
        } else {
            "mixed"
        };

        let unique = freq.len();
        let top = freq
            .into_iter()
            .max_by(|(ka, ca), (kb, cb)| ca.cmp(cb).then_with(|| kb.cmp(ka)))
            .map(|(k, c)| format!("{} ({})", k, c))
            .unwrap_or_default();

        let (min_v, max_v, mean_v, stddev_v, p50_v, p95_v) = if !nums.is_empty() {
            nums.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let n = nums.len() as f64;
            let min = nums[0];
            let max = nums[nums.len() - 1];
            let mean = nums.iter().sum::<f64>() / n;
            let variance = nums.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
            let stddev = variance.sqrt();
            let p50 = percentile(&nums, 0.50);
            let p95 = percentile(&nums, 0.95);
            (
                Value::Float(round2(min)),
                Value::Float(round2(max)),
                Value::Float(round2(mean)),
                Value::Float(round2(stddev)),
                Value::Float(round2(p50)),
                Value::Float(round2(p95)),
            )
        } else {
            (
                Value::Null,
                Value::Null,
                Value::Null,
                Value::Null,
                Value::Null,
                Value::Null,
            )
        };

        stat_rows.push(Value::Object(vec![
            ("column".into(), Value::String(col.clone())),
            ("type".into(), Value::String(dominant_type.into())),
            ("count".into(), Value::Integer(count as i128)),
            ("nulls".into(), Value::Integer(nulls as i128)),
            ("unique".into(), Value::Integer(unique as i128)),
            ("min".into(), min_v),
            ("max".into(), max_v),
            ("mean".into(), mean_v),
            ("stddev".into(), stddev_v),
            ("p50".into(), p50_v),
            ("p95".into(), p95_v),
            ("top".into(), Value::String(top)),
        ]));
    }

    Ok(Value::Array(stat_rows))
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

// ============================================================================
// 2. Cross-Format Relational Join (`babbel join`)
// ============================================================================

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum JoinKind {
    #[default]
    Inner,
    Left,
    Right,
    Outer,
}

fn scalar_join_key(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::Bool(b) => Some(if *b { "true" } else { "false" }.to_string()),
        Value::Integer(i) => Some(i.to_string()),
        Value::Float(f) => Some(f.to_string()),
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

fn merge_row_objects(
    left: Option<&[(String, Value)]>,
    right: Option<&[(String, Value)]>,
    right_key: &str,
    right_prefix: &str,
) -> Value {
    let mut out: Vec<(String, Value)> = Vec::new();
    if let Some(l) = left {
        out.extend(l.iter().cloned());
    }
    if let Some(r) = right {
        for (rk, rv) in r {
            if left.is_some() && rk == right_key && out.iter().any(|(lk, _)| lk == rk) {
                continue;
            }
            let target_key = if out.iter().any(|(lk, _)| lk == rk) {
                format!("{}{}", right_prefix, rk)
            } else {
                rk.clone()
            };
            out.push((target_key, rv.clone()));
        }
    }
    Value::Object(out)
}

pub fn relational_join(
    left_val: &Value,
    right_val: &Value,
    left_key: &str,
    right_key: &str,
    how: JoinKind,
    right_prefix: &str,
) -> Result<Value, CliError> {
    let left_rows = left_val.as_array().ok_or_else(|| {
        CliError::Usage("left input to 'join' must be an array of objects".into())
    })?;
    let right_rows = right_val.as_array().ok_or_else(|| {
        CliError::Usage("right input to 'join' must be an array of objects".into())
    })?;

    // Build hash index on right table
    let mut right_index: HashMap<String, Vec<usize>> = HashMap::new();
    for (idx, row) in right_rows.iter().enumerate() {
        if let Some(k) = row.get(right_key).and_then(scalar_join_key) {
            right_index.entry(k).or_default().push(idx);
        }
    }

    let mut right_matched = vec![false; right_rows.len()];
    let mut joined: Vec<Value> = Vec::new();

    for lrow in left_rows {
        let l_entries = lrow.as_object();
        let key_opt = lrow.get(left_key).and_then(scalar_join_key);
        if let Some(indices) = key_opt.as_ref().and_then(|k| right_index.get(k)) {
            for &ridx in indices {
                right_matched[ridx] = true;
                joined.push(merge_row_objects(
                    l_entries,
                    right_rows[ridx].as_object(),
                    right_key,
                    right_prefix,
                ));
            }
        } else if matches!(how, JoinKind::Left | JoinKind::Outer) {
            joined.push(merge_row_objects(l_entries, None, right_key, right_prefix));
        }
    }

    if matches!(how, JoinKind::Right | JoinKind::Outer) {
        for (ridx, rrow) in right_rows.iter().enumerate() {
            if !right_matched[ridx] {
                joined.push(merge_row_objects(
                    None,
                    rrow.as_object(),
                    right_key,
                    right_prefix,
                ));
            }
        }
    }

    Ok(Value::Array(joined))
}
