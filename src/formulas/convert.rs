//! Reads the LaTeX of one formula and writes it as plain text.

use super::symbols::{lowered, raised, symbol, with_limits};

/// `None` when there is something in it that can't be shown well.
pub fn convert(formula: &str) -> Option<String> {
    let mut reader = Reader { rest: formula, depth: 0 };
    let text = tidy(&reader.until(None)?);
    (!text.is_empty()).then_some(text)
}

const FRACTIONS: [&str; 4] = ["frac", "dfrac", "tfrac", "cfrac"];

struct Reader<'a> {
    rest: &'a str,
    depth: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<char> {
        let letter = self.rest.chars().next()?;
        self.rest = &self.rest[letter.len_utf8()..];
        Some(letter)
    }

    fn skip(&mut self, start: &str) -> bool {
        let rest = self.rest.trim_start().strip_prefix(start);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    /// Everything up to the end of the group, or of the formula.
    fn until(&mut self, end: Option<char>) -> Option<String> {
        self.depth += 1;
        if self.depth > 20 {
            return None;
        }
        let mut text = String::new();
        loop {
            let Some(letter) = self.next() else {
                self.depth -= 1;
                return end.is_none().then_some(text);
            };
            match letter {
                _ if Some(letter) == end => {
                    self.depth -= 1;
                    return Some(text);
                }
                '{' => text += &self.until(Some('}'))?,
                '^' => text += &power(&self.argument()?),
                '_' => text += &index(&self.argument()?),
                '\\' if FRACTIONS.iter().any(|name| self.rest.starts_with(name)) => {
                    let fraction = self.command()?;
                    // "n/2(a + b)" would read as if the brackets were below the line too.
                    let beside = text.ends_with(|before: char| before.is_alphanumeric() || before == ')');
                    text += &wrapped(&fraction, !beside && !self.factor_follows() || fraction == "d/dx");
                }
                '\\' => text += &self.command()?,
                '=' | '<' | '>' => text.extend([' ', letter, ' ']),
                '~' => text.push(' '),
                // Lines up the steps of a calculation.
                '&' => {}
                '}' | '$' | '`' => return None,
                letter if letter.is_whitespace() => text.push(' '),
                letter => text.push(letter),
            }
        }
    }

    /// Whether the next thing is multiplied with what was just read.
    fn factor_follows(&self) -> bool {
        let rest = self.rest.trim_start();
        let Some(command) = rest.strip_prefix('\\') else {
            return rest.starts_with(|next: char| next.is_alphanumeric() || "(^".contains(next));
        };
        let name = command.split(|letter: char| !letter.is_ascii_alphabetic()).next().unwrap_or("");
        let apart = matches!(name, "" | "right" | "end" | "quad" | "qquad" | "text" | "pmod" | "bigr" | "Bigr");
        !apart && !symbol(name).is_some_and(|sign| sign.starts_with(' ') || sign == ")")
    }

    /// A group in braces, a command, or a single letter.
    fn argument(&mut self) -> Option<String> {
        self.rest = self.rest.trim_start();
        let text = match self.next()? {
            '{' => self.until(Some('}'))?,
            '\\' => self.command()?,
            '}' | '^' | '_' | '&' => return None,
            letter => letter.to_string(),
        };
        Some(tidy(&text))
    }

    /// What comes after a backslash.
    fn command(&mut self) -> Option<String> {
        let length = self.rest.bytes().take_while(u8::is_ascii_alphabetic).count();
        if length == 0 {
            return Some(match self.next()? {
                '\\' => "\n".to_owned(),
                '!' => String::new(),
                ',' | ';' | ':' | ' ' => " ".to_owned(),
                letter @ ('%' | '$' | '#' | '_' | '&' | '{' | '}' | '|') => letter.to_string(),
                _ => return None,
            });
        }
        let (name, rest) = self.rest.split_at(length);
        self.rest = rest;
        if let Some(text) = symbol(name) {
            return Some(text.to_owned());
        }
        if let Some(sign) = with_limits(name) {
            return self.limits(sign);
        }
        Some(match name {
            name if FRACTIONS.contains(&name) => {
                let (above, below) = (self.argument()?, self.argument()?);
                format!("{}/{}", wrapped(&above, !has_operator(&above)), wrapped(&below, is_one_factor(&below)))
            }
            "binom" | "dbinom" | "tbinom" => format!("({} choose {})", self.argument()?, self.argument()?),
            "sqrt" => {
                let root = if self.skip("[") { power(&tidy(&self.until(Some(']'))?)) } else { String::new() };
                let inside = self.argument()?;
                format!("{root}√{}", wrapped(&inside, is_one_factor(&inside)))
            }
            "pmod" => format!(" (mod {})", self.argument()?),
            "text" | "textbf" | "textit" | "mbox" => {
                self.skip("{").then(|| self.until(Some('}')))??
            }
            "mathrm" | "mathbf" | "mathit" | "mathbb" | "mathcal" | "mathsf" | "operatorname" | "boxed"
            | "overline" | "underline" | "bar" | "hat" | "vec" | "tilde" => self.argument()?,
            "left" | "right" => {
                self.skip(".");
                String::new()
            }
            "big" | "Big" | "bigl" | "bigr" | "Bigl" | "Bigr" | "bigg" | "Bigg" | "displaystyle" | "textstyle"
            | "limits" => String::new(),
            "begin" | "end" => match self.argument()?.trim_end_matches('*') {
                "aligned" | "align" | "gathered" | "gather" | "equation" | "split" => String::new(),
                // Tables of numbers need more than a line of text.
                _ => return None,
            },
            _ => return None,
        })
    }

    /// "∑(i = 1 to n) ".
    fn limits(&mut self, sign: &str) -> Option<String> {
        self.skip("\\limits");
        let (mut low, mut high) = (None, None);
        loop {
            if self.skip("_") {
                low = Some(self.argument()?);
            } else if self.skip("^") {
                high = Some(self.argument()?);
            } else {
                break;
            }
        }
        Some(match (low, high) {
            (None, None) => sign.to_owned(),
            (Some(low), None) => format!("{sign}({low}) "),
            (None, Some(high)) => format!("{sign}(to {high}) "),
            (Some(low), Some(high)) => format!("{sign}({low} to {high}) "),
        })
    }
}

