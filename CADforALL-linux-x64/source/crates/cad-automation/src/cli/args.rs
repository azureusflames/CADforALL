//! Minimal argument parsing: positionals, `--flag`, `--opt value` / `--opt=value`.

const WITH_VALUE: [&str; 4] = ["doc", "save", "quality", "chord-tol"];
const FLAGS: [&str; 3] = ["live", "keep-going", "quiet"];

#[derive(Debug, Default)]
pub struct Args {
    pub positional: Vec<String>,
    opts: Vec<(String, String)>,
    flags: Vec<String>,
}

impl Args {
    pub fn parse(argv: Vec<String>) -> Result<Self, String> {
        let mut a = Args::default();
        let mut it = argv.into_iter();
        while let Some(s) = it.next() {
            match s.strip_prefix("--") {
                Some(rest) if !rest.is_empty() && !matches!(rest, "help" | "version") => {
                    let (k, v) = match rest.split_once('=') {
                        Some((k, v)) => (k.to_string(), Some(v.to_string())),
                        None => (rest.to_string(), None),
                    };
                    if WITH_VALUE.contains(&k.as_str()) {
                        let v = match v {
                            Some(v) => v,
                            None => it.next().ok_or(format!("--{k} needs a value"))?,
                        };
                        a.opts.push((k, v));
                    } else if FLAGS.contains(&k.as_str()) {
                        a.flags.push(k);
                    } else {
                        return Err(format!("unknown option --{k}"));
                    }
                }
                _ => a.positional.push(s),
            }
        }
        Ok(a)
    }

    pub fn opt(&self, k: &str) -> Option<&str> {
        self.opts.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }

    pub fn flag(&self, k: &str) -> bool {
        self.flags.iter().any(|f| f == k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mixed() {
        let a = Args::parse(["run", "s.json", "--doc=a.cadfa", "--save", "b.cadfa", "--quiet"].map(String::from).to_vec()).unwrap();
        assert_eq!(a.positional, vec!["run", "s.json"]);
        assert_eq!(a.opt("doc"), Some("a.cadfa"));
        assert_eq!(a.opt("save"), Some("b.cadfa"));
        assert!(a.flag("quiet") && !a.flag("live"));
        assert!(Args::parse(vec!["--bogus".into()]).is_err());
    }
}
