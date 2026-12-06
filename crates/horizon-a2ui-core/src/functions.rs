//! Renderer-side functions: the Basic Catalog's validators, formatters and logic, plus any the host registers.
//! `formatString`, `openUrl` and `@index` need the evaluator and live in [`crate::eval`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::{Map, Value, json};

use crate::data_model::resolve as resolve_path;
use crate::error::{A2uiError, Result};
use crate::eval::{Effect, Mode, Scope};
use crate::expression::number_from_f64;
use crate::regex_subset::regex_test;

/// What a function sees besides its arguments.
pub struct CallContext<'a> {
    pub surface_id: &'a str,
    /// The surface's data model.
    pub data: &'a Value,
    pub scope: &'a Scope,
    pub mode: Mode,
    pub(crate) effects: Option<&'a RefCell<Vec<Effect>>>,
}

impl CallContext<'_> {
    /// Writes `value` at `path` (relative to the call's scope) once the action finishes. Only actions may write;
    /// elsewhere this is an expression error.
    pub fn write(&self, path: &str, value: Value) -> Result<()> {
        let Some(effects) = self.effects.filter(|_| self.mode == Mode::Action) else {
            return Err(A2uiError::expression("Only actions may write to the data model"));
        };
        let path = resolve_path(&self.scope.path, path);
        effects.borrow_mut().push(Effect::Write { surface_id: self.surface_id.to_owned(), path, value });
        Ok(())
    }
}

/// A renderer function over resolved arguments.
pub type FunctionImpl = Rc<dyn Fn(&Map<String, Value>, &CallContext) -> Result<Value>>;

/// The functions this renderer can execute, by name. A call runs here only when the catalog it resolves to declares
/// the name; otherwise it is routed to the agent (`callAgentFunction`).
#[derive(Clone)]
pub struct Functions {
    by_name: HashMap<String, FunctionImpl>,
}

/// Names [`crate::eval`] implements itself.
pub const CONTEXT_FUNCTIONS: [&str; 2] = ["formatString", "openUrl"];

impl Default for Functions {
    /// The Basic Catalog's functions.
    fn default() -> Self {
        let mut functions = Functions { by_name: HashMap::new() };
        let basic: [(&str, fn(&Map<String, Value>) -> Result<Value>); 12] = [
            ("required", required),
            ("regex", regex),
            ("length", length),
            ("numeric", numeric),
            ("email", email),
            ("formatNumber", format_number),
            ("formatCurrency", format_currency),
            ("formatDate", format_date),
            ("pluralize", pluralize),
            ("and", and),
            ("or", or),
            ("not", not),
        ];
        for (name, function) in basic {
            functions.register(name, move |args, _| function(args));
        }
        functions
    }
}

impl Functions {
    /// Adds or replaces a renderer function (a host capability such as `getScreenResolution`, or a local action that
    /// writes to the data model through [`CallContext::write`]). The catalog must declare it for calls to run it.
    pub fn register(
        &mut self,
        name: impl Into<String>,
        function: impl Fn(&Map<String, Value>, &CallContext) -> Result<Value> + 'static,
    ) {
        self.by_name.insert(name.into(), Rc::new(function));
    }

    pub fn get(&self, name: &str) -> Option<&FunctionImpl> {
        self.by_name.get(name)
    }

    /// Whether `name` runs on the renderer (a registered function or one the evaluator implements).
    pub fn has(&self, name: &str) -> bool {
        self.by_name.contains_key(name) || CONTEXT_FUNCTIONS.contains(&name)
    }
}

/// `DynamicBoolean` coercion: booleans as is, a `ValidationResult` by `valid`, `"true"`/`"false"` in any case,
/// numbers other than 0; everything else is false.
pub fn to_bool(value: &Value) -> bool {
    match value {
        Value::Bool(value) => *value,
        Value::Object(object) => object.get("valid").and_then(Value::as_bool).unwrap_or(false),
        Value::String(text) => text.eq_ignore_ascii_case("true"),
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        _ => false,
    }
}

/// Interpolation text: `null` → empty, objects and arrays as compact JSON, numbers in their shortest form.
pub fn to_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Bool(value) => value.to_string(),
        Value::Number(number) => number_text(number),
        other => other.to_string(),
    }
}

fn number_text(number: &serde_json::Number) -> String {
    match number.as_f64() {
        Some(value) if number.is_f64() && value.fract() == 0.0 && value.abs() < 1e21 => format!("{value:.0}"),
        _ => number.to_string(),
    }
}

