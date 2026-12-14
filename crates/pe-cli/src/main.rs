//! `panchang`: command-line tools for Panchang Engine.

use pe_astro::{Epoch, Observer};
use pe_ephem::{et_to_jd, Spk, Tdb};
use pe_panchang::{day_panchang, format_local, parse_tz, DayPanchang, Segment, SunMoon};
use pe_time::{
    delta_t, from_julian_day, julian_day, parse_datetime, tai_minus_utc, tdb_minus_tt, utc_to_tt,
    Calendar, DateTime, SECONDS_PER_DAY,
};
use std::io::{BufRead, Write};
use std::process::ExitCode;

const USAGE: &str = "\
usage:
  panchang jd YYYY-MM-DD[THH:MM[:SS]] [--julian]
      Julian day and time scales for a UTC date (Gregorian unless --julian).
  panchang spk-info FILE
      List the segments of a JPL SPK ephemeris such as de440.bsp.
  panchang spk-state FILE TARGET OBSERVER < times
      For each TDB Julian day on standard input (one number, or two
      parts \"jd1 jd2\" for full precision), print the geometric
      position (km) and velocity (km/s) of TARGET relative to OBSERVER
      (NAIF codes, e.g. 301 Moon, 399 Earth, 10 Sun).
  panchang day --date YYYY-MM-DD --lat DEG --lon DEG [--tz +HH:MM]
               [--height M] [--place NAME] [--precise] [--ephemeris FILE]
      Sunrise, sunset, tithi, nakshatra, yoga, karana (each with its end
      time) and the amanta month, for one day. Latitude north and
      longitude east are positive. Default time zone is UTC.
  panchang month --year YYYY --month M --lat DEG --lon DEG [--tz +HH:MM]
               [--height M] [--ephemeris FILE]
      One line per day of the month.
  panchang apparent [--ephemeris FILE] < times
      Apparent geocentric Sun and Moon at each UTC time on standard input
      (YYYY-MM-DDTHH:MM:SS.fff): ecliptic longitude and latitude, right
      ascension and declination of date, in degrees.

The ephemeris is JPL DE440s: pass --ephemeris, set PANCHANG_EPHEMERIS, or
put de440s.bsp in third_party/ (see README).";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("jd") => cmd_jd(&args[1..]),
        Some("spk-info") => cmd_spk_info(&args[1..]),
        Some("spk-state") => cmd_spk_state(&args[1..]),
        Some("day") => cmd_day(&args[1..]),
        Some("month") => cmd_month(&args[1..]),
        Some("apparent") => cmd_apparent(&args[1..]),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn show(dt: &DateTime) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:06.3}",
        dt.year, dt.month, dt.day, dt.hour, dt.minute, dt.second
    )
}

fn cmd_jd(args: &[String]) -> Result<(), String> {
    let text = args.first().ok_or(USAGE)?;
    let calendar = if args.iter().any(|a| a == "--julian") {
        Calendar::Julian
    } else {
        Calendar::Gregorian
    };
    let dt = parse_datetime(text).ok_or_else(|| format!("cannot read date `{text}`"))?;
    let jd_utc = julian_day(&dt, calendar);
    let jd_tt = utc_to_tt(jd_utc);
    let tdb = tdb_minus_tt(jd_tt);
    println!("input        {} ({calendar:?})", show(&dt));
    println!(
        "gregorian    {}",
        show(&from_julian_day(jd_utc, Calendar::Gregorian))
    );
    println!(
        "julian       {}",
        show(&from_julian_day(jd_utc, Calendar::Julian))
    );
    println!("JD (UTC)     {jd_utc:.6}");
    match tai_minus_utc(jd_utc) {
        Some(leap) => println!("TAI - UTC    {leap:.0} s"),
        None => println!(
            "TAI - UTC    none before 1972; Delta T model gives {:.1} s",
            delta_t(pe_time::decimal_year(jd_utc))
        ),
    }
    println!("TT - UTC     {:.3} s", (jd_tt - jd_utc) * SECONDS_PER_DAY);
    println!("JD (TT)      {jd_tt:.6}");
    println!("TDB - TT     {:+.6} s", tdb);
    println!("JD (TDB)     {:.6}", jd_tt + tdb / SECONDS_PER_DAY);
    Ok(())
}

fn cmd_spk_info(args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or(USAGE)?;
    let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let spk = Spk::parse(&data).map_err(|e| format!("{path}: {e}"))?;
    println!("{path}: {}", spk.internal_name);
    println!(
        "{:>7} {:>7} {:>6} {:>5}  {:<23} {:<23}",
        "target", "centre", "frame", "type", "from (TDB)", "to (TDB)"
    );
    for s in spk.segments() {
        let from = from_julian_day(et_to_jd(s.start_et), Calendar::Gregorian);
        let to = from_julian_day(et_to_jd(s.end_et), Calendar::Gregorian);
        println!(
            "{:>7} {:>7} {:>6} {:>5}  {:<23} {:<23}",
            s.target,
            s.centre,
            s.frame,
            s.data_type,
            show(&from),
            show(&to)
        );
    }
    println!("{} segments", spk.segments().len());
    Ok(())
}

