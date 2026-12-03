//! Dates and times as Chromium shows them in `<input type="date">`, `"time"` and `"datetime-local"`, which the web
//! renderer's DateTimeInput is: the locale's short patterns (Foundation's `NSDateFormatter` short styles, which
//! Chromium's `LocaleMac` reads), every number zero-padded and the year in full (Blink's date-time edit fields):
//! `24.12.2026` in de-DE, `12/24/2026, 02:30 PM` in en-US. The data model keeps ISO 8601; [`DateLocale::parse`] reads
//! the shown form or ISO back.
//!
//! The locale is `HORIZON_LOCALE` (a BCP 47 tag or a POSIX name; what the parity runs pin), else the system's: on
//! macOS the current `NSLocale` with the user's region settings (`en_US@rg=rozzzz` formats as Romania does, as
//! Chromium does when its language is the system's), elsewhere `sys-locale`'s first locale.

use std::sync::LazyLock;

use crate::functions::DateTime;

/// What a DateTimeInput edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MomentKind {
    Date,
    Time,
    DateTime,
}

impl MomentKind {
    /// The input `enableDate` / `enableTime` ask for (neither: a date).
    pub fn of(enable_date: bool, enable_time: bool) -> MomentKind {
        match (enable_date, enable_time) {
            (true, true) => MomentKind::DateTime,
            (false, true) => MomentKind::Time,
            _ => MomentKind::Date,
        }
    }
}

/// One locale's short patterns (TR35), as macOS 15's `NSDateFormatter` gives them: `glue` joins a date (`{1}`) and a
/// time (`{0}`); `am` and `pm` are its day periods.
struct Row {
    tag: &'static str,
    date: &'static str,
    time: &'static str,
    glue: &'static str,
    am: &'static str,
    pm: &'static str,
}

impl Row {
    fn language(&self) -> &str {
        self.tag.split('-').next().unwrap_or_default()
    }

    fn region(&self) -> &str {
        self.tag.rsplit('-').next().unwrap_or_default()
    }
}

const fn row(
    tag: &'static str,
    date: &'static str,
    time: &'static str,
    glue: &'static str,
    am: &'static str,
    pm: &'static str,
) -> Row {
    Row { tag, date, time, glue, am, pm }
}

