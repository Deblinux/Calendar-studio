//! Stampa cross-desktop: stampanti CUPS (`lpstat`), invio `lp` e anteprima PDF.
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const OPENERS: &[&[&str]] = &[&["xdg-open"], &["gio", "open"], &["kde-open"]];

pub fn check_pdf(path: &Path) -> anyhow::Result<()> {
    anyhow::ensure!(path.exists(), "{}", crate::i18n::trf("print.pdf_missing", &[&(path.display())]));
    let meta = std::fs::metadata(path).map_err(|e| anyhow::anyhow!("{}", crate::i18n::trf("print.pdf_missing2", &[&(path.display()), &(e)])))?;
    anyhow::ensure!(meta.is_file(), "{}", crate::i18n::trf("print.pdf_not_file", &[&(path.display())]));
    anyhow::ensure!(meta.len() > 0, "{}", crate::i18n::trf("print.pdf_empty", &[&(path.display())]));
    Ok(())
}

fn lpstat(args: &[&str]) -> Option<String> {
    let out = Command::new("lpstat").args(args).env("LC_ALL", "C")
        .stdin(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn parse_printers(out: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    out.lines().filter_map(|l| {
        let l = l.trim();
        if l.is_empty() { return None; }
        let name = l.strip_prefix("printer ")
            .or_else(|| l.strip_prefix("stampante "))
            .or_else(|| l.strip_prefix("la stampante "))
            .unwrap_or(l)
            .split_whitespace().next()?;
        (!name.is_empty() && name != "nessuna" && seen.insert(name.to_owned())).then(|| name.to_owned())
    }).collect()
}

fn parse_default(out: &str) -> Option<String> {
    out.lines().map(str::trim).find(|l| !l.is_empty())
        .and_then(|l| {
            l.strip_prefix("destination for printer ")
                .or_else(|| l.strip_prefix("destinazione predefinita del sistema: "))
                .or_else(|| l.strip_prefix("destinazione predefinita: "))
                .or_else(|| l.strip_prefix("system default destination: "))
                .or_else(|| l.strip_prefix("destinazione di sistema: "))
                .map(str::trim).or(Some(l))
        })
        .filter(|s| !s.is_empty() && !s.starts_with("lpstat:")).map(str::to_owned)
}

pub fn default_printer() -> Option<String> {
    parse_default(&lpstat(&["-d"])?)
}

/// (destinazioni, predefinita): `lpstat -e`, fallback `lpstat -p`, default `lpstat -d`.
pub fn discover_printers() -> (Vec<String>, String) {
    let mut list = lpstat(&["-e"]).as_deref().map(parse_printers).unwrap_or_default();
    if list.is_empty() {
        list = lpstat(&["-p"]).as_deref().map(parse_printers).unwrap_or_default();
    }
    let def = default_printer();
    let chosen = def.as_deref().filter(|d| list.iter().any(|p| p == d))
        .or_else(|| list.first().map(String::as_str))
        .unwrap_or("")
        .to_owned();
    (list, chosen)
}

/// Interpreta range 1-based tipo `1-3,5,8-`: indici 0-based ordinati e deduplicati.
pub fn parse_range(spec: &str, total: u32) -> Vec<u32> {
    let mut out = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() { continue; }
        let bounds: Vec<&str> = part.split('-').collect();
        let (a, b) = match bounds.as_slice() {
            [a] => (a.trim().parse::<u32>().ok(), a.trim().parse::<u32>().ok()),
            [a, b] => (a.trim().parse::<u32>().ok(), if b.trim().is_empty() { Some(total) } else { b.trim().parse::<u32>().ok() }),
            _ => (None, None),
        };
        if let (Some(a), Some(b)) = (a, b) {
            if a >= 1 && a <= total {
                let end = b.max(a).min(total);
                out.extend(a - 1..end);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Invia il PDF a CUPS tramite `lp`, restituendo l'esito (o l'errore con stderr).
pub fn lp_print(path: &Path, printer: &str, copies: u32, duplex: bool) -> Result<String, String> {
    check_pdf(path).map_err(|e| format!("{e:#}"))?;
    let mut args = vec!["-d".to_string(), printer.to_string(), "-n".to_string(), copies.clamp(1, 99).to_string()];
    if duplex { args.push("-o".into()); args.push("sides=two-sided-long-edge".into()); }
    match Command::new("lp").args(&args).arg(path).stdin(Stdio::null()).output() {
        Ok(out) if out.status.success() => {
            let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
            Ok(format!("CUPS · {printer} · {copies} copie{} · {}",
                if duplex { " · fronte/retro" } else { "" },
                if id.is_empty() { "job inviato".into() } else { id }))
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(format!("CUPS/lp: {}", if err.is_empty() { out.status.to_string() } else { err }))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(crate::i18n::tr("print.no_lp").into()),
        Err(e) => Err(format!("lp: {e}")),
    }
}

/// Attesa massima: oltre, l'opener è considerato avviato (alcuni restano attivi col visualizzatore).
const OPEN_WAIT: Duration = Duration::from_secs(5);

/// Esegue un opener; l'errore include lo stderr. File invece di pipe: il visualizzatore la terrebbe aperta.
fn run_opener(cmd: &str, args: &[&str], path: &Path) -> Result<(), String> {
    run_opener_logged(cmd, args, path, &path.with_extension(format!("{cmd}.log")))
}

fn run_opener_logged(cmd: &str, args: &[&str], path: &Path, log: &Path) -> Result<(), String> {
    let stderr = std::fs::File::create(log).map(Stdio::from).unwrap_or_else(|_| Stdio::null());
    let mut child = Command::new(cmd).args(args).arg(path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(stderr)
        .spawn().map_err(|e| format!("spawn {cmd}: {e}"))?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(s)) => {
                let err: String = std::fs::read_to_string(log).unwrap_or_default().trim().chars().take(300).collect();
                return Err(format!("{cmd}: {s} {err}").trim_end().to_string());
            }
            Ok(None) if start.elapsed() < OPEN_WAIT => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => { std::thread::spawn(move || { let _ = child.wait(); }); return Ok(()); }
            Err(e) => return Err(format!("{cmd}: {e}")),
        }
    }
}

/// Apre l'anteprima PDF con il primo visualizzatore disponibile (`xdg-open`, `gio open`, `kde-open`).
pub fn open_with(openers: &[&[&str]], path: &Path) -> Result<String, String> {
    check_pdf(path).map_err(|e| format!("{e:#}"))?;
    let mut errors = Vec::new();
    for argv in openers {
        let Some((cmd, args)) = argv.split_first() else { continue };
        match run_opener(cmd, args, path) {
            Ok(()) => return Ok(crate::i18n::trf("print.preview_open", &[&(cmd), &(path.display())])),
            Err(e) => { eprintln!("[stampa] {e}"); errors.push(e); }
        }
    }
    Err(crate::i18n::trf("print.open_failed", &[&(errors.join("; "))]))
}

/// Apre una cartella nel file manager (crea la cartella se manca).
pub fn open_folder(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut errors = Vec::new();
    for argv in OPENERS {
        let Some((cmd, args)) = argv.split_first() else { continue };
        let log = std::env::temp_dir().join(format!("calendar_maker-{cmd}.log"));
        match run_opener_logged(cmd, args, dir, &log) {
            Ok(()) => return Ok(()),
            Err(e) => errors.push(e),
        }
    }
    Err(crate::i18n::trf("mine.folder_failed", &[&(errors.join("; "))]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_or_missing_pdf_rejected() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let p = dir.path().join("a.pdf");
        assert!(check_pdf(&p).is_err());
        std::fs::write(&p, b"")?;
        assert!(check_pdf(&p).is_err());
        std::fs::write(&p, b"%PDF")?;
        assert!(check_pdf(&p).is_ok());
        Ok(())
    }

    #[test]
    fn opener_fallback_and_exact_error() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let p = dir.path().join("x.pdf");
        std::fs::write(&p, b"%PDF")?;
        assert!(open_with(&[&["cm-missing"], &["false"], &["true"]], &p).is_ok());
        let err = open_with(&[&["cm-missing"], &["sh", "-c", "echo boom >&2; exit 3"]], &p).err().unwrap_or_default();
        assert!(err.contains("spawn cm-missing") && err.contains("boom"), "{err}");
        Ok(())
    }

    #[test]
    fn cups_parsing_and_range() {
        assert_eq!(parse_printers("Brother_HL\nPDF\n"), vec!["Brother_HL", "PDF"]);
        assert_eq!(parse_printers("printer Brother_HL typeof direct\nprinter PDF typeof direct\n"), vec!["Brother_HL", "PDF"]);
        assert_eq!(parse_printers("la stampante EPSON-ET-2810-Series è stata disabilitata\n"), vec!["EPSON-ET-2810-Series"]);
        assert_eq!(parse_default("system default destination: Brother_HL\n"), Some("Brother_HL".into()));
        assert_eq!(parse_default("destinazione predefinita del sistema: PDF\n"), Some("PDF".into()));
        assert_eq!(parse_range("1-3,5,8-,2", 9), vec![0, 1, 2, 4, 7, 8]);
        assert_eq!(parse_range("0,20,abc", 9), Vec::<u32>::new());
        assert!(OPENERS.iter().any(|a| a[0] == "kde-open"));
    }
}