fn cmd_spk_state(args: &[String]) -> Result<(), String> {
    let [path, target, observer] = args else {
        return Err(USAGE.to_string());
    };
    let target: i32 = target.parse().map_err(|_| format!("bad body `{target}`"))?;
    let observer: i32 = observer
        .parse()
        .map_err(|_| format!("bad body `{observer}`"))?;
    let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let spk = Spk::parse(&data).map_err(|e| format!("{path}: {e}"))?;
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let bad = || format!("bad Julian day `{line}`");
        let mut parts = line.split_whitespace();
        let jd1: f64 = parts.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
        let jd2: f64 = match parts.next() {
            Some(p) => p.parse().map_err(|_| bad())?,
            None => 0.0,
        };
        let jd = jd1 + jd2;
        let st = spk
            .state_at(target, observer, Tdb::from_jd(jd1, jd2))
            .map_err(|e| e.to_string())?;
        let [x, y, z] = st.position;
        let [vx, vy, vz] = st.velocity;
        writeln!(
            out,
            "{jd:.9} {x:.9} {y:.9} {z:.9} {vx:.12} {vy:.12} {vz:.12}"
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Value of `--name VALUE` in an argument list.
fn option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn number(args: &[String], name: &str, default: Option<f64>) -> Result<f64, String> {
    match option(args, name) {
        Some(v) => v.parse().map_err(|_| format!("bad value `{v}` for {name}")),
        None => default.ok_or_else(|| format!("missing {name}\n{USAGE}")),
    }
}

/// Find and read the ephemeris file. The bytes are returned so the caller
/// can borrow them for the lifetime of the reader.
fn load_ephemeris(args: &[String]) -> Result<(String, Vec<u8>), String> {
    let mut candidates: Vec<String> = Vec::new();
    if let Some(p) = option(args, "--ephemeris") {
        candidates.push(p.to_string());
    } else {
        if let Ok(p) = std::env::var("PANCHANG_EPHEMERIS") {
            candidates.push(p);
        }
        candidates.push("third_party/de440s.bsp".to_string());
        candidates
            .push(concat!(env!("CARGO_MANIFEST_DIR"), "/../../third_party/de440s.bsp").to_string());
    }
    for path in &candidates {
        if let Ok(data) = std::fs::read(path) {
            let name = std::path::Path::new(path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            return Ok((name, data));
        }
    }
    Err(format!(
        "no ephemeris found (tried {}).\nDownload DE440s (about 32 MB, public domain):\n  \
         mkdir -p third_party && curl -L -o third_party/de440s.bsp \\\n    \
         https://ssd.jpl.nasa.gov/ftp/eph/planets/bsp/de440s.bsp\n\
         or pass --ephemeris FILE.",
        candidates.join(", ")
    ))
}

struct Place {
    observer: Observer,
    tz: f64,
    tz_text: String,
}

fn place(args: &[String]) -> Result<Place, String> {
    let lat = number(args, "--lat", None)?;
    let lon = number(args, "--lon", None)?;
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err("latitude must be within 90 and longitude within 180 degrees".into());
    }
    let height = number(args, "--height", Some(0.0))?;
    let tz_text = option(args, "--tz").unwrap_or("+00:00").to_string();
    let tz = parse_tz(&tz_text).ok_or_else(|| format!("bad time zone `{tz_text}`, use +05:30"))?;
    Ok(Place {
        observer: Observer::new(lat, lon, height),
        tz,
        tz_text,
    })
}

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

fn segment_text(seg: &Segment, p: &DayPanchang, tz: f64, precise: bool) -> String {
    match seg.end_utc {
        Some(e) => format!(
            "{} until {}",
            seg.name,
            format_local(e, tz, (p.year, p.month, p.day), precise)
        ),
        None => seg.name.clone(),
    }
}

fn print_segments(label: &str, segs: &[Segment], p: &DayPanchang, tz: f64, precise: bool) {
    for (i, seg) in segs.iter().enumerate() {
        let head = if i == 0 { label } else { "" };
        let then = if i == 0 { "" } else { "then " };
        println!("{head:<11}{then}{}", segment_text(seg, p, tz, precise));
    }
}

fn parse_date(text: &str) -> Result<(i32, u32, u32), String> {
    let bad = || format!("cannot read date `{text}`, use YYYY-MM-DD");
    let mut parts = text.split('-');
    let y = parts.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let m: u32 = parts.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let d: u32 = parts.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return Err(bad());
    }
    Ok((y, m, d))
}

fn cmd_day(args: &[String]) -> Result<(), String> {
    let (y, m, d) = parse_date(option(args, "--date").ok_or(USAGE)?)?;
    let pl = place(args)?;
    let precise = args.iter().any(|a| a == "--precise");
    let (file, data) = load_ephemeris(args)?;
    let spk = Spk::parse(&data).map_err(|e| e.to_string())?;
    let p = day_panchang(&spk, &pl.observer, y, m, d, pl.tz).map_err(|e| e.to_string())?;
    let when = |t: Option<f64>| match t {
        Some(t) => format_local(t, pl.tz, (y, m, d), precise),
        None => "does not occur".to_string(),
    };

    let name = option(args, "--place")
        .map(|n| format!("{n}, "))
        .unwrap_or_default();
    println!("Panchang for {y:04}-{m:02}-{d:02}, {}", WEEKDAYS[p.weekday]);
    println!(
        "Place       {name}{:.4} {}, {:.4} {}, UTC{}",
        pl.observer.lat_deg.abs(),
        if pl.observer.lat_deg >= 0.0 { "N" } else { "S" },
        pl.observer.lon_deg.abs(),
        if pl.observer.lon_deg >= 0.0 { "E" } else { "W" },
        pl.tz_text
    );
    println!("Ephemeris   {file} (JPL SPK)");
    println!();
    println!("Sunrise     {}", when(p.sunrise_utc));
    println!("Sunset      {}", when(p.sunset_utc));
    if let (Some(a), Some(b)) = (p.sunrise_utc, p.sunset_utc) {
        let s = ((b - a) * SECONDS_PER_DAY).round() as i64;
        println!(
            "Day length  {:02}:{:02}:{:02}",
            s / 3600,
            s / 60 % 60,
            s % 60
        );
    }
    println!();
    if let Some(month) = &p.month_info {
        println!(
            "Month       {}{} (amanta), {} paksha",
            if month.adhika { "Adhika " } else { "" },
            month.name,
            if p.shukla { "Shukla" } else { "Krishna" }
        );
    }
    if p.sunrise_utc.is_some() {
        println!("Elements at sunrise, and the changes before the next sunrise:");
    } else {
        println!("Elements at 06:00 local time, and the changes over the next 24 hours:");
    }
    print_segments("Tithi", &p.tithi, &p, pl.tz, precise);
    print_segments("Nakshatra", &p.nakshatra, &p, pl.tz, precise);
    print_segments("Yoga", &p.yoga, &p, pl.tz, precise);
    print_segments("Karana", &p.karana, &p, pl.tz, precise);
    Ok(())
}

fn cmd_month(args: &[String]) -> Result<(), String> {
    let year: i32 = number(args, "--year", None)? as i32;
    let month: u32 = number(args, "--month", None)? as u32;
    if !(1..=12).contains(&month) {
        return Err("month must be 1 to 12".into());
    }
    let pl = place(args)?;
    let (_, data) = load_ephemeris(args)?;
    let spk = Spk::parse(&data).map_err(|e| e.to_string())?;
    let days = match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    let mut table = format!(
        "{:<10} {:<3} {:<8} {:<8}  {:<38} {:<36} {:<32} Karana\n",
        "Date", "Day", "Sunrise", "Sunset", "Tithi", "Nakshatra", "Yoga"
    );
    for d in 1..=days {
        let p =
            day_panchang(&spk, &pl.observer, year, month, d, pl.tz).map_err(|e| e.to_string())?;
        let hm = |t: Option<f64>| {
            t.map(|t| format_local(t, pl.tz, (year, month, d), false))
                .unwrap_or_else(|| "-".to_string())
        };
        let first = |s: &[Segment]| {
            s.first()
                .map(|s| segment_text(s, &p, pl.tz, false))
                .unwrap_or_default()
        };
        table += &format!(
            "{year:04}-{month:02}-{d:02} {:<3} {:<8} {:<8}  {:<38} {:<36} {:<32} {}\n",
            &WEEKDAYS[p.weekday][..3],
            hm(p.sunrise_utc),
            hm(p.sunset_utc),
            first(&p.tithi),
            first(&p.nakshatra),
            first(&p.yoga),
            first(&p.karana),
        );
    }
    // A closed pipe (for example `| head`) is not an error.
    let _ = std::io::stdout().write_all(table.as_bytes());
    Ok(())
}

fn cmd_apparent(args: &[String]) -> Result<(), String> {
    let (_, data) = load_ephemeris(args)?;
    let spk = Spk::parse(&data).map_err(|e| e.to_string())?;
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    writeln!(out, "# utc  sun_lon sun_lat sun_ra sun_dec  moon_lon moon_lat moon_ra moon_dec (degrees, of date)")
        .map_err(|e| e.to_string())?;
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let dt = parse_datetime(line).ok_or_else(|| format!("cannot read time `{line}`"))?;
        let jd = julian_day(&dt, Calendar::Gregorian);
        let s = SunMoon::at(&spk, jd).map_err(|e| e.to_string())?;
        let _: &Epoch = &s.epoch;
        writeln!(
            out,
            "{line} {:.9} {:.9} {:.9} {:.9} {:.9} {:.9} {:.9} {:.9}",
            s.sun.lon_deg,
            s.sun.lat_deg,
            s.sun.ra_deg,
            s.sun.dec_deg,
            s.moon.lon_deg,
            s.moon.lat_deg,
            s.moon.ra_deg,
            s.moon.dec_deg,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}