/// A number from a number or numeric string.
pub fn to_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok().filter(|value: &f64| value.is_finite()),
        Value::Bool(value) => Some(f64::from(u8::from(*value))),
        _ => None,
    }
}

fn arg<'a>(args: &'a Map<String, Value>, name: &str) -> &'a Value {
    args.get(name).unwrap_or(&Value::Null)
}

fn valid(valid: bool) -> Value {
    json!({ "valid": valid })
}

fn required(args: &Map<String, Value>) -> Result<Value> {
    let value = arg(args, "value");
    let empty = value.is_null() || value.as_str() == Some("") || value.as_array().is_some_and(Vec::is_empty);
    Ok(valid(!empty))
}

fn regex(args: &Map<String, Value>) -> Result<Value> {
    let pattern = to_text(arg(args, "pattern"));
    let value = to_text(arg(args, "value"));
    regex_test(&pattern, &value).map(valid).map_err(|error| A2uiError::expression(error.to_string()))
}

fn length(args: &Map<String, Value>) -> Result<Value> {
    let len = match arg(args, "value") {
        Value::Array(items) => items.len(),
        Value::Null => 0,
        other => to_text(other).chars().count(),
    } as f64;
    let min = to_number(arg(args, "min"));
    let max = to_number(arg(args, "max"));
    Ok(valid(min.is_none_or(|min| len >= min) && max.is_none_or(|max| len <= max)))
}

fn numeric(args: &Map<String, Value>) -> Result<Value> {
    let Some(value) = to_number(arg(args, "value")) else { return Ok(valid(false)) };
    let bound = |name: &str| match arg(args, name) {
        Value::Null => Some(None),
        other => to_number(other).map(Some),
    };
    let (Some(min), Some(max)) = (bound("min"), bound("max")) else { return Ok(valid(false)) };
    Ok(valid(min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)))
}

/// `^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$`
fn email(args: &Map<String, Value>) -> Result<Value> {
    let text = to_text(arg(args, "value"));
    let ok = text.split_once('@').is_some_and(|(local, domain)| {
        let local_ok = !local.is_empty() && local.chars().all(|c| c.is_ascii_alphanumeric() || "._%+-".contains(c));
        let domain_ok = domain.rsplit_once('.').is_some_and(|(host, tld)| {
            !host.is_empty()
                && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
                && tld.len() >= 2
                && tld.chars().all(|c| c.is_ascii_alphabetic())
        });
        local_ok && domain_ok
    });
    if ok {
        return Ok(valid(true));
    }
    Ok(json!({
        "valid": false,
        "code": "INVALID_EMAIL",
        "message": "Please enter a valid email address (e.g. user@example.com).",
        "severity": "error",
    }))
}

fn decimals_arg(args: &Map<String, Value>) -> Result<Option<usize>> {
    match arg(args, "decimals") {
        Value::Null => Ok(None),
        other => to_number(other)
            .filter(|decimals| (0.0..=20.0).contains(decimals))
            .map(|decimals| Some(decimals as usize))
            .ok_or_else(|| A2uiError::expression("decimals must be a number from 0 to 20")),
    }
}

fn grouping_arg(args: &Map<String, Value>) -> bool {
    match arg(args, "grouping") {
        Value::Null => true,
        other => to_bool(other),
    }
}

fn format_number(args: &Map<String, Value>) -> Result<Value> {
    let value = to_number(arg(args, "value")).ok_or_else(|| A2uiError::expression("formatNumber needs a number"))?;
    let text = match decimals_arg(args)? {
        Some(decimals) => fixed(value, decimals),
        // `Intl.NumberFormat` defaults: up to three fraction digits, trailing zeros dropped.
        None => {
            let text = fixed(value, 3);
            let text =
                if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_owned() } else { text };
            if text == "-0" { "0".to_owned() } else { text }
        }
    };
    Ok(Value::String(if grouping_arg(args) { group(&text) } else { text }))
}