fn power(text: &str) -> String {
    if text == "°" || text == "'" {
        return text.to_owned();
    }
    let small: Option<String> = text.chars().filter(|letter| *letter != ' ').map(raised).collect();
    small.unwrap_or_else(|| format!("^{}", wrapped(text, text.chars().count() == 1)))
}

fn index(text: &str) -> String {
    let small: Option<String> = text.chars().map(lowered).collect();
    small.unwrap_or_else(|| format!("_{}", wrapped(text, text.chars().all(char::is_alphanumeric))))
}

fn wrapped(text: &str, clear_alone: bool) -> String {
    if clear_alone { text.to_owned() } else { format!("({text})") }
}

/// Whether something is added, multiplied and so on, outside of brackets.
fn has_operator(text: &str) -> bool {
    let mut depth = 0;
    text.chars().any(|letter| {
        match letter {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        depth == 0 && " +-*/×·÷±=".contains(letter)
    })
}

/// "12", "x²", "n!", "P(B)" or "(a + b)": clear without brackets around it, also after a line.
fn is_one_factor(text: &str) -> bool {
    let text = text.trim_start_matches('√').trim_end_matches('!');
    let number = !text.is_empty() && text.chars().all(|letter| letter.is_ascii_digit() || ".,".contains(letter));
    let mut letters = text.chars();
    let one_letter = letters.next().is_some_and(char::is_alphabetic) && !letters.any(|c| c.is_alphabetic() || " +-*/×·÷±=(".contains(c));
    let after_name = text.strip_prefix(char::is_alphabetic).unwrap_or(text);
    let inside = after_name.strip_prefix('(').and_then(|text| text.strip_suffix(')'));
    // "dx" is one thing.
    let small_step = text.len() == 2 && text.starts_with('d');
    number || one_letter || small_step || inside.is_some_and(|inside| !inside.contains(['(', ')']))
}

/// Single spaces, and none inside brackets.
fn tidy(text: &str) -> String {
    let lines = text.lines().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "));
    let lines: Vec<_> = lines.filter(|line| !line.is_empty()).collect();
    lines.join("\n").replace("( ", "(").replace(" )", ")").replace(" ,", ",")
}