/// A language's first row is the one its bare tag takes (`de` is `de-DE`), a region's first the one its region
/// settings take (`rg=ch` is `de-CH`). The first row is the fallback.
const ROWS: &[Row] = &[
    row("en-US", "M/d/yy", "h:mm a", "{1}, {0}", "AM", "PM"),
    row("en-GB", "dd/MM/y", "HH:mm", "{1}, {0}", "am", "pm"),
    row("en-CA", "y-MM-dd", "h:mm a", "{1}, {0}", "AM", "PM"),
    row("en-AU", "d/M/y", "h:mm a", "{1}, {0}", "am", "pm"),
    row("en-IN", "dd/MM/yy", "h:mm a", "{1}, {0}", "AM", "PM"),
    row("en-IE", "dd/MM/y", "HH:mm", "{1}, {0}", "a.m.", "p.m."),
    row("en-NZ", "dd/MM/y", "h:mm a", "{1}, {0}", "AM", "PM"),
    row("en-ZA", "y/MM/dd", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("de-DE", "dd.MM.yy", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("de-CH", "dd.MM.yy", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("de-AT", "dd.MM.yy", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("fr-FR", "dd/MM/y", "HH:mm", "{1} {0}", "AM", "PM"),
    row("fr-CA", "y-MM-dd", "HH:mm", "{1} {0}", "a.m.", "p.m."),
    row("fr-CH", "dd.MM.yy", "HH:mm", "{1} {0}", "AM", "PM"),
    row("nl-NL", "dd-MM-y", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("nl-BE", "d/MM/y", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("fr-BE", "d/MM/yy", "HH:mm", "{1} {0}", "AM", "PM"),
    row("it-IT", "dd/MM/yy", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("it-CH", "dd.MM.yy", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("es-ES", "d/M/yy", "H:mm", "{1}, {0}", "a.\u{a0}m.", "p.\u{a0}m."),
    row("es-MX", "dd/MM/yy", "h:mm a", "{1}, {0}", "a.m.", "p.m."),
    row("es-US", "M/d/yy", "h:mm a", "{1}, {0}", "a.m.", "p.m."),
    row("pt-BR", "dd/MM/y", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("pt-PT", "dd/MM/yy", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("ro-RO", "dd.MM.y", "HH:mm", "{1}, {0}", "a.m.", "p.m."),
    row("pl-PL", "d.MM.y", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("cs-CZ", "dd.MM.y", "H:mm", "{1} {0}", "dop.", "odp."),
    row("sk-SK", "d.M.y", "H:mm", "{1} {0}", "AM", "PM"),
    row("hu-HU", "y. MM. dd.", "H:mm", "{1} {0}", "de.", "du."),
    row("sl-SI", "d. M. yy", "HH:mm", "{1}, {0}", "dop.", "pop."),
    row("hr-HR", "dd.MM.y.", "HH:mm", "{1} {0}", "AM", "PM"),
    row("sr-RS", "d. M. y.", "HH:mm", "{1} {0}", "AM", "PM"),
    row("bg-BG", "d.MM.yy 'г'.", "H:mm", "{1}, {0}", "AM", "PM"),
    row("sv-SE", "y-MM-dd", "HH:mm", "{1} {0}", "fm", "em"),
    row("da-DK", "dd.MM.y", "HH.mm", "{1}, {0}", "AM", "PM"),
    row("nb-NO", "dd.MM.y", "HH:mm", "{1}, {0}", "am", "pm"),
    row("fi-FI", "d.M.y", "H.mm", "{1} 'klo' {0}", "ap.", "ip."),
    row("et-EE", "dd.MM.yy", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("lv-LV", "dd.MM.yy", "HH:mm", "{1} {0}", "priekšp.", "pēcp."),
    row("lt-LT", "y-MM-dd", "HH:mm", "{1} {0}", "priešpiet", "popiet"),
    row("el-GR", "d/M/yy", "h:mm a", "{1}, {0}", "πμ", "μμ"),
    row("tr-TR", "d.MM.y", "HH:mm", "{1} {0}", "ÖÖ", "ÖS"),
    row("ru-RU", "dd.MM.y", "HH:mm", "{1}, {0}", "AM", "PM"),
    row("uk-UA", "dd.MM.yy", "HH:mm", "{1}, {0}", "дп", "пп"),
    row("he-IL", "d.M.y", "H:mm", "{1}, {0}", "לפ׳", "אח׳"),
    row("ja-JP", "y/MM/dd", "H:mm", "{1} {0}", "午前", "午後"),
    row("zh-CN", "y/M/d", "HH:mm", "{1} {0}", "上午", "下午"),
    row("ko-KR", "y. M. d.", "a h:mm", "{1} {0}", "오전", "오후"),
    row("id-ID", "dd/MM/yy", "HH.mm", "{1}, {0}", "AM", "PM"),
    row("vi-VN", "d/M/yy", "HH:mm", "{0} {1}", "SA", "CH"),
];

/// How a locale shows dates and times in Chromium's inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateLocale {
    date: &'static str,
    time: &'static str,
    glue: &'static str,
    am: &'static str,
    pm: &'static str,
}

impl DateLocale {
    /// The process's locale: `HORIZON_LOCALE`, else the system's (read once).
    pub fn system() -> DateLocale {
        static SYSTEM: LazyLock<DateLocale> = LazyLock::new(|| {
            let pinned = std::env::var("HORIZON_LOCALE").ok().filter(|tag| !tag.trim().is_empty());
            DateLocale::for_tag(&pinned.or_else(system_tag).unwrap_or_default())
        });
        *SYSTEM
    }

    /// `tag`'s patterns: BCP 47 (`de-DE`, `en-US-u-rg-rozzzz`) or POSIX/Apple (`de_DE.UTF-8`, `en_US@rg=rozzzz`). The
    /// date and time patterns follow the region (its region settings, else the tag's own region when the table has
    /// no row for the pair, as `en-RO` formats as Romania does on macOS); the glue and day periods the language. An
    /// unknown language is en-US's.
    pub fn for_tag(tag: &str) -> DateLocale {
        let tag = Tag::parse(tag);
        let language = ROWS.iter().find(|row| row.language() == tag.language);
        let exact = tag.region.as_deref().and_then(|region| find(&tag.language, region));
        let speaker = exact.or(language).unwrap_or(&ROWS[0]);
        let format_region = tag.format_region.as_deref().or(tag.region.as_deref().filter(|_| exact.is_none()));
        let formats =
            format_region.and_then(|region| ROWS.iter().find(|row| row.region() == region)).unwrap_or(speaker);
        DateLocale { date: formats.date, time: formats.time, glue: speaker.glue, am: speaker.am, pm: speaker.pm }
    }

    /// `iso` (`2026-12-24`, `14:30`, `2026-12-24T14:30`, seconds optional) as the input shows it; `None` when it is not
    /// a moment of that kind. Seconds show when they are not zero.
    pub fn format(&self, kind: MomentKind, iso: &str) -> Option<String> {
        let moment = Moment::iso(kind, iso)?;
        let mut out = String::new();
        for token in self.tokens(kind, moment.second != 0) {
            match token {
                Token::Text(text) => out.push_str(&text),
                Token::Field(Field::Year) => out.push_str(&format!("{:04}", moment.year)),
                Token::Field(Field::Month) => out.push_str(&format!("{:02}", moment.month)),
                Token::Field(Field::Day) => out.push_str(&format!("{:02}", moment.day)),
                Token::Field(Field::Hour24) => out.push_str(&format!("{:02}", moment.hour)),
                Token::Field(Field::Hour12) => {
                    out.push_str(&format!("{:02}", if moment.hour % 12 == 0 { 12 } else { moment.hour % 12 }));
                }
                Token::Field(Field::Minute) => out.push_str(&format!("{:02}", moment.minute)),
                Token::Field(Field::Second) => out.push_str(&format!("{:02}", moment.second)),
                Token::Field(Field::DayPeriod) => out.push_str(if moment.hour < 12 { self.am } else { self.pm }),
            }
        }
        Some(out)
    }

    /// What the user typed as the data model's ISO 8601 (`2026-12-24`, `14:30`, `2026-12-24T14:30`): the shown form
    /// (any separators, numbers in the pattern's order, 1–2 digits but a 4-digit year, the day period in any case or
    /// left out for a 24-hour time) or ISO. `None` when it is neither.
    pub fn parse(&self, kind: MomentKind, text: &str) -> Option<String> {
        let text = text.trim();
        Moment::iso(kind, text).or_else(|| self.read(kind, text)).map(|moment| moment.to_iso(kind))
    }

    /// The empty input's text, as Chromium's: `dd.mm.yyyy`, `--:-- --`.
    pub fn placeholder(&self, kind: MomentKind) -> String {
        let period = self.am.chars().count().max(self.pm.chars().count());
        let mut out = String::new();
        for token in self.tokens(kind, false) {
            match token {
                Token::Text(text) => out.push_str(&text),
                Token::Field(Field::Year) => out.push_str("yyyy"),
                Token::Field(Field::Month) => out.push_str("mm"),
                Token::Field(Field::Day) => out.push_str("dd"),
                Token::Field(Field::DayPeriod) => out.extend(std::iter::repeat_n('-', period)),
                Token::Field(_) => out.push_str("--"),
            }
        }
        out
    }

    fn pattern(&self, kind: MomentKind) -> String {
        match kind {
            MomentKind::Date => self.date.to_owned(),
            MomentKind::Time => self.time.to_owned(),
            MomentKind::DateTime => self.glue.replace("{1}", self.date).replace("{0}", self.time),
        }
    }

    /// The pattern's fields and literal text; with `seconds`, a seconds field after the minutes, set off as the
    /// minutes are from the hours (Chromium's medium time).
    fn tokens(&self, kind: MomentKind, seconds: bool) -> Vec<Token> {
        let mut tokens = tokens(&self.pattern(kind));
        if seconds && let Some(minute) = tokens.iter().position(|token| *token == Token::Field(Field::Minute)) {
            let separator = match minute.checked_sub(1).map(|at| &tokens[at]) {
                Some(Token::Text(text)) => text.clone(),
                _ => ":".to_owned(),
            };
            tokens.splice(minute + 1..minute + 1, [Token::Text(separator), Token::Field(Field::Second)]);
        }
        tokens
    }

    fn read(&self, kind: MomentKind, text: &str) -> Option<Moment> {
        let tokens = self.tokens(kind, false);
        let mut rest = text.to_lowercase();
        let mut pm = None;
        if tokens.contains(&Token::Field(Field::DayPeriod)) {
            for (symbol, is_pm) in [(self.pm, true), (self.am, false)] {
                let symbol = symbol.to_lowercase();
                if let Some(at) = rest.find(&symbol) {
                    rest.replace_range(at..at + symbol.len(), " ");
                    pm = Some(is_pm);
                    break;
                }
            }
        }
        // A pattern's words (`klo`, `г`) are separators too.
        for token in &tokens {
            if let Token::Text(text) = token {
                for word in text.split(|c: char| !c.is_alphabetic()).filter(|word| !word.is_empty()) {
                    rest = rest.replacen(&word.to_lowercase(), " ", 1);
                }
            }
        }
        let mut numbers = Vec::new();
        for run in rest.split(|c: char| !c.is_ascii_digit()) {
            if !run.is_empty() {
                numbers.push(run);
            }
        }
        if rest.chars().any(|c| c.is_alphanumeric() && !c.is_ascii_digit()) {
            return None;
        }
        let fields: Vec<Field> = tokens
            .iter()
            .filter_map(|token| match token {
                Token::Field(field) if *field != Field::DayPeriod => Some(*field),
                _ => None,
            })
            .collect();
        let seconds = kind != MomentKind::Date && numbers.len() == fields.len() + 1;
        if numbers.len() != fields.len() && !seconds {
            return None;
        }
        let mut moment = Moment { year: 1970, month: 1, day: 1, hour: 0, minute: 0, second: 0 };
        for (field, number) in fields.iter().chain(seconds.then_some(&Field::Second)).zip(&numbers) {
            let len = number.len();
            if (*field == Field::Year && len != 4) || (*field != Field::Year && len > 2) {
                return None;
            }
            let value: u32 = number.parse().ok()?;
            match field {
                Field::Year => moment.year = value,
                Field::Month => moment.month = value,
                Field::Day => moment.day = value,
                Field::Hour24 => moment.hour = value,
                Field::Hour12 => {
                    moment.hour = match pm {
                        Some(pm) if (1..=12).contains(&value) => value % 12 + if pm { 12 } else { 0 },
                        Some(_) => return None,
                        None => value,
                    };
                }
                Field::Minute => moment.minute = value,
                Field::Second => moment.second = value,
                Field::DayPeriod => {}
            }
        }
        // Range and calendar checks: through ISO.
        Moment::iso(kind, &moment.to_iso(kind))
    }
}

/// The region and language a locale name gives.
struct Tag {
    language: String,
    region: Option<String>,
    /// The region settings (`rg`): Apple's `@rg=rozzzz`, BCP 47's `-u-rg-rozzzz`.
    format_region: Option<String>,
}

impl Tag {
    fn parse(text: &str) -> Tag {
        let (base, keywords) = text.trim().split_once('@').unwrap_or((text.trim(), ""));
        let base = base.split('.').next().unwrap_or_default();
        let mut subtags = base.split(['-', '_']).filter(|subtag| !subtag.is_empty());
        let language = subtags.next().unwrap_or_default().to_ascii_lowercase();
        let (mut region, mut format_region) = (None, None);
        // After a singleton (`u`, `x`): extensions, where only `u`'s `rg` counts.
        let (mut extension, mut rg) = (None::<bool>, false);
        for subtag in subtags {
            if subtag.len() == 1 {
                extension = Some(subtag.eq_ignore_ascii_case("u"));
                continue;
            }
            match extension {
                Some(true) if rg => {
                    format_region = rg_region(subtag);
                    rg = false;
                }
                Some(true) => rg = subtag.eq_ignore_ascii_case("rg"),
                Some(false) => {}
                None if region.is_none()
                    && ((subtag.len() == 2 && subtag.bytes().all(|b| b.is_ascii_alphabetic()))
                        || (subtag.len() == 3 && subtag.bytes().all(|b| b.is_ascii_digit()))) =>
                {
                    region = Some(subtag.to_ascii_uppercase());
                }
                None => {}
            }
        }
        for keyword in keywords.split(';') {
            if let Some((key, value)) = keyword.split_once('=')
                && key.trim().eq_ignore_ascii_case("rg")
            {
                format_region = rg_region(value.trim());
            }
        }
        Tag { language, region, format_region }
    }
}

/// `rozzzz` is `RO`.
fn rg_region(value: &str) -> Option<String> {
    let region = value.get(..2)?;
    region.bytes().all(|b| b.is_ascii_alphabetic()).then(|| region.to_ascii_uppercase())
}

fn find(language: &str, region: &str) -> Option<&'static Row> {
    ROWS.iter().find(|row| row.language() == language && row.region() == region)
}

#[cfg(target_os = "macos")]
fn system_tag() -> Option<String> {
    Some(objc2_foundation::NSLocale::currentLocale().localeIdentifier().to_string())
}

#[cfg(not(target_os = "macos"))]
fn system_tag() -> Option<String> {
    sys_locale::get_locale()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Year,
    Month,
    Day,
    Hour24,
    Hour12,
    Minute,
    Second,
    DayPeriod,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Field(Field),
    Text(String),
}

/// TR35 pattern letters as fields (a run of one letter is one field; letters a short date or time does not use are
/// dropped), quoted text (`'klo'`, `''` a quote) and other characters as text.
fn tokens(pattern: &str) -> Vec<Token> {
    fn push(tokens: &mut Vec<Token>, c: char) {
        match tokens.last_mut() {
            Some(Token::Text(text)) => text.push(c),
            _ => tokens.push(Token::Text(c.to_string())),
        }
    }
    let mut tokens = Vec::new();
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            if chars.next_if_eq(&'\'').is_some() {
                push(&mut tokens, '\'');
                continue;
            }
            while let Some(quoted) = chars.next() {
                if quoted != '\'' {
                    push(&mut tokens, quoted);
                } else if chars.next_if_eq(&'\'').is_some() {
                    push(&mut tokens, '\'');
                } else {
                    break;
                }
            }
        } else if c.is_ascii_alphabetic() {
            while chars.next_if_eq(&c).is_some() {}
            let field = match c {
                'y' | 'Y' | 'u' => Field::Year,
                'M' | 'L' => Field::Month,
                'd' => Field::Day,
                'H' | 'k' => Field::Hour24,
                'h' | 'K' => Field::Hour12,
                'm' => Field::Minute,
                's' => Field::Second,
                'a' | 'b' | 'B' => Field::DayPeriod,
                _ => continue,
            };
            tokens.push(Token::Field(field));
        } else {
            push(&mut tokens, c);
        }
    }
    tokens
}

/// A local date and time, as the inputs hold it.
struct Moment {
    year: u32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

impl Moment {
    /// The HTML input's value format for `kind`: `YYYY-MM-DD`, `HH:MM[:SS[.fff]]`, both joined by `T` (or a space).
    /// No offset: these are local moments.
    fn iso(kind: MomentKind, text: &str) -> Option<Moment> {
        let clock = |time: &str| {
            let plain = time.bytes().all(|b| b.is_ascii_digit() || b == b':' || b == b'.');
            plain.then(|| DateTime::parse(&format!("1970-01-01T{time}"))).flatten()
        };
        let date = |date: &str| (date.len() == 10).then(|| DateTime::parse(date)).flatten();
        let (day, time) = match kind {
            MomentKind::Date => (date(text)?, None),
            MomentKind::Time => {
                let time = clock(text)?;
                (time, Some(time))
            }
            MomentKind::DateTime => {
                let (day, time) = text.split_once(['T', 't', ' '])?;
                (date(day)?, Some(clock(time)?))
            }
        };
        Some(Moment {
            year: u32::try_from(day.year).ok()?,
            month: day.month,
            day: day.day,
            hour: time.map_or(0, |time| time.hour),
            minute: time.map_or(0, |time| time.minute),
            second: time.map_or(0, |time| time.second),
        })
    }

    fn to_iso(&self, kind: MomentKind) -> String {
        let date = format!("{:04}-{:02}-{:02}", self.year, self.month, self.day);
        let mut time = format!("{:02}:{:02}", self.hour, self.minute);
        if self.second != 0 {
            time.push_str(&format!(":{:02}", self.second));
        }
        match kind {
            MomentKind::Date => date,
            MomentKind::Time => time,
            MomentKind::DateTime => format!("{date}T{time}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DateLocale, MomentKind};

    const KINDS: [MomentKind; 3] = [MomentKind::Date, MomentKind::Time, MomentKind::DateTime];
    const ISO: [&str; 3] = ["2026-12-24", "14:30", "2026-12-24T14:30"];

    /// Chromium's inputs for `2026-12-24`, `14:30` and `2026-12-24T14:30` (de-DE and ro-RO shot with `--lang`; en-US
    /// and en-GB from macOS's patterns, which the others show Chromium follows).
    #[test]
    fn shows_moments_as_chromium_does() {
        let cases = [
            ("en-US", ["12/24/2026", "02:30 PM", "12/24/2026, 02:30 PM"]),
            ("en-GB", ["24/12/2026", "14:30", "24/12/2026, 14:30"]),
            ("de-DE", ["24.12.2026", "14:30", "24.12.2026, 14:30"]),
            ("ro-RO", ["24.12.2026", "14:30", "24.12.2026, 14:30"]),
            ("fr-FR", ["24/12/2026", "14:30", "24/12/2026 14:30"]),
            ("ko-KR", ["2026. 12. 24.", "오후 02:30", "2026. 12. 24. 오후 02:30"]),
            ("fi-FI", ["24.12.2026", "14.30", "24.12.2026 klo 14.30"]),
        ];
        for (tag, shown) in cases {
            let locale = DateLocale::for_tag(tag);
            for (kind, (iso, shown)) in KINDS.into_iter().zip(ISO.iter().zip(shown)) {
                assert_eq!(locale.format(kind, iso).as_deref(), Some(shown), "{tag} {kind:?}");
            }
        }
        let us = DateLocale::for_tag("en-US");
        assert_eq!(us.format(MomentKind::Date, "2026-03-04").as_deref(), Some("03/04/2026"));
        assert_eq!(us.format(MomentKind::Time, "00:05").as_deref(), Some("12:05 AM"));
        assert_eq!(us.format(MomentKind::Time, "09:05:30").as_deref(), Some("09:05:30 AM"));
        assert_eq!(DateLocale::for_tag("de-DE").format(MomentKind::Time, "09:05:30").as_deref(), Some("09:05:30"));
        for bad in ["2026-02-30", "24.12.2026", "2026-12-24T14:30", ""] {
            assert_eq!(us.format(MomentKind::Date, bad), None, "{bad}");
        }
        assert_eq!(us.format(MomentKind::Time, "14:30Z"), None);
        assert_eq!(us.format(MomentKind::DateTime, "2026-12-24"), None);
    }

    #[test]
    fn reads_the_shown_form_and_iso_back() {
        let cases = [
            ("en-US", ["12/24/2026", "2:30 pm", "12/24/2026, 02:30 PM"]),
            ("en-GB", ["24/12/2026", "14:30", "24/12/2026, 14:30"]),
            ("de-DE", ["24.12.2026", "14:30", "24.12.2026, 14:30"]),
            ("ro-RO", ["24.12.2026", "14:30", "24.12.2026 14:30"]),
        ];
        for (tag, typed) in cases {
            let locale = DateLocale::for_tag(tag);
            for (kind, (typed, iso)) in KINDS.into_iter().zip(typed.iter().zip(ISO)) {
                assert_eq!(locale.parse(kind, typed).as_deref(), Some(iso), "{tag} {typed}");
                assert_eq!(locale.parse(kind, iso).as_deref(), Some(iso), "{tag} {iso}");
                let shown = locale.format(kind, iso).expect("formats");
                assert_eq!(locale.parse(kind, &shown).as_deref(), Some(iso), "{tag} {shown}");
            }
        }
        let us = DateLocale::for_tag("en-US");
        assert_eq!(us.parse(MomentKind::Date, "3/4/2026").as_deref(), Some("2026-03-04"));
        assert_eq!(us.parse(MomentKind::Time, "12:05 AM").as_deref(), Some("00:05"));
        assert_eq!(us.parse(MomentKind::Time, "14:30").as_deref(), Some("14:30"));
        assert_eq!(us.parse(MomentKind::Time, "09:05:30 AM").as_deref(), Some("09:05:30"));
        let de = DateLocale::for_tag("de-DE");
        for bad in ["24.12.26", "31.02.2026", "24.12", "24.12.2026x", "morgen", "24.12.2026, 14:30"] {
            assert_eq!(de.parse(MomentKind::Date, bad), None, "{bad}");
        }
        assert_eq!(de.parse(MomentKind::Time, "25:00"), None);
        assert_eq!(us.parse(MomentKind::Time, "13:00 PM"), None);
        let fi = DateLocale::for_tag("fi-FI");
        assert_eq!(fi.parse(MomentKind::DateTime, "24.12.2026 klo 14.30").as_deref(), Some("2026-12-24T14:30"));
    }

    #[test]
    fn placeholders_follow_the_pattern() {
        let us = DateLocale::for_tag("en-US");
        assert_eq!(us.placeholder(MomentKind::Date), "mm/dd/yyyy");
        assert_eq!(us.placeholder(MomentKind::Time), "--:-- --");
        assert_eq!(us.placeholder(MomentKind::DateTime), "mm/dd/yyyy, --:-- --");
        let de = DateLocale::for_tag("de-DE");
        assert_eq!(de.placeholder(MomentKind::Date), "dd.mm.yyyy");
        assert_eq!(de.placeholder(MomentKind::DateTime), "dd.mm.yyyy, --:--");
        assert_eq!(DateLocale::for_tag("en-GB").placeholder(MomentKind::Date), "dd/mm/yyyy");
        assert_eq!(DateLocale::for_tag("ro-RO").placeholder(MomentKind::Time), "--:--");
        assert_eq!(DateLocale::for_tag("es-US").placeholder(MomentKind::Time), "--:-- ----");
    }

    /// Names as the system and the pins give them; region settings take the date and time patterns, the language the
    /// glue and day periods (macOS: `en_US@rg=rozzzz` is `dd.MM.y`, `HH:mm`; `de_DE@rg=uszzzz` is `M/d/yy, h:mm a`).
    #[test]
    fn reads_locale_names() {
        let date = |tag: &str| DateLocale::for_tag(tag).format(MomentKind::DateTime, "2026-12-24T14:30").unwrap();
        assert_eq!(date("en_US@rg=rozzzz"), "24.12.2026, 14:30");
        assert_eq!(date("en-US-u-rg-rozzzz"), "24.12.2026, 14:30");
        assert_eq!(date("de_DE@rg=uszzzz"), "12/24/2026, 02:30 PM");
        assert_eq!(date("fr_FR@rg=gbzzzz"), "24/12/2026 14:30");
        assert_eq!(date("de_DE.UTF-8"), "24.12.2026, 14:30");
        assert_eq!(date("de"), "24.12.2026, 14:30");
        assert_eq!(date("en"), "12/24/2026, 02:30 PM");
        assert_eq!(date("en-RO"), "24.12.2026, 14:30");
        assert_eq!(date("en-Latn-GB"), "24/12/2026, 14:30");
        assert_eq!(date("C"), "12/24/2026, 02:30 PM");
        assert_eq!(date(""), "12/24/2026, 02:30 PM");
        assert_eq!(date("xx-YY"), "12/24/2026, 02:30 PM");
    }
}