fn format_currency(args: &Map<String, Value>) -> Result<Value> {
    let value = to_number(arg(args, "value")).ok_or_else(|| A2uiError::expression("formatCurrency needs a number"))?;
    let currency = match arg(args, "currency") {
        Value::Null => "USD".to_owned(),
        other => to_text(other).to_uppercase(),
    };
    let (symbol, default_decimals) = match currency.as_str() {
        "USD" => ("$", 2),
        "EUR" => ("€", 2),
        "GBP" => ("£", 2),
        "JPY" => ("¥", 0),
        "CNY" => ("CN¥", 2),
        "INR" => ("₹", 2),
        "KRW" => ("₩", 0),
        "CAD" => ("CA$", 2),
        "AUD" => ("A$", 2),
        _ => ("", 2),
    };
    let decimals = decimals_arg(args)?.unwrap_or(default_decimals);
    let text = fixed(value.abs(), decimals);
    let text = if grouping_arg(args) { group(&text) } else { text };
    let sign = if value < 0.0 && text.chars().any(|c| c.is_ascii_digit() && c != '0') { "-" } else { "" };
    // CLDR `currencySpacing`: an alphabetic symbol (a bare ISO code) is followed by a no-break space.
    let symbol = if symbol.is_empty() { format!("{currency}\u{a0}") } else { symbol.to_owned() };
    Ok(Value::String(format!("{sign}{symbol}{text}")))
}

/// `value` with exactly `decimals` fraction digits, ties rounded away from zero like `Intl.NumberFormat`.
fn fixed(value: f64, decimals: usize) -> String {
    let long = format!("{:.*}", decimals + 30, value.abs());
    let (int_part, fraction) = long.split_once('.').expect("fixed has a point");
    let kept = &fraction[..decimals];
    let rest = &fraction[decimals..];
    let round_up = rest.as_bytes()[0] >= b'5';
    let mut digits: Vec<u8> = int_part.bytes().chain(kept.bytes()).collect();
    if round_up {
        let mut index = digits.len();
        loop {
            if index == 0 {
                digits.insert(0, b'1');
                break;
            }
            index -= 1;
            if digits[index] == b'9' {
                digits[index] = b'0';
            } else {
                digits[index] += 1;
                break;
            }
        }
    }
    let split = digits.len() - decimals;
    let mut text = String::from_utf8(digits[..split].to_vec()).expect("ascii");
    if decimals > 0 {
        text.push('.');
        text.push_str(std::str::from_utf8(&digits[split..]).expect("ascii"));
    }
    let zero = text.bytes().all(|b| b == b'0' || b == b'.');
    if value < 0.0 && !zero { format!("-{text}") } else { text }
}

