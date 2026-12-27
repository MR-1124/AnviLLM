//! The scripts inside a page, for `verify_file`: which ones can be checked, which ones can't, and
//! whether one never ends.

/// The first letters of a script's tag. Compared in lower case.
const TAG: &str = "<script";

#[derive(Debug, PartialEq)]
pub struct Script {
    /// Empty lines take the place of everything before it, so the lines in messages are those of the page.
    pub text: String,
    /// What the checker has to take it for: `cjs` for an ordinary script, where `import` is a mistake, and
    /// `mjs` for a module.
    pub ending: &'static str,
}

#[derive(Default)]
pub struct Page {
    pub scripts: Vec<Script>,
    /// Why others were left out, one entry for each.
    skipped: Vec<String>,
}

impl Page {
    /// An error says that a script never ends, and where it begins. A browser never runs such a one.
    pub fn read(page: &str, name: &str) -> Result<Self, String> {
        let small = page.to_ascii_lowercase();
        let mut found = Self::default();
        let mut at = 0;
        while let Some(open) = next_script(&small, at) {
            let line = page[..open].matches('\n').count() + 1;
            let never = || {
                format!(
                    "{name}:{line}: this <script> is never closed, so the browser doesn't run it. The end of \
                     the file may be missing. Add what is missing and </script>."
                )
            };
            let start = small[open..].find('>').map(|end| open + end + 1).ok_or_else(never)?;
            let end = small[start..].find("</script").map(|end| start + end).ok_or_else(never)?;
            let tag = &small[open + TAG.len()..start - 1];
            let kind = attribute(tag, "type").unwrap_or_default();
            let ending = match kind {
                "module" => Some("mjs"),
                "" => Some("cjs"),
                kind if kind.contains("javascript") => Some("cjs"),
                _ => None,
            };
            match ending {
                None => found.skipped.push(kind.to_owned()),
                Some(_) if attribute(tag, "src").is_some() => found.skipped.push("in a file of its own".to_owned()),
                Some(_) if page[start..end].trim().is_empty() => found.skipped.push("empty".to_owned()),
                Some(ending) => {
                    let lines = page[..start].matches('\n').count();
                    found.scripts.push(Script { text: "\n".repeat(lines) + &page[start..end], ending });
                }
            }
            at = end;
        }
        Ok(found)
    }

    /// What the model reads when nothing is wrong.
    pub fn summary(&self) -> String {
        let mut text = match self.scripts.len() {
            0 => "No script found to check.".to_owned(),
            count => format!("No errors found in {count} script(s)."),
        };
        if !self.skipped.is_empty() {
            text += &format!(" Not checked: {} script(s) ({}).", self.skipped.len(), self.skipped.join(", "));
        }
        text + " The page itself was not opened."
    }
}

/// Node's own advice about modules is for its programs, not for pages.
pub fn explain(error: String) -> String {
    if error.contains("outside a module") || error.contains("Unexpected token 'export'") {
        return error + "\nIn a page, a script with import or export needs type=\"module\".";
    }
    error
}

/// Where the next script begins that is not inside a comment.
fn next_script(small: &str, mut at: usize) -> Option<usize> {
    loop {
        let open = small[at..].find(TAG).map(|open| at + open)?;
        if let Some(comment) = small[at..open].find("<!--").map(|comment| at + comment) {
            at = small[comment..].find("-->").map(|end| comment + end + 3)?;
        } else if small[open + TAG.len()..].chars().next().is_none_or(|c| c.is_whitespace() || c == '>' || c == '/') {
            return Some(open);
        } else {
            at = open + TAG.len();
        }
    }
}

/// The value of `name` in the inside of a tag, with or without quotes.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(rest.len());
        let key = &rest[..end];
        rest = rest[end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            (value, rest) = match after.chars().next() {
                Some(quote @ ('"' | '\'')) => after[1..].split_once(quote).unwrap_or((&after[1..], "")),
                _ => after.split_at(after.find(char::is_whitespace).unwrap_or(after.len())),
            };
        }
        if key == name {
            return Some(value.trim());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_never_ends_is_named() {
        // As in the ragdoll page: the first script is whole, the big one lost its end.
        let page = "<html>\n<script type=\"importmap\">{}</script>\n<SCRIPT type=\"module\">\nimport * as T from 'three';\naddEventListener('x', () => {\n});\n";
        let error = Page::read(page, "ragdoll.html").err().unwrap();
        assert!(error.starts_with("ragdoll.html:3: this <script> is never closed"), "{error}");
        assert!(Page::read("<p>\n<script", "a.html").is_err());
        assert!(Page::read("<!-- <script> --><p>a <scripted> word</p>", "a.html").unwrap().scripts.is_empty());
    }

    #[test]
    fn says_what_was_not_checked() {
        let page = "<script type=importmap>{}</script><script type='x-shader/x-vertex'>void main(){}</script>\n\
                    <script src=\"a.js\"></script><script data-type=\"json\" type = \"module\">import 'a'</script>\n\
                    <script>let a</script><script type=\"text/JavaScript\">let b</script>";
        let page = Page::read(page, "a.html").unwrap();
        let found: Vec<_> = page.scripts.iter().map(|script| (script.text.as_str(), script.ending)).collect();
        assert_eq!(found, [("\nimport 'a'", "mjs"), ("\n\nlet a", "cjs"), ("\n\nlet b", "cjs")]);
        assert_eq!(
            page.summary(),
            "No errors found in 3 script(s). Not checked: 3 script(s) (importmap, x-shader/x-vertex, in a file of \
             its own). The page itself was not opened."
        );
        assert!(Page::read("<p>", "a.html").unwrap().summary().starts_with("No script found to check."));
    }
}
