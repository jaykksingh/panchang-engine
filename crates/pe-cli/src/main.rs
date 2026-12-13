//! `panchang`: command-line tools for Panchang Engine.

use pe_ephem::{et_to_jd, Spk, Tdb};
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
      (NAIF codes, e.g. 301 Moon, 399 Earth, 10 Sun).";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("jd") => cmd_jd(&args[1..]),
        Some("spk-info") => cmd_spk_info(&args[1..]),
        Some("spk-state") => cmd_spk_state(&args[1..]),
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