/// Inserts `,` every three integer digits.
fn group(text: &str) -> String {
    let (sign, rest) = text.strip_prefix('-').map_or(("", text), |rest| ("-", rest));
    let (int_part, fraction) = rest.split_once('.').map_or((rest, None), |(int, fraction)| (int, Some(fraction)));
    let mut grouped = String::with_capacity(text.len() + int_part.len() / 3);
    for (index, c) in int_part.chars().enumerate() {
        if index > 0 && (int_part.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    match fraction {
        Some(fraction) => format!("{sign}{grouped}.{fraction}"),
        None => format!("{sign}{grouped}"),
    }
}

/// A parsed ISO 8601 date or date-time, kept in the offset it was written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateTime {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub millisecond: u32,
    /// Minutes east of UTC; `None` for a local (offset-less) time, read as UTC.
    pub offset_minutes: Option<i64>,
}

impl DateTime {
    /// `YYYY-MM-DD`, optionally `THH:MM[:SS[.fff]]` and `Z` or `±HH:MM`. Impossible dates are rejected.
    pub fn parse(text: &str) -> Option<DateTime> {
        let text = text.trim();
        let (date, time) = match text.split_once(['T', 't', ' ']) {
            Some((date, time)) => (date, Some(time)),
            None => (text, None),
        };
        let mut parts = date.splitn(3, '-');
        let year: i64 = digits(parts.next()?, 4)?.parse().ok()?;
        let month: u32 = digits(parts.next()?, 2)?.parse().ok()?;
        let day: u32 = digits(parts.next()?, 2)?.parse().ok()?;
        if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
            return None;
        }
        let mut value =
            DateTime { year, month, day, hour: 0, minute: 0, second: 0, millisecond: 0, offset_minutes: None };
        let Some(time) = time else { return Some(value) };
        let (clock, offset) = if let Some(clock) = time.strip_suffix(['Z', 'z']) {
            (clock, Some(0))
        } else if let Some(position) = time.rfind(['+', '-']) {
            let (clock, zone) = time.split_at(position);
            let sign = if zone.starts_with('-') { -1 } else { 1 };
            let (hours, minutes) = zone[1..].split_once(':').unwrap_or((&zone[1..], "00"));
            let hours: i64 = digits(hours, 2)?.parse().ok()?;
            let minutes: i64 = digits(minutes, 2)?.parse().ok()?;
            (clock, Some(sign * (hours * 60 + minutes)))
        } else {
            (time, None)
        };
        let (clock, fraction) =
            clock.split_once('.').map_or((clock, None), |(clock, fraction)| (clock, Some(fraction)));
        let mut fields = clock.split(':');
        value.hour = digits(fields.next()?, 2)?.parse().ok()?;
        value.minute = digits(fields.next()?, 2)?.parse().ok()?;
        value.second = fields.next().map_or(Some(0), |second| digits(second, 2)?.parse().ok())?;
        if fields.next().is_some() || value.hour > 23 || value.minute > 59 || value.second > 59 {
            return None;
        }
        if let Some(fraction) = fraction {
            if fraction.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let millis: String = fraction.chars().chain("000".chars()).take(3).collect();
            value.millisecond = millis.parse().ok()?;
        }
        value.offset_minutes = offset;
        Some(value)
    }

    /// Days since 1970-01-01 of the written date (proleptic Gregorian).
    fn days(&self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    /// 0 = Monday.
    pub fn weekday(&self) -> usize {
        (self.days() + 3).rem_euclid(7) as usize
    }

    /// `Date.prototype.toISOString()`: the UTC instant with milliseconds.
    pub fn to_iso_utc(&self) -> String {
        let minutes =
            self.days() * 1440 + i64::from(self.hour) * 60 + i64::from(self.minute) - self.offset_minutes.unwrap_or(0);
        let (days, minute_of_day) = (minutes.div_euclid(1440), minutes.rem_euclid(1440));
        let (year, month, day) = civil_from_days(days);
        format!(
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
            minute_of_day / 60,
            minute_of_day % 60,
            self.second,
            self.millisecond
        )
    }
}

fn digits(text: &str, len: usize) -> Option<&str> {
    (text.len() == len && text.bytes().all(|b| b.is_ascii_digit())).then_some(text)
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Howard Hinnant's `days_from_civil`.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let month = i64::from(month);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// TR35 tokens `yyyy yy MMMM MMM MM M EEEE E dd d HH H hh h mm ss a`, in the written offset; `ISO` gives the UTC
/// instant. An unparseable or impossible date formats as `""`.
fn format_date(args: &Map<String, Value>) -> Result<Value> {
    let format = match arg(args, "format") {
        Value::Null => "yyyy-MM-dd".to_owned(),
        other => to_text(other),
    };
    let Some(date) = DateTime::parse(&to_text(arg(args, "value"))) else { return Ok(Value::String(String::new())) };
    if format == "ISO" {
        return Ok(Value::String(date.to_iso_utc()));
    }
    const TOKENS: [&str; 17] =
        ["yyyy", "yy", "MMMM", "MMM", "MM", "M", "EEEE", "E", "dd", "d", "HH", "H", "hh", "h", "mm", "ss", "a"];
    let hour12 = if date.hour % 12 == 0 { 12 } else { date.hour % 12 };
    let mut out = String::new();
    let mut rest = format.as_str();
    while !rest.is_empty() {
        let Some(token) = TOKENS.iter().find(|token| rest.starts_with(**token)) else {
            let c = rest.chars().next().expect("not empty");
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        };
        let month = MONTHS[date.month as usize - 1];
        let text = match *token {
            "yyyy" => date.year.to_string(),
            "yy" => format!("{:02}", date.year.rem_euclid(100)),
            "MMMM" => month.to_owned(),
            "MMM" => month[..3].to_owned(),
            "MM" => format!("{:02}", date.month),
            "M" => date.month.to_string(),
            "EEEE" => DAYS[date.weekday()].to_owned(),
            "E" => DAYS[date.weekday()][..3].to_owned(),
            "dd" => format!("{:02}", date.day),
            "d" => date.day.to_string(),
            "HH" => format!("{:02}", date.hour),
            "H" => date.hour.to_string(),
            "hh" => format!("{hour12:02}"),
            "h" => hour12.to_string(),
            "mm" => format!("{:02}", date.minute),
            "ss" => format!("{:02}", date.second),
            _ => (if date.hour < 12 { "AM" } else { "PM" }).to_owned(),
        };
        out.push_str(&text);
        rest = &rest[token.len()..];
    }
    Ok(Value::String(out))
}

/// Explicit `zero`/`one`/`two` win for 0, 1 and 2; otherwise the English plural category (`one` for exactly 1),
/// falling back to `other`.
fn pluralize(args: &Map<String, Value>) -> Result<Value> {
    let value = to_number(arg(args, "value")).unwrap_or(0.0);
    let category = match value {
        0.0 if args.contains_key("zero") => "zero",
        1.0 if args.contains_key("one") => "one",
        2.0 if args.contains_key("two") => "two",
        1.0 => "one",
        _ => "other",
    };
    let text = args.get(category).filter(|value| !value.is_null()).or_else(|| args.get("other"));
    Ok(Value::String(text.map(to_text).unwrap_or_default()))
}

fn bool_list(args: &Map<String, Value>, name: &str) -> Result<Vec<bool>> {
    match arg(args, "values") {
        Value::Array(values) if values.len() >= 2 => Ok(values.iter().map(to_bool).collect()),
        _ => Err(A2uiError::expression(format!("{name} requires at least 2 values"))),
    }
}

fn and(args: &Map<String, Value>) -> Result<Value> {
    Ok(Value::Bool(bool_list(args, "and")?.into_iter().all(|value| value)))
}

fn or(args: &Map<String, Value>) -> Result<Value> {
    Ok(Value::Bool(bool_list(args, "or")?.into_iter().any(|value| value)))
}

fn not(args: &Map<String, Value>) -> Result<Value> {
    Ok(Value::Bool(!to_bool(arg(args, "value"))))
}

/// The URL `openUrl` may open: `http:`/`https:` (also `mailto:`, `tel:`), after trimming. Other schemes are an
/// expression error, so `javascript:` and `file:` never reach the platform.
pub fn checked_url(url: &Value) -> Result<Option<String>> {
    let Some(url) = url.as_str().map(str::trim).filter(|url| !url.is_empty()) else { return Ok(None) };
    let scheme = url.split_once(':').map(|(scheme, _)| scheme.to_ascii_lowercase());
    match scheme.as_deref() {
        Some("http" | "https") if url[url.find(':').expect("has scheme") + 1..].starts_with("//") => {
            Ok(Some(url.to_owned()))
        }
        Some("mailto" | "tel") => Ok(Some(url.to_owned())),
        _ => Err(A2uiError::expression(format!("Unsupported URL scheme in '{url}'"))),
    }
}

/// `number_from_f64` for function results.
pub fn number(value: f64) -> Value {
    Value::Number(number_from_f64(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(function: fn(&Map<String, Value>) -> Result<Value>, args: Value) -> Value {
        function(args.as_object().unwrap()).unwrap()
    }

    #[test]
    fn formats_numbers_like_intl() {
        assert_eq!(call(format_number, json!({"value": 1234.567, "decimals": 2})), json!("1,234.57"));
        assert_eq!(call(format_number, json!({"value": 1234.5, "decimals": 0, "grouping": false})), json!("1235"));
        assert_eq!(call(format_number, json!({"value": 1234567.891})), json!("1,234,567.891"));
        assert_eq!(call(format_currency, json!({"value": -1234.5, "currency": "usd"})), json!("-$1,234.50"));
        assert_eq!(call(format_currency, json!({"value": 5, "currency": "CHF"})), json!("CHF\u{a0}5.00"));
    }

    #[test]
    fn formats_dates_in_written_offset() {
        let date = |value: &str, format: &str| call(format_date, json!({"value": value, "format": format}));
        assert_eq!(date("2026-09-04T23:30:00-05:00", "yyyy-MM-dd HH:mm"), json!("2026-09-04 23:30"));
        assert_eq!(date("2026-09-04T23:30:00-05:00", "ISO"), json!("2026-09-05T04:30:00.000Z"));
        assert_eq!(date("2026-09-04", "EEEE, MMMM d"), json!("Friday, September 4"));
        assert_eq!(date("2026-02-30", "yyyy"), json!(""));
        assert_eq!(date("2026-09-04T13:05:00Z", "h:mm a"), json!("1:05 PM"));
    }

    #[test]
    fn coerces_booleans() {
        assert!(to_bool(&json!({"valid": true})) && to_bool(&json!("TRUE")) && to_bool(&json!(2)));
        assert!(!to_bool(&json!("yes")) && !to_bool(&json!(0)) && !to_bool(&json!({})) && !to_bool(&Value::Null));
    }
}
